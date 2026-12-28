//! Bounded, declarative subset of the JSON descriptions used by ImHex.
//! Compiled once. Opening pages and exporting never re-read the description.
mod format;
#[cfg(test)]
mod tests;

use super::Row;
use format::{Expression, Operand};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::Path,
    sync::Arc,
};

const LIMIT: usize = 1 << 20;
type Tables = BTreeMap<String, Arc<[String]>>;
type Slots = [u8; 128];

#[derive(Debug, Clone)]
pub struct Description(Arc<Spec>);
impl PartialEq for Description {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for Description {}

#[derive(Debug)]
struct Spec {
    name: String,
    ops: Vec<Op>,
    first: Vec<Vec<usize>>,
}

#[derive(Debug)]
struct Op {
    name: String,
    bits: Vec<(u8, u8)>,
    fields: Vec<(usize, usize, u8)>,
    operands: Vec<Operand>,
    jump: Option<Expression>,
    data: bool,
}

fn invalid(path: &str, detail: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!("{path} · {detail}"))
}

fn keys(v: &Value, path: &str, allowed: &[&str]) -> io::Result<()> {
    for name in v
        .as_object()
        .ok_or_else(|| invalid(path, tr("objet JSON attendu")))?
        .keys()
    {
        if !allowed.contains(&name.as_str()) {
            return Err(invalid(
                &format!("{path}.{name}"),
                tr("propriété non prise en charge"),
            ));
        }
    }
    Ok(())
}

fn text<'a>(v: &'a Value, path: &str, max: usize) -> io::Result<&'a str> {
    if v.is_null() {
        return Err(invalid(path, tr("texte obligatoire absent ou nul")));
    }
    v.as_str()
        .filter(|s| {
            s.len() <= max
                && !s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
        })
        .ok_or_else(|| {
            invalid(
                path,
                say!("texte sur une ligne de {max} octets au maximum attendu" => "expected single-line text of at most {max} bytes"),
            )
        })
}

fn named<'a>(v: &'a Value, path: &str) -> io::Result<&'a str> {
    let s = text(v, path, 96)?.trim();
    if s.is_empty() {
        return Err(invalid(path, tr("nom vide")));
    }
    Ok(s)
}

fn tables(root: &Value) -> io::Result<Tables> {
    let mut result = Tables::new();
    if let Some(value) = root.get("tables") {
        for (key, table) in value
            .as_object()
            .ok_or_else(|| invalid("tables", tr("objet attendu")))?
        {
            let path = format!("tables.{key}");
            if key.is_empty()
                || key.len() > 64
                || !key.bytes().all(|c| c == b'_' || c.is_ascii_alphanumeric())
            {
                return Err(invalid(&path, tr("identifiant de table incorrect")));
            }
            let rows = table
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= 4096)
                .ok_or_else(|| invalid(&path, tr("table de 1 à 4 096 valeurs attendue")))?;
            let mut labels = Vec::new();
            for (i, item) in rows.iter().enumerate() {
                labels.push(text(item, &format!("{path}[{i}]"), 96)?.to_owned());
            }
            result.insert(key.clone(), labels.into());
        }
    }
    Ok(result)
}

impl Description {
    pub fn load(path: &Path) -> io::Result<Self> {
        if !path.metadata()?.is_file() {
            return Err(io::Error::other(tr("Fichier JSON ordinaire attendu")));
        }
        let mut bytes = Vec::new();
        std::fs::File::open(path)?
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        Self::parse(&bytes)
    }

    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() > LIMIT {
            return Err(invalid("JSON", tr("description limitée à 1 Mio")));
        }
        let root: Value =
            serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
                .map_err(|e| invalid("JSON", e))?;
        keys(
            &root,
            "$",
            &[
                "name", "opcodes", "tables", "options", "includes", "prefixes", "settings",
            ],
        )?;
        let name = named(&root["name"], "name")?.to_owned();
        for field in ["includes", "settings", "options"] {
            empty_only(&root, field)?;
        }
        let rows = root["opcodes"]
            .as_array()
            .filter(|r| !r.is_empty() && r.len() <= 4096)
            .ok_or_else(|| invalid("opcodes", tr("tableau de 1 à 4 096 définitions attendu")))?;
        let tables = tables(&root)?;
        let mut ops = Vec::new();
        let mut first = vec![Vec::new(); 256];
        for (i, v) in rows.iter().enumerate() {
            let op = Op::parse(v, &format!("opcodes[{i}]"), &tables)?;
            let (mask, bits) = op.bits[0];
            for (byte, bucket) in first.iter_mut().enumerate() {
                if (byte as u8) & mask == bits {
                    if bucket.len() == 256 {
                        return Err(invalid(
                            &format!("opcodes[{i}].mask"),
                            tr("plus de 256 règles pour le même premier octet"),
                        ));
                    }
                    bucket.push(i);
                }
            }
            ops.push(op);
        }
        empty_only(&root, "prefixes")?;
        Ok(Self(Arc::new(Spec { name, ops, first })))
    }
    pub fn name(&self) -> &str {
        &self.0.name
    }
    pub fn count(&self) -> usize {
        self.0.ops.len()
    }

    pub(super) fn decode(&self, bytes: &[u8], pos: u64, address: u64) -> io::Result<Option<Row>> {
        let Some(&head) = bytes.first() else {
            return Ok(None);
        };
        for &i in &self.0.first[head as usize] {
            let op = &self.0.ops[i];
            if bytes.len() < op.bits.len()
                || !op
                    .bits
                    .iter()
                    .zip(bytes)
                    .all(|(&(mask, bits), byte)| *byte & mask == bits)
            {
                continue;
            }
            let mut values = [0u64; 128];
            for &(field, at, shift) in &op.fields {
                values[field] = (values[field] << 1) | u64::from((bytes[at] >> shift) & 1);
            }
            let mut result = op.name.clone();
            if !op.operands.is_empty() {
                result.push(' ');
            }
            for item in &op.operands {
                item.write(&mut result, address, &values)
                    .map_err(|e| invalid(&format!("opcodes[{i}].format · 0x{pos:X}"), e))?;
            }
            let destination = op
                .jump
                .as_ref()
                .and_then(|expr| expr.eval(address, &values));
            return Ok(Some(Row {
                range: pos..pos + op.bits.len() as u64,
                address,
                text: result,
                destination,
                data: op.data,
            }));
        }
        Ok(None)
    }
}

