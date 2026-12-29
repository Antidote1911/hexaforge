use crate::interface::tr;
use Kind::*;
use hexaforge_core::{Snapshot, charset::Page};
use hexaforge_editor::{inspector::Kind, number};
use hexaforge_search::{Matches, scan_by, scan_masked, scan_similar};
use std::{io, ops::Range};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Hex,
    Text,
    Number,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
    Latin1,
    Legacy(Page),
}
impl Encoding {
    pub const ALL: [Self; 4 + Page::ALL.len()] = {
        let mut a = [Self::Utf8; 4 + Page::ALL.len()];
        a[1] = Self::Utf16Le;
        a[2] = Self::Utf16Be;
        a[3] = Self::Latin1;
        let mut i = 0;
        while i < Page::ALL.len() {
            a[4 + i] = Self::Legacy(Page::ALL[i]);
            i += 1;
        }
        a
    };
    pub fn text(self) -> hexaforge_editor::text::Encoding {
        use hexaforge_editor::text::Encoding as E;
        match self {
            Self::Utf8 => E::Utf8,
            Self::Utf16Le => E::Utf16Le,
            Self::Utf16Be => E::Utf16Be,
            Self::Latin1 => E::Latin1,
            Self::Legacy(p) => E::Legacy(p),
        }
    }
    pub fn label(self) -> &'static str {
        if self == Self::Latin1 {
            "Latin-1"
        } else {
            self.text().name()
        }
    }
    fn encode(self, value: &str) -> io::Result<Vec<u8>> {
        self.text().bytes(value)
    }
}

pub const NUMBERS: &[(&str, Kind)] = &[
    ("UInt8", Uint(1)),
    ("Int8", Int(1)),
    ("UInt16", Uint(2)),
    ("Int16", Int(2)),
    ("UInt32", Uint(4)),
    ("Int32", Int(4)),
    ("UInt64", Uint(8)),
    ("Int64", Int(8)),
    ("Float32", Float(4)),
    ("Float64", Float(8)),
];

pub const MIN_SIMILARITY: u8 = 50;

