//! Structured values are decoded directly into read-only fields. No intermediate
//! object tree and no allocation based on an unchecked size in the input.
mod bson;
mod compact;
mod json;
mod ubjson;

use super::*;
use crate::language::EnvValue;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::text::table::Table;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
enum Wire {
    Json,
    Bson(u8),
    Cbor,
    Msgpack,
    Ubjson { bj: bool, tag: Option<u8> },
}

impl Engine<'_, '_> {
    pub(super) fn decode(
        &mut self,
        field: &mut Field,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let line = at.line;
        let format = field.type_name.clone();
        let kind = match (format.as_str(), args) {
            ("Json", [_]) => Some(Wire::Json),
            ("Bson", [_]) => Some(Wire::Bson(3)),
            ("Cbor", [_]) => Some(Wire::Cbor),
            ("Msgpack", [_]) => Some(Wire::Msgpack),
            ("Bjdata" | "Ubjson", [_]) => Some(Wire::Ubjson {
                bj: format == "Bjdata",
                tag: None,
            }),
            ("EncodedString", [_, _]) => None,
            _ => {
                return Err(Error::new(
                    line,
                    say!("Décodeur ou arguments invalides · {format}" => "Invalid decoder or arguments · {format}"),
                ));
            }
        };
        let (section, range) = self.span(&args[0], parent, at)?;
        let len = range.end - range.start;
        field.range.end = self.checked(at, len)?;
        self.budget
            .charge(line, len.try_into().unwrap_or(usize::MAX))?;
        let data = self.span_bytes(section, range, line)?;
        field.read_only = true;
        if let Some(kind) = kind {
            let mut reader = Reader {
                data: &data,
                pos: 0,
                at,
                format: &format,
                budget: self.budget,
                keys: BTreeSet::new(),
                array_limit: self.program.pragmas.array,
            };
            if matches!(kind, Wire::Json) && data.starts_with(&[0xef, 0xbb, 0xbf]) {
                reader.pos = 3;
            }
            reader.skip(kind);
            reader.read(field, at.depth, kind)?;
            reader.skip(kind);
            if reader.pos != data.len() {
                return Err(reader.bad(tr("Données après la valeur")));
            }
            field.type_name = format;
        } else {
            let EnvValue::Text(definition) = self.pattern_value(&args[1], parent, at)? else {
                return Err(Error::new(line, tr("Table de décodage attendue en texte")));
            };
            self.budget.charge(line, 128 * definition.len())?;
            let table = Table::parse(&definition).map_err(|e| Error::new(line, e.to_string()))?;
            let input = Snapshot::bytes(data);
            let mut offset = 0;
            let mut unknown = 0;
            while offset < len {
                self.budget.check(line, offset)?;
                let page = table
                    .page(&input, offset..len)
                    .map_err(|e| Error::new(line, e.to_string()))?;
                if field.value.len() + page.text.len() > self.budget.limits.value_bytes.min(65536) {
                    return Err(Error::new(line, tr("Chaîne décodée trop longue")));
                }
                field.value.push_str(&page.text);
                unknown += page.unmapped;
                offset = page.end;
            }
            if unknown > 0 {
                field.diagnostic = Some(
                    say!("Octets sans correspondance · {unknown}" => "Unmapped bytes · {unknown}"),
                );
            }
        }
        self.register_decoded(field, line)
    }

    fn register_decoded(&mut self, field: &Field, line: usize) -> Result<()> {
        self.budget
            .charge(line, 2 * field.value.len() + field.path.len() + 96)?;
        if let Some(n) = field.integer {
            self.values.insert(field.path.clone(), n);
        } else if field.children.is_empty() {
            self.memory
                .decoded
                .insert(field.path.clone(), field.value.clone());
        }
        for child in &field.children {
            self.register_decoded(child, line)?;
        }
        Ok(())
    }
}

struct Reader<'a, 'b> {
    data: &'a [u8],
    pos: usize,
    at: Place,
    format: &'a str,
    budget: &'a mut Budget<'b>,
    keys: BTreeSet<String>,
    array_limit: u64,
}

