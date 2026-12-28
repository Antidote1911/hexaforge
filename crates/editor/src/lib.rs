pub mod assembly;
pub mod calculator;
mod changes;
pub mod columns;
pub mod inspector;
pub mod lines;
pub mod operations;
pub mod predicate;
pub mod sort;
pub mod symbols;
pub mod text;
use hexaforge_core::Document;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::{io, ops::Range};

/// Caret positions may include EOF. The active end and anchor are byte indices,
/// while selection() always returns a bounded half-open range.
#[derive(Default, Clone)]
pub struct Cursor {
    pub pos: u64,
    pub anchor: Option<u64>,
    pub high: Option<u8>,
    pub digits: String,
    pub ascii: bool,
    pub insert: bool,
    pub reveal: bool,
}

impl Cursor {
    pub fn selection(&self, len: u64) -> Option<Range<u64>> {
        let anchor = self.anchor?;
        let r = self.pos.min(anchor)..self.pos.max(anchor).saturating_add(1).min(len);
        (!r.is_empty()).then_some(r)
    }
    pub fn selected_or_byte(&self, len: u64) -> Range<u64> {
        self.selection(len)
            .unwrap_or(self.pos..self.pos.saturating_add(1).min(len))
    }
    pub fn go(&mut self, pos: u64, extend: bool, len: u64) {
        self.cancel_partial();
        self.anchor = if extend {
            Some(self.anchor.unwrap_or(self.pos))
        } else {
            None
        };
        self.pos = pos.min(len);
        self.reveal = true;
    }
    pub fn select(&mut self, range: Range<u64>) {
        self.go(range.start, false, range.end);
        if !range.is_empty() {
            self.anchor = Some(range.end - 1);
        }
    }
    pub fn reverse(&mut self) {
        if let Some(a) = self.anchor {
            self.anchor = Some(self.pos);
            self.pos = a;
            self.reveal = true;
            self.high = None;
        }
    }
    pub fn write(
        &mut self,
        doc: &mut Document,
        data: Vec<u8>,
        label: &'static str,
    ) -> io::Result<()> {
        self.write_snapshot(doc, hexaforge_core::Snapshot::bytes(data), label)
    }
    pub fn write_snapshot(
        &mut self,
        doc: &mut Document,
        data: hexaforge_core::Snapshot,
        label: &'static str,
    ) -> io::Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let start = self.selection(doc.len()).map_or(self.pos, |r| r.start);
        let after = start
            .checked_add(data.len())
            .ok_or_else(|| io::Error::other(tr("Adresse trop grande")))?;
        let dest = self.selection(doc.len()).unwrap_or_else(|| {
            start..if self.insert {
                start
            } else {
                after.min(doc.len())
            }
        });
        doc.replace_snapshot(dest, data, label)?;
        self.go(after, false, doc.len());
        Ok(())
    }
    pub fn cancel_partial(&mut self) -> bool {
        let pending = self.high.take().is_some() || !self.digits.is_empty();
        self.digits.clear();
        pending
    }
    pub fn type_number(
        &mut self,
        doc: &mut Document,
        text: &str,
        radix: u32,
        width: usize,
    ) -> io::Result<()> {
        if !matches!((radix, width), (2, 8) | (8, 3) | (10, 3)) {
            return Err(io::Error::other(tr("Format de cellule invalide")));
        }
        if !doc.capabilities().editable() {
            return Err(io::Error::other(tr("Document en lecture seule")));
        }
        let mut digits = self.digits.clone();
        let mut bytes = Vec::new();
        for ch in text.chars().filter(|ch| !ch.is_whitespace()) {
            if !ch.is_digit(radix) {
                return Err(io::Error::other(
                    say!("Chiffre attendu en base {radix}" => "Expected a base-{radix} digit"),
                ));
            }
            digits.push(ch);
            if digits.len() == width {
                bytes.push(
                    u8::from_str_radix(&digits, radix)
                        .map_err(|_| io::Error::other(tr("Valeur supérieure à un octet")))?,
                );
                digits.clear();
            }
        }
        self.write(doc, bytes, "Saisie numérique")?;
        self.digits = digits;
        Ok(())
    }
    pub fn type_text(&mut self, doc: &mut Document, text: &str) -> io::Result<()> {
        if self.ascii {
            return self.write(doc, text.as_bytes().to_vec(), "Saisie de texte");
        }
        if !doc.capabilities().editable() {
            return Err(io::Error::other(tr("Document en lecture seule")));
        }
        let mut bytes = Vec::new();
        let mut high = self.high;
        for c in text.chars().filter(|c| !c.is_whitespace()) {
            let digit = c
                .to_digit(16)
                .ok_or_else(|| io::Error::other(tr("Chiffre hexadécimal attendu")))?
                as u8;
            if let Some(h) = high.take() {
                bytes.push(h << 4 | digit);
            } else {
                high = Some(digit);
            }
        }
        self.write(doc, bytes, "Saisie hexadécimale")?;
        self.high = high;
        Ok(())
    }
    pub fn delete(&mut self, doc: &mut Document, back: bool) -> io::Result<()> {
        if back && (self.high.take().is_some() || self.digits.pop().is_some()) {
            return Ok(());
        }
        let range = self.selection(doc.len()).unwrap_or_else(|| {
            if back {
                self.pos.saturating_sub(1)..self.pos
            } else {
                self.selected_or_byte(doc.len())
            }
        });
        if !range.is_empty() {
            let start = range.start;
            doc.replace(range, Vec::new(), "Suppression")?;
            self.go(start, false, doc.len());
        }
        Ok(())
    }
}