/// Réglage commun à la recherche dans le document et dans plusieurs fichiers.
pub fn similarity(ui: &mut eframe::egui::Ui, settings: &mut Settings) {
    ui.add_enabled_ui(settings.mode != Mode::Number, |ui| {
        ui.label(tr("Similitude"));
        ui.add(
            eframe::egui::DragValue::new(&mut settings.similarity)
                .range(MIN_SIMILARITY..=100)
                .suffix(" %"),
        )
        .on_hover_text(tr(
            "Part minimale d’octets identiques, sans compter les jokers. 100 % cherche le motif exact.",
        ));
    });
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub mode: Mode,
    pub kind: Kind,
    pub encoding: Encoding,
    pub ignore_case: bool,
    pub alignment: u64,
    pub suffixes: bool,
    pub tolerance: f64,
    /// Part minimale d’octets identiques, en pour cent. 100 cherche le motif exact.
    pub similarity: u8,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            mode: Mode::Hex,
            kind: Uint(4),
            encoding: Encoding::Utf8,
            ignore_case: false,
            alignment: 1,
            suffixes: true,
            tolerance: 0.,
            similarity: 100,
        }
    }
}
#[derive(Default)]
pub struct Pattern {
    bytes: Vec<u8>,
    masks: Vec<u8>,
}
impl Pattern {
    fn push(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        self.masks.resize(self.bytes.len(), 255);
    }
    fn exact(bytes: Vec<u8>) -> Self {
        Self {
            masks: vec![255; bytes.len()],
            bytes,
        }
    }
    pub fn signature(input: &str) -> io::Result<Self> {
        let pattern = Self::parse(input, false)?;
        if pattern.bytes.is_empty()
            || pattern.bytes.len() > 2048
            || pattern.masks.iter().all(|&m| m == 0)
        {
            return Err(io::Error::other(tr("Signature vide ou trop longue")));
        }
        Ok(pattern)
    }
    pub fn masked(&self) -> (&[u8], &[u8]) {
        (&self.bytes, &self.masks)
    }
    pub fn matches_at(&self, source: &Snapshot, at: u64) -> bool {
        let size = self.bytes.len() as u64;
        if at.checked_add(size).is_none_or(|end| end > source.len()) {
            return false;
        }
        source.slice(at..at + size).is_ok_and(|data| {
            data.iter()
                .zip(&self.bytes)
                .zip(&self.masks)
                .all(|((&b, &v), &mask)| b & mask == v)
        })
    }
    fn parse(mut input: &str, default_big: bool) -> io::Result<Self> {
        let mut pattern = Self::default();
        let err = || {
            io::Error::other(tr(
                "Motif incorrect. Exemple — DE AD ?? ?F 3? \"PK\" u16be(42)",
            ))
        };
        while !input.is_empty() {
            input = input.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
            if input.is_empty() {
                break;
            }
            if input.starts_with('"') {
                let mut stream = serde_json::Deserializer::from_str(input).into_iter::<String>();
                let value = stream.next().ok_or_else(err)??;
                pattern.push(value.as_bytes());
                input = &input[stream.byte_offset()..];
                continue;
            }
            if input.starts_with(['u', 'i', 's', 'f'])
                && input.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
                && let Some(n) = input.as_bytes().iter().take(6).position(|&b| b == b'(')
                && input[..n].bytes().all(|b| b.is_ascii_alphanumeric())
            {
                let (name, rest) = (&input[..n], &input[n + 1..]);
                let (value, after) = rest.split_once(')').ok_or_else(err)?;
                let (name, big) = if let Some(tag) = name.strip_suffix("be") {
                    (tag, true)
                } else if let Some(tag) = name.strip_suffix("le") {
                    (tag, false)
                } else {
                    (name, default_big)
                };
                let width = match &name[1..] {
                    "8" => 1,
                    "16" => 2,
                    "24" => 3,
                    "32" => 4,
                    "40" => 5,
                    "48" => 6,
                    "56" => 7,
                    "64" => 8,
                    _ => return Err(err()),
                };
                let kind = match name.as_bytes()[0] {
                    b'u' => Uint(width),
                    b'i' | b's' => Int(width),
                    b'f' if matches!(width, 2 | 4 | 8) => Float(width),
                    _ => return Err(err()),
                };
                pattern.push(&encode(kind, value, big)?);
                input = after;
                continue;
            }
            input = input
                .strip_prefix("0x")
                .or_else(|| input.strip_prefix("0X"))
                .unwrap_or(input);
            let pair = input.get(..2).ok_or_else(err)?;
            let (mut value, mut mask) = (0, 0);
            for b in pair.bytes() {
                value <<= 4;
                mask <<= 4;
                if b != b'?' {
                    value |= (b as char).to_digit(16).ok_or_else(err)? as u8;
                    mask |= 15;
                }
            }
            pattern.bytes.push(value);
            pattern.masks.push(mask);
            input = &input[2..];
        }
        Ok(pattern)
    }
}
fn encode(kind: Kind, input: &str, big: bool) -> io::Result<Vec<u8>> {
    let width = kind.width(&[]);
    if matches!(kind, Uint(_)) {
        kind.encode(&number(input)?.to_string(), width, big)
    } else {
        kind.encode(input, width, big)
    }
}
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Value {
    Integer(i128),
    Real(f64),
}
fn numeric(kind: Kind, big: bool, data: &[u8]) -> Value {
    let mut buf = [0; 8];
    buf[..data.len()].copy_from_slice(data);
    if big {
        buf[..data.len()].reverse();
    }
    let bits = u64::from_le_bytes(buf);
    match kind {
        Float(4) => Value::Real(f32::from_bits(bits as u32) as f64),
        Float(8) => Value::Real(f64::from_bits(bits)),
        Int(n) => {
            let shift = 64 - n * 8;
            Value::Integer((((bits << shift) as i64) >> shift) as i128)
        }
        _ => Value::Integer(bits as i128),
    }
}
pub enum Query {
    Pattern(Pattern),
    Similar(Pattern, u8),
    Between {
        kind: Kind,
        big: bool,
        low: Value,
        high: Value,
    },
}
impl Query {
    pub fn width(&self) -> usize {
        match self {
            Self::Pattern(p) | Self::Similar(p, _) => p.bytes.len(),
            Self::Between { kind, .. } => kind.width(&[]),
        }
    }
    pub fn scan(
        &self,
        source: &Snapshot,
        range: Range<u64>,
        options: impl Into<hexaforge_search::Options>,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Matches> {
        match self {
            Self::Pattern(p) => scan_masked(source, range, &p.bytes, &p.masks, options, progress),
            Self::Similar(p, percent) => scan_similar(
                source, range, &p.bytes, &p.masks, *percent, options, progress,
            ),
            Self::Between {
                kind,
                big,
                low,
                high,
            } => scan_by(
                source,
                range,
                kind.width(&[]),
                options,
                |window| {
                    let v = numeric(*kind, *big, window);
                    *low <= v && v <= *high
                },
                progress,
            ),
        }
    }
}

impl Settings {
    pub fn resolve(self, input: &str, big: bool) -> (Self, &str) {
        let Some((value, suffix)) = input.rsplit_once(',').filter(|_| self.suffixes) else {
            return (self, input);
        };
        let mut settings = self;
        let suffix = suffix.trim().to_ascii_lowercase();
        match suffix.as_str() {
            "h" => settings.mode = Mode::Hex,
            "s" | "a" | "u" | "e" => {
                settings.mode = Mode::Text;
                settings.encoding = match suffix.as_str() {
                    "a" => Encoding::Latin1,
                    "u" if big => Encoding::Utf16Be,
                    "u" => Encoding::Utf16Le,
                    "e" => Encoding::Legacy(Page::Ebcdic),
                    _ => self.encoding,
                };
            }
            ty => {
                settings.mode = Mode::Number;
                settings.kind = match ty {
                    "i8" => Int(1),
                    "i16" => Int(2),
                    "i32" => Int(4),
                    "i64" => Int(8),
                    "ui8" => Uint(1),
                    "ui16" => Uint(2),
                    "ui32" => Uint(4),
                    "ui64" => Uint(8),
                    "f" => Float(4),
                    "lf" => Float(8),
                    _ => return (self, input),
                };
            }
        }
        (settings, value)
    }
    pub fn preview(self, input: &str, big: bool) -> io::Result<String> {
        let (settings, value) = self.resolve(input, big);
        let label = match settings.mode {
            Mode::Hex => "Hex",
            Mode::Text => settings.encoding.label(),
            Mode::Number => NUMBERS
                .iter()
                .find(|(_, k)| *k == settings.kind)
                .map_or(tr("Nombre"), |(name, _)| *name),
        };
        let bytes = match settings.compile_value(value, big)? {
            Query::Pattern(p) | Query::Similar(p, _) => {
                let mut out = String::new();
                for (i, (&byte, &mask)) in p.bytes.iter().zip(&p.masks).take(32).enumerate() {
                    if i > 0 {
                        out.push(' ');
                    }
                    for shift in [4, 0] {
                        out.push(if (mask >> shift) & 15 == 0 {
                            '?'
                        } else {
                            b"0123456789ABCDEF"[((byte >> shift) & 15) as usize] as char
                        });
                    }
                }
                if p.bytes.len() > 32 {
                    out.push_str(" …");
                }
                format!("{} o   {out}", p.bytes.len())
            }
            Query::Between {
                kind, low, high, ..
            } => {
                let show = |v: Value| match v {
                    Value::Real(n) => n.to_string(),
                    Value::Integer(n) => n.to_string(),
                };
                let bytes = |s: &str| encode(kind, s, big).map(|v| crate::tab::hex_string(&v));
                if value.contains("..") {
                    let (l, r) = value.split_once("..").unwrap();
                    format!("{}  →  {}", bytes(l)?, bytes(r)?)
                } else {
                    format!("{}   [{} … {}]", bytes(value)?, show(low), show(high))
                }
            }
        };
        Ok(format!("{label}   ·   {bytes}"))
    }
    pub fn compile(self, input: &str, big: bool) -> io::Result<Query> {
        let (settings, value) = self.resolve(input, big);
        Ok(match settings.compile_value(value, big)? {
            Query::Pattern(p) if settings.approximate() => {
                Query::Similar(p, settings.similarity.max(MIN_SIMILARITY))
            }
            query => query,
        })
    }
    /// Un nombre a sa propre tolérance : la similitude porte sur les octets d’un motif.
    pub fn approximate(self) -> bool {
        self.similarity < 100 && self.mode != Mode::Number
    }
    fn compile_value(self, input: &str, big: bool) -> io::Result<Query> {
        let p = match self.mode {
            Mode::Hex => Pattern::parse(input, big)?,
            Mode::Text => {
                let mut p = Pattern::exact(self.encoding.encode(input)?);
                if self.ignore_case {
                    let mut at = 0;
                    for c in input.chars() {
                        let width = match self.encoding {
                            Encoding::Legacy(page) => {
                                page.width(p.bytes[at], p.bytes.get(at + 1).copied())
                            }
                            Encoding::Latin1 => 1,
                            Encoding::Utf8 => c.len_utf8(),
                            Encoding::Utf16Be | Encoding::Utf16Le => c.len_utf16() * 2,
                        };
                        if c.is_ascii_alphabetic() {
                            let low = at + usize::from(self.encoding == Encoding::Utf16Be);
                            p.masks[low] = if self.encoding == Encoding::Legacy(Page::Ebcdic) {
                                0xbf
                            } else {
                                0xdf
                            };
                        }
                        at += width;
                    }
                }
                p
            }
            Mode::Number => {
                if let Some((low, high)) = input.split_once("..") {
                    let value = |s: &str| -> io::Result<Value> {
                        Ok(numeric(self.kind, big, &encode(self.kind, s, big)?))
                    };
                    let (low, high) = (value(low)?, value(high)?);
                    if !matches!(
                        low.partial_cmp(&high),
                        Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
                    ) {
                        return Err(io::Error::other(tr(
                            "Intervalle invalide. Saisissez la borne basse en premier.",
                        )));
                    }
                    return Ok(Query::Between {
                        kind: self.kind,
                        big,
                        low,
                        high,
                    });
                }
                let bytes = encode(self.kind, input, big)?;
                if matches!(self.kind, Float(_)) && self.tolerance != 0. {
                    let Value::Real(v) = numeric(self.kind, big, &bytes) else {
                        return Err(io::Error::other(tr("Taille de flottant incorrecte")));
                    };
                    if !self.tolerance.is_finite() || self.tolerance < 0. || !v.is_finite() {
                        return Err(io::Error::other(tr(
                            "Nombre fini et tolérance positive attendus",
                        )));
                    }
                    return Ok(Query::Between {
                        kind: self.kind,
                        big,
                        low: Value::Real(v - self.tolerance),
                        high: Value::Real(v + self.tolerance),
                    });
                }
                Pattern::exact(bytes)
            }
        };
        if !(1..=1 << 20).contains(&p.bytes.len()) {
            return Err(io::Error::other(tr(
                "Saisissez un motif de 1 octet à 1 Mio",
            )));
        }
        Ok(Query::Pattern(p))
    }

