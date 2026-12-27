use super::super::crypto::{Config, Mode};
use super::*;
use Kind::*;

const PREFIX: &str = "hex.builtin.nodes.";

impl Kind {
    fn tag(self) -> &'static str {
        match self {
            Selection => "data_access.selection",
            Length => "data_access.size",
            Read => "data_access.read",
            Overlay => "data_access.write",
            ModelValue => "pattern_language.out_var",
            Aes => "crypto.aes",
            Integer => "constants.int",
            Float => "constants.float",
            Bytes => "constants.buffer",
            Text => "constants.string",
            Null => "constants.nullptr",
            Color => "constants.rgba8",
            Note => "constants.comment",
            IntegerBytes => "casting.int_to_buffer",
            BytesInteger => "casting.buffer_to_int",
            FloatBytes => "casting.float_to_buffer",
            BytesFloat => "casting.buffer_to_float",
            Size => "buffer.size",
            Reverse => "buffer.byte_swap",
            Join => "buffer.combine",
            Slice => "buffer.slice",
            Repeat => "buffer.repeat",
            Patch => "buffer.patch",
            Hex => "decoding.hex",
            Base64 => "decoding.base64",
            Add => "arithmetic.add",
            Sub => "arithmetic.sub",
            Mul => "arithmetic.mul",
            Div => "arithmetic.div",
            Mod => "arithmetic.mod",
            Average => "arithmetic.average",
            Median => "arithmetic.median",
            Ceil => "arithmetic.ceil",
            Floor => "arithmetic.floor",
            Round => "arithmetic.round",
            ByteAdd => "bitwise.add",
            BitAnd => "bitwise.and",
            BitOr => "bitwise.or",
            BitXor => "bitwise.xor",
            BitNot => "bitwise.not",
            BitReverse => "bitwise.swap",
            ShiftLeft => "bitwise.shift_left",
            ShiftRight => "bitwise.shift_right",
            Choose => "control_flow.if",
            Equal => "control_flow.equals",
            Greater => "control_flow.gt",
            Less => "control_flow.lt",
            LogicAnd => "control_flow.and",
            LogicOr => "control_flow.or",
            LogicNot => "control_flow.not",
            Loop => "control_flow.loop",
            ShowInt => "display.int",
            ShowFloat => "display.float",
            ShowBytes => "display.buffer",
            ShowText => "display.string",
            ShowBits => "display.bits",
            Image => "visualizer.image",
            Rgba => "visualizer.image_rgba",
            Histogram => "visualizer.byte_distribution",
            Digram => "visualizer.digram",
            Layers => "visualizer.layered_dist",
            Group => "custom.custom",
            InInt | InFloat | InBytes => "custom.input",
            OutInt | OutFloat | OutBytes => "custom.output",
        }
    }

    pub(super) fn read(tag: &str, d: &Json) -> Result<Self, String> {
        let id = tag.strip_prefix(PREFIX).unwrap_or("");
        if matches!(id, "custom.input" | "custom.output") {
            let ty = match d["type"].as_u64() {
                Some(0) => Type::Integer,
                Some(1) => Type::Decimal,
                Some(2) => Type::Buffer,
                _ => return Err(invalid()),
            };
            return Ok(Self::terminal(id == "custom.output", ty));
        }
        Self::ALL
            .iter()
            .copied()
            .find(|k| k.tag() == id)
            .ok_or_else(|| {
                format!(
                    "{} · {}",
                    tr("Type de nœud non pris en charge"),
                    tag.chars().take(100).collect::<String>()
                )
            })
    }

    pub(super) fn full(self) -> String {
        format!("{PREFIX}{}", self.tag())
    }
}

fn escaped(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            _ => out.push(c),
        }
    }
    out
}

fn unescaped(text: &str) -> Result<String, String> {
    let mut out = Vec::new();
    let mut src = text.bytes();
    while let Some(c) = src.next() {
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let v = match src.next().ok_or_else(invalid)? {
            b'n' => b'\n',
            b't' => b'\t',
            b'r' => b'\r',
            b'0' => 0,
            b'\\' => b'\\',
            b'"' => b'"',
            b'\'' => b'\'',
            b'x' => {
                let mut digit = || {
                    src.next()
                        .and_then(|b| (b as char).to_digit(16))
                        .ok_or_else(invalid)
                };
                (digit()? * 16 + digit()?) as u8
            }
            _ => return Err(invalid()),
        };
        out.push(v);
    }
    String::from_utf8(out).map_err(|_| tr("Texte UTF-8 invalide.").into())
}