fn empty_only(root: &Value, key: &str) -> io::Result<()> {
    if let Some(value) = root.get(key)
        && !value.as_array().is_some_and(Vec::is_empty)
    {
        return Err(invalid(
            key,
            tr("seul un tableau vide est pris en charge dans cette version"),
        ));
    }
    Ok(())
}

impl Op {
    fn parse(v: &Value, path: &str, tables: &Tables) -> io::Result<Self> {
        keys(
            v,
            path,
            &["mnemonic", "mask", "format", "metadata", "sizeof", "if"],
        )?;
        let name = named(&v["mnemonic"], &format!("{path}.mnemonic"))?.into();
        for field in ["sizeof", "if"] {
            if let Some(value) = v.get(field)
                && value.as_str() != Some("")
            {
                return Err(invalid(
                    &format!("{path}.{field}"),
                    tr("expression dynamique non prise en charge"),
                ));
            }
        }
        let p = format!("{path}.mask");
        let raw = text(&v["mask"], &p, 1024)?;
        let mask: Vec<_> = raw.bytes().filter(|c| !matches!(c, b' ' | b'\'')).collect();
        if mask.is_empty() || mask.len() > 256 || !mask.len().is_multiple_of(8) {
            return Err(invalid(
                &p,
                tr("le masque doit décrire de 1 à 32 octets entiers"),
            ));
        }
        let mut widths = [0; 128];
        let mut fields = Vec::new();
        let mut bits = vec![(0u8, 0u8); mask.len() / 8];
        for (i, c) in mask.into_iter().enumerate() {
            let shift = 7 - (i % 8) as u8;
            let (pattern, expected) = &mut bits[i / 8];
            match c {
                b'0' | b'1' => {
                    *pattern |= 1 << shift;
                    *expected |= (c - b'0') << shift;
                }
                b if b.is_ascii_alphabetic() => {
                    let slot = b as usize;
                    widths[slot] += 1;
                    if widths[slot] > 64 {
                        return Err(invalid(&p, tr("champ de plus de 64 bits")));
                    }
                    fields.push((slot, i / 8, shift));
                }
                _ => {
                    return Err(invalid(
                        &p,
                        say!("symbole inconnu au bit {i}" => "unknown symbol at bit {i}"),
                    ));
                }
            }
        }
        let p = format!("{path}.format");
        let operands = format::parse(text(&v["format"], &p, 512)?, &widths, tables)
            .map_err(|e| invalid(&p, e))?;
        let mut op = Self {
            name,
            bits,
            fields,
            operands,
            jump: None,
            data: false,
        };
        if let Some(meta) = v.get("metadata") {
            let p = format!("{path}.metadata");
            for (i, entry) in meta
                .as_array()
                .ok_or_else(|| invalid(&p, tr("tableau attendu")))?
                .iter()
                .enumerate()
            {
                let p = format!("{p}[{i}]");
                keys(entry, &p, &["type", "data"])?;
                let body = &entry["data"];
                let field = match entry["type"].as_str() {
                    Some("jump") if op.jump.is_none() && !op.data => "destination",
                    Some("data") if op.jump.is_none() && !op.data => "value",
                    _ => {
                        return Err(invalid(
                            &format!("{p}.type"),
                            tr("métadonnée inconnue ou en double"),
                        ));
                    }
                };
                keys(body, &format!("{p}.data"), &[field])?;
                let key = format!("{p}.data.{field}");
                let expr = Expression::parse(text(&body[field], &key, 128)?, &widths)
                    .map_err(|e| invalid(&key, e))?;
                if field == "destination" {
                    op.jump = Some(expr);
                } else {
                    op.data = true;
                }
            }
        }
        Ok(op)
    }
}