impl<'a> Reader<'a, '_> {
    fn bad(&self, why: &str) -> Error {
        Error::data(
            self.at.line,
            format!("{} · +0x{:X} · {why}", self.format, self.pos),
        )
    }
    fn limit(&self, why: &str) -> Error {
        Error::new(self.at.line, format!("{} · {why}", self.format))
    }
    fn peek(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }
    fn byte(&mut self) -> Result<u8> {
        let b = self.peek().ok_or_else(|| self.bad(tr("Valeur tronquée")))?;
        self.pos += 1;
        Ok(b)
    }
    fn eat(&mut self, b: u8) -> bool {
        if self.peek() != Some(b) {
            return false;
        }
        self.pos += 1;
        true
    }
    fn take(&mut self, n: u64) -> Result<&'a [u8]> {
        if n > (self.data.len() - self.pos) as u64 {
            return Err(self.bad(tr("Longueur hors du champ source")));
        }
        let start = self.pos;
        self.pos += n as usize;
        Ok(&self.data[start..self.pos])
    }
    fn bound(&self, n: u64) -> Result<()> {
        if n > self.budget.limits.value_bytes.min(65536) as u64 {
            return Err(self.limit(tr("Valeur trop longue")));
        }
        Ok(())
    }
    fn text(&mut self, n: u64) -> Result<&'a str> {
        self.bound(n)?;
        std::str::from_utf8(self.take(n)?).map_err(|_| self.bad(tr("UTF-8 invalide")))
    }
    fn uint(&mut self, width: u8, little: bool) -> Result<u64> {
        let mut bytes = [0; 8];
        let raw = self.take(width.into())?;
        if little {
            bytes[..raw.len()].copy_from_slice(raw);
            Ok(u64::from_le_bytes(bytes))
        } else {
            bytes[8 - raw.len()..].copy_from_slice(raw);
            Ok(u64::from_be_bytes(bytes))
        }
    }
    fn int(&mut self, width: u8, little: bool) -> Result<i128> {
        let shift = 64 - width * 8;
        Ok(i128::from(
            ((self.uint(width, little)? << shift) as i64) >> shift,
        ))
    }
    fn float(&mut self, f: &mut Field, width: u8, little: bool) -> Result<()> {
        let raw = self.uint(width, little)?;
        let text = match width {
            2 => half::f16::from_bits(raw as u16).to_string(),
            4 => f32::from_bits(raw as u32).to_string(),
            _ => f64::from_bits(raw).to_string(),
        };
        set(f, "double", text);
        Ok(())
    }
    fn skip(&mut self, kind: Wire) {
        match kind {
            Wire::Json => {
                while matches!(self.peek(), Some(b' ' | b'\n' | b'\t' | b'\r')) {
                    self.pos += 1;
                }
            }
            Wire::Ubjson { tag: None, .. } => while self.eat(b'N') {},
            _ => {}
        }
    }
    fn read(&mut self, field: &mut Field, depth: usize, kind: Wire) -> Result<()> {
        match kind {
            Wire::Json => self.json(field, depth),
            Wire::Cbor => self.cbor(field, depth),
            Wire::Msgpack => self.msgpack(field, depth),
            Wire::Bson(tag) => self.bson(field, depth, tag),
            Wire::Ubjson { bj, tag } => self.ubjson(field, depth, bj, tag),
        }
    }
    fn child(
        &mut self,
        parent: &mut Field,
        depth: usize,
        key: Option<String>,
        kind: Wire,
    ) -> Result<()> {
        let index = parent.children.len();
        if key.is_none() && index as u64 >= self.array_limit {
            return Err(self.limit(tr("Nombre d’éléments supérieur à array_limit")));
        }
        let (name, suffix) = if let Some(name) = key {
            let simple = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            let suffix = if simple {
                format!(".{name}")
            } else {
                format!("[{:?}]", name)
            };
            (name, suffix)
        } else {
            let name = format!("[{index}]");
            (name.clone(), name)
        };
        if parent.path.len() + suffix.len() > 2048 {
            return Err(self.limit(tr("Chemin de champ trop long")));
        }
        let path = format!("{}{suffix}", parent.path);
        let line = self.at.line;
        let start = self.at.pos + self.pos as u64;
        self.budget
            .field(line, depth + 1, &path, start.saturating_sub(self.at.lower))?;
        if !self.keys.insert(path.clone()) {
            return Err(self.bad(tr("Clé d’objet en double")));
        }
        let mut field = Field::new(name, start..start, "", "");
        field.path = path;
        field.line = Some(line);
        field.read_only = true;
        self.read(&mut field, depth + 1, kind)?;
        field.range.end = self.at.pos + self.pos as u64;
        parent.children.push(field);
        Ok(())
    }
}

fn set(f: &mut Field, ty: &str, value: impl Into<String>) {
    f.type_name = ty.into();
    f.value = value.into();
    f.color = match ty {
        "Array" | "Object" => [114, 211, 183],
        "string" => [235, 190, 115],
        "double" => [202, 166, 255],
        _ => [111, 191, 241],
    };
}
fn integer(f: &mut Field, n: i128) {
    set(f, if n < 0 { "s64" } else { "u64" }, n.to_string());
    f.integer = Some(n);
}
fn boolean(f: &mut Field, flag: bool) {
    set(f, "bool", flag.to_string());
    f.integer = Some(flag.into());
}
fn container(f: &mut Field, object: bool) {
    let count = f.children.len();
    if object {
        set(f, "Object", format!("{{{count}}}"));
    } else {
        set(f, "Array", format!("[{count}]"));
    }
}
fn binary(f: &mut Field, data: &[u8]) {
    use std::fmt::Write;
    let mut value = String::new();
    for b in data.iter().take(32) {
        if !value.is_empty() {
            value.push(' ');
        }
        let _ = write!(value, "{b:02X}");
    }
    if data.len() > 32 {
        let _ = write!(value, " … ({} o)", data.len());
    }
    set(f, "binary", value);
}