impl Node {
    pub(super) fn payload(&self) -> Result<Json, String> {
        let t = self.text.as_str();
        Ok(match self.kind {
            Integer => json!({"input":t}),
            Float => {
                let x = t
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
                    .ok_or(tr("Flottant fini attendu."))?;
                json!({"data":x})
            }
            Bytes => {
                let raw = Format::Hex.decode(t).map_err(|e| e.to_string())?;
                json!({"constantString":crate::tab::hex_string(&raw).replace(' ',""),"size":raw.len()})
            }
            Text => json!({"data":escaped(t)}),
            Color => {
                let b = Format::Hex
                    .decode(t.trim().trim_start_matches('#'))
                    .map_err(|e| e.to_string())?;
                let [r, g, b, a]: [u8; 4] = b.try_into().map_err(|_| invalid())?;
                let unit = |v: u8| v as f64 / 255.;
                json!({"data":{"r":unit(r),"g":unit(g),"b":unit(b),"a":unit(a)}})
            }
            Note => json!({"comment":t}),
            ModelValue => json!({"name":t}),
            Aes => {
                let config = Config::read(t).ok_or_else(invalid)?;
                let mode = Mode::ALL
                    .iter()
                    .position(|&m| m == config.mode)
                    .ok_or_else(invalid)?;
                let length = Config::BITS
                    .iter()
                    .position(|&b| b == config.bits)
                    .ok_or_else(invalid)?;
                json!({"data":{"mode":mode,"key_length":length}})
            }
            Group => json!({"nodes":self.group.as_deref().ok_or_else(invalid)?.json()?}),
            k if k.boundary().is_some() => {
                let ty = match k.boundary().unwrap().1 {
                    Type::Integer => 0,
                    Type::Decimal => 1,
                    Type::Buffer => 2,
                };
                json!({"name":t,"type":ty})
            }
            _ => Json::Null,
        })
    }

    pub(super) fn load_text(kind: Kind, raw: &Json) -> Result<String, String> {
        let d = &raw["data"];
        let text = match kind {
            Integer => {
                if let Some(t) = d["input"].as_str() {
                    t.into()
                } else {
                    d["data"].as_i64().ok_or_else(invalid)?.to_string()
                }
            }
            Float => d["data"]
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(invalid)?
                .to_string(),
            Text => unescaped(string(&d["data"])?)?,
            Bytes => {
                let mut v = Format::Hex
                    .decode(string(&d["constantString"])?)
                    .map_err(|e| e.to_string())?;
                let len = d["size"].as_u64().ok_or_else(invalid)?;
                if len > MAX_TEXT as u64 / 2 {
                    return Err(invalid());
                }
                v.resize(v.len().max(len as usize), 0);
                let text = crate::tab::hex_string(&v);
                if text.len() > MAX_TEXT {
                    text.replace(' ', "")
                } else {
                    text
                }
            }
            Color => {
                let mut s = String::from("#");
                for key in ["r", "g", "b", "a"] {
                    let v = d["data"][key]
                        .as_f64()
                        .filter(|v| (0.0..=1.0).contains(v))
                        .ok_or_else(invalid)?;
                    s.push_str(&format!("{:02X}", (v * 255.).round() as u8));
                }
                s
            }
            Note => string(&d["comment"])?.into(),
            ModelValue => string(&d["name"])?.into(),
            Aes => {
                let index = |name: &str| {
                    d["data"][name]
                        .as_u64()
                        .and_then(|v| usize::try_from(v).ok())
                        .ok_or_else(invalid)
                };
                Config {
                    mode: *Mode::ALL.get(index("mode")?).ok_or_else(invalid)?,
                    bits: *Config::BITS.get(index("key_length")?).ok_or_else(invalid)?,
                }
                .label()
            }
            Group => string(&raw["name"])?.into(),
            k if k.boundary().is_some() => string(&d["name"])?.into(),
            _ => String::new(),
        };
        if text.chars().count() > MAX_TEXT {
            return Err(tr("Valeur de nœud trop longue.").into());
        }
        Ok(text)
    }
}

#[test]
fn the_catalog_covers_64_distinct_interchange_types() {
    // Each custom input/output comes in three typed variants under one file identifier.
    let types = Kind::ALL
        .iter()
        .map(|kind| kind.tag())
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(types.len(), 64);
}