pub fn parse_bytes(input: &str) -> io::Result<Vec<u8>> {
    let input = input.replace("0x", "").replace("0X", "");
    let digits: Vec<_> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace() && *b != b',')
        .collect();
    if digits.is_empty()
        || !digits.len().is_multiple_of(2)
        || !digits.iter().all(u8::is_ascii_hexdigit)
    {
        return Err(io::Error::other(tr(
            "Attendu des paires hexadécimales, par exemple DE AD BE EF",
        )));
    }
    Ok(digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| {
            ((p[0] as char).to_digit(16).unwrap() * 16 + (p[1] as char).to_digit(16).unwrap()) as u8
        })
        .collect())
}

pub fn number(input: &str) -> io::Result<u64> {
    let s = input.trim().replace('_', "");
    let s = s.to_ascii_lowercase();
    let (radix, digits) = if let Some(v) = s.strip_prefix("0x") {
        (16, v)
    } else if let Some(v) = s.strip_prefix("0b") {
        (2, v)
    } else if let Some(v) = s.strip_prefix("0o") {
        (8, v)
    } else if let Some(v) = s.strip_prefix("0d") {
        (10, v)
    } else if let Some(v) = s.strip_suffix('h') {
        (16, v)
    } else if let Some(v) = s.strip_suffix('b') {
        (2, v)
    } else if let Some(v) = s.strip_suffix('o') {
        (8, v)
    } else if let Some(v) = s.strip_suffix('d') {
        (10, v)
    } else {
        (10, s.as_str())
    };
    u64::from_str_radix(digits, radix)
        .map_err(|_| io::Error::other(tr("Nombre attendu en base 2, 8, 10 ou 16")))
}

/// Normalize offsets without ever converting an absolute address to a float.
pub fn address(input: &str, current: u64, len: u64) -> io::Result<u64> {
    let s = input.trim();
    let value = if let Some(n) = s.strip_prefix('+') {
        current.checked_add(number(n)?)
    } else if let Some(n) = s.strip_prefix('-') {
        current.checked_sub(number(n)?)
    } else if let Some(n) = s.strip_prefix('<') {
        len.checked_sub(number(n)?)
    } else {
        Some(number(s)?)
    };
    value
        .filter(|v| *v <= len)
        .ok_or_else(|| io::Error::other(tr("Adresse hors du document")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    #[test]
    fn insert_overwrite_and_reverse_selection() {
        let mut d = Document::from_bytes(vec![1, 2, 3], Access::Resizable);
        let mut c = Cursor::default();
        c.type_text(&mut d, "a").unwrap();
        assert!(!d.dirty());
        c.type_text(&mut d, "b").unwrap();
        c.insert = true;
        c.type_text(&mut d, "CD").unwrap();
        assert_eq!(d.snapshot().slice(0..4).unwrap(), [171, 205, 2, 3]);
        c.select(0..3);
        c.reverse();
        assert_eq!(c.selection(4), Some(0..3));
        c.write(&mut d, vec![4], "Paste").unwrap();
        assert_eq!(d.snapshot().slice(0..2).unwrap(), [4, 3]);
        c.delete(&mut d, true).unwrap();
        assert_eq!(d.snapshot().slice(0..1).unwrap(), [3]);
    }
    #[test]
    fn input_bounds() {
        assert_eq!(address("+0x40", 1 << 32, 1 << 33).unwrap(), (1 << 32) + 64);
        assert!(address("+1", u64::MAX, u64::MAX).is_err());
        assert_eq!(address("<3", 5, 15).unwrap(), 12);
        assert!(address("-4", 2, 15).is_err());
        assert_eq!(parse_bytes("0xFF, 0x00 42de").unwrap(), [255, 0, 66, 222]);
        assert!(parse_bytes("AAA").is_err());
    }
}

#[cfg(test)]
mod number_tests {
    use super::*;
    #[test]
    fn suffixes_prefixes_and_overflow() {
        for n in [
            "42", "0d42", "42D", "0X2A", "2aH", "0o52", "52o", "0b101010", "10_1010B",
        ] {
            assert_eq!(number(n).unwrap(), 42, "{n}");
        }
        for n in [
            "",
            "u8(1)",
            "0x",
            "0o8",
            "112b",
            "0x10000000000000000",
            "-0b10",
        ] {
            assert!(number(n).is_err(), "{n}");
        }
        assert_eq!(address("+100b", 8, 15).unwrap(), 12);
    }
}