    pub fn replacement(self, input: &str, big: bool) -> io::Result<Vec<u8>> {
        if input.is_empty() {
            return Ok(vec![]);
        }
        let spec = Self {
            ignore_case: false,
            tolerance: 0.,
            similarity: 100,
            ..self
        };
        match spec.compile(input, big)? {
            Query::Pattern(p) if p.masks.iter().all(|&m| m == 255) => Ok(p.bytes),
            _ => Err(io::Error::other(tr(
                "La valeur de remplacement doit être exacte",
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn find(settings: Settings, input: &str, big: bool, bytes: &[u8]) -> io::Result<Vec<u64>> {
        let query = settings.compile(input, big)?;
        let hits = query.scan(
            &Snapshot::bytes(bytes.to_vec()),
            0..bytes.len() as u64,
            settings.alignment,
            |_, _| true,
        )?;
        Ok((0..hits.len()).map(|i| hits.get(i).unwrap()).collect())
    }

    #[test]
    fn mixed_wildcard_text_and_typed_fields_are_strict() {
        let s = Settings::default();
        let data = [0xf0, 6, 0x50, 0x4b, 0x1f, 0x39, 0, 42, 255, 255];
        assert_eq!(
            find(
                s,
                r#"f0 u8(6) "PK" ?F 3? u16be(42) i16le(-1)"#,
                false,
                &data
            )
            .unwrap(),
            [0]
        );
        assert_eq!(find(s, "0xF0 ?? 50 4B", true, &data).unwrap(), [0]);
        assert!(find(s, "0xFF 01", false, &data).unwrap().is_empty());
        for bad in [
            "",
            "???",
            "0x1",
            "u16be(65536)",
            "0xZZ",
            "i8(-129)",
            "f8(5)",
            "\"no end",
            "f0 u8(",
        ] {
            assert!(s.compile(bad, false).is_err(), "{bad}");
        }
        assert!(s.replacement("??", true).is_err());
    }
    #[test]
    fn numbers_match_bit_patterns_and_inclusive_ranges_without_losing_precision() {
        for &(name, kind) in NUMBERS {
            let value = match kind {
                Uint(_) => "42",
                Int(_) => "-42",
                _ => "-42.5",
            };
            let s = Settings {
                mode: Mode::Number,
                kind,
                ..Default::default()
            };
            for big in [true, false] {
                let bytes = encode(kind, value, big).unwrap();
                assert_eq!(find(s, value, big, &bytes).unwrap(), [0], "{name}");
                assert_eq!(
                    find(s, &format!("{value}..{value}"), big, &bytes).unwrap(),
                    [0],
                    "{name}"
                );
                if bytes.len() > 1 {
                    assert!(find(s, value, !big, &bytes).unwrap().is_empty(), "{name}");
                }
            }
        }
        let mut s = Settings {
            mode: Mode::Number,
            kind: Uint(8),
            alignment: 8,
            ..Default::default()
        };
        let data = [(u64::MAX - 1).to_be_bytes(), u64::MAX.to_be_bytes()].concat();
        assert_eq!(
            find(s, "18446744073709551615..18446744073709551615", true, &data).unwrap(),
            [8]
        );
        assert!(s.compile("5..4", true).is_err());
        s.kind = Float(8);
        assert!(s.compile("NaN..4", false).is_err());
        assert!(
            find(s, "-5..42", true, &f64::NAN.to_be_bytes())
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn suffixes_preview_and_exact_replacements() -> io::Result<()> {
        let mut settings = Settings::default();
        assert_eq!(find(settings, "453f,h", false, b"E?")?, [0]);
        assert_eq!(find(settings, "0x100,i32", false, &[0, 1, 0, 0])?, [0]);
        assert_eq!(find(settings, "2.5,lf", true, &2.5f64.to_be_bytes())?, [0]);
        assert_eq!(find(settings, "5,ui16", true, &[0, 5])?, [0]);
        assert_eq!(find(settings, "é,a", true, &[233])?, [0]);
        assert_eq!(find(settings, "Aa,u", true, &[0, 65, 0, 97])?, [0]);
        assert_eq!(
            find(
                settings,
                "Hi 42!,e",
                true,
                &[0xc8, 0x89, 0x40, 0xf4, 0xf2, 0x5a]
            )?,
            [0]
        );
        assert!(
            settings
                .preview("00 ?A F? ?? u16be(15)", false)?
                .contains("00 ?A F? ?? 00 0F")
        );
        assert!(settings.preview("256,ui16", true)?.contains("01 00"));
        settings.mode = Mode::Text;
        settings.suffixes = false;
        assert_eq!(find(settings, "123,h", false, b"123,h")?, [0]);
        Ok(())
    }
    #[test]
    fn float_tolerance_rejects_non_finite_targets_and_keeps_replacement_exact() -> io::Result<()> {
        let s = Settings {
            tolerance: 0.125,
            ..Default::default()
        };
        let data = [1.875f32, 2.0, 2.125, 2.25, f32::NAN]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect::<Vec<_>>();
        assert_eq!(find(s, "2,f", false, &data)?, [0, 4, 8]);
        assert_eq!(s.replacement("2,f", false)?, 2.0f32.to_le_bytes());
        assert!(s.compile("NaN,f", true).is_err());
        assert!(s.preview("2,lf", true)?.contains("1.875"));
        Ok(())
    }
    #[test]
    fn text_respects_encoding_and_ascii_case() {
        for encoding in Encoding::ALL {
            let s = Settings {
                mode: Mode::Text,
                encoding,
                ignore_case: true,
                ..Default::default()
            };
            let sample = encoding.encode("AzA").unwrap();
            assert_eq!(find(s, "aza", false, &sample).unwrap(), [0]);
            let Ok(bytes) = encoding.encode("Été") else {
                continue;
            };
            assert_eq!(find(s, "ÉTé", false, &bytes).unwrap(), [0]);
            assert!(find(s, "été", false, &bytes).unwrap().is_empty());
            assert_eq!(s.replacement("Été", false).unwrap(), bytes);
        }
        assert!(Encoding::Latin1.encode("λ").is_err());
    }
}
