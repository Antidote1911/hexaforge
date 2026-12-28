//! Tables de décodage à séquences de longueur variable.
use super::{Decoder, Encoding, Snapshot};
use crate::parse_bytes;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::{collections::HashMap, io, ops::Range};

const PAGE: usize = 4096;
const MAX_KEY: usize = 256;

#[derive(Default)]
pub struct Table {
    pub name: String,
    edges: HashMap<(u32, u8), u32>,
    values: HashMap<u32, String>,
    longest: usize,
}
fn unescape(raw: &str) -> String {
    let mut text = String::new();
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let suffix = chars.as_str();
            if let Some(tail) = suffix.strip_prefix('\\') {
                text.push('\\');
                chars = tail.chars();
                continue;
            }
            if let Some(digits) = suffix.strip_prefix('u').and_then(|v| v.get(..4))
                && digits.bytes().all(|b| b.is_ascii_hexdigit())
                && let Some(scalar) = u32::from_str_radix(digits, 16)
                    .ok()
                    .and_then(char::from_u32)
            {
                text.push(scalar);
                chars = suffix[5..].chars();
                continue;
            }
        }
        text.push(c);
    }
    text
}
impl Table {
    pub fn parse(text: &str) -> io::Result<Self> {
        let mut table = Self::default();
        for (i, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
            let invalid =
                |why: &str| io::Error::other(say!("Ligne {} — {why}" => "Line {} — {why}", i + 1));
            let line = line.trim_start();
            if line.is_empty() || line.starts_with(['#', ';']) || line.starts_with("//") {
                continue;
            }
            if let Some(name) = line.strip_prefix("-name ") {
                table.name = name.trim().to_owned();
                continue;
            }
            if line.starts_with("-description ") {
                continue;
            }
            if line.starts_with('-') {
                return Err(invalid(tr(
                    "Directive non prise en charge. Utilisez une table autonome.",
                )));
            }
            let Some((hex, value)) = line.split_once('=') else {
                continue;
            };
            let key =
                parse_bytes(hex).map_err(|_| invalid(tr("Séquence hexadécimale invalide")))?;
            if key.is_empty() {
                return Err(invalid(tr("Séquence hexadécimale vide")));
            }
            if key.len() > MAX_KEY || value.len() > 4096 {
                return Err(invalid(tr("Entrée de table trop longue")));
            }
            table.longest = table.longest.max(key.len());
            let mut node = 0;
            for b in key {
                let next = table.edges.len() + 1;
                if next > 1_000_000 {
                    return Err(invalid(tr("La table dépasse un million de préfixes")));
                }
                node = *table.edges.entry((node, b)).or_insert(next as u32);
            }
            table.values.entry(node).or_insert_with(|| {
                let value = value.trim();
                if value.is_empty() {
                    " ".into()
                } else {
                    unescape(value)
                }
            });
        }
        if table.values.is_empty() {
            return Err(io::Error::other(tr("Aucune correspondance dans la table")));
        }
        Ok(table)
    }
    pub fn entries(&self) -> usize {
        self.values.len()
    }
    fn longest_match(&self, bytes: &[u8]) -> Option<(usize, &str)> {
        let mut best = None;
        let mut node = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            let Some(&next) = self.edges.get(&(node, byte)) else {
                break;
            };
            node = next;
            if let Some(value) = self.values.get(&node) {
                best = Some((i + 1, value.as_str()));
            }
        }
        best
    }
    /// Decode without preview substitutions. A single unmapped byte is an error.
    pub fn decode_strict(&self, bytes: &[u8], limit: usize) -> io::Result<String> {
        let mut result = String::new();
        let mut pos = 0;
        while pos < bytes.len() {
            let (n, text) = self.longest_match(&bytes[pos..]).ok_or_else(|| {
                io::Error::other(
                    say!("Octet sans correspondance à 0x{pos:X}" => "Unmapped byte at 0x{pos:X}"),
                )
            })?;
            if result.len().saturating_add(text.len()) > limit {
                return Err(io::Error::other(tr("Texte décodé trop volumineux")));
            }
            result.push_str(text);
            pos += n;
        }
        Ok(result)
    }

    /// The reverse mapping must be prefix-free. Check the completed byte stream
    /// as well, since adjacent codes may form a longer key in the forward trie.
    pub fn encode_strict(&self, text: &str, limit: usize) -> io::Result<Vec<u8>> {
        use std::{
            collections::BTreeMap,
            ops::Bound::{Included, Unbounded},
        };
        let ambiguous = || io::Error::other(tr("Table ambiguë pour l’encodage"));
        let mut parent = vec![(0, 0); self.edges.len() + 1];
        for (&edge, &id) in &self.edges {
            parent[id as usize] = edge;
        }
        let mut codes = BTreeMap::new();
        for (&id, value) in &self.values {
            if value.is_empty() || codes.insert(value.as_str(), id).is_some() {
                return Err(ambiguous());
            }
        }
        if codes
            .keys()
            .zip(codes.keys().skip(1))
            .any(|(a, b)| b.starts_with(*a))
        {
            return Err(ambiguous());
        }
        let mut result = Vec::new();
        let mut rest = text;
        while !rest.is_empty() {
            let Some((&word, &id)) = codes
                .range::<str, _>((Unbounded, Included(rest)))
                .next_back()
                .filter(|(word, _)| rest.starts_with(**word))
            else {
                return Err(io::Error::other(say!(
                    "Texte absent de la table à l’octet {}" => "Text missing from the table at byte {}",
                    text.len() - rest.len()
                )));
            };
            let start = result.len();
            let mut node = id;
            while node != 0 {
                if result.len() >= limit {
                    return Err(io::Error::other(tr("Données encodées trop volumineuses")));
                }
                let (previous, byte) = parent[node as usize];
                result.push(byte);
                node = previous;
            }
            result[start..].reverse();
            rest = &rest[word.len()..];
        }
        if self.decode_strict(&result, text.len())? != text {
            return Err(ambiguous());
        }
        Ok(result)
    }

    pub fn page(&self, source: &Snapshot, range: Range<u64>) -> io::Result<Page> {
        if range.end > source.len() || range.start > range.end {
            return Err(io::Error::other(tr("Plage invalide")));
        }
        let end = range
            .end
            .min(range.start.saturating_add((PAGE + self.longest) as u64));
        let input = source.slice(range.start..end)?;
        let mut output = Page::default();
        let mut pos = 0;
        while pos < input.len().min(PAGE) && output.text.len() < 64 * 1024 {
            if let Some((n, text)) = self.longest_match(&input[pos..]) {
                output.text.push_str(text);
                pos += n;
            } else {
                use std::fmt::Write;
                let _ = write!(output.text, "⟨{:02X}⟩", input[pos]);
                output.unmapped += 1;
                pos += 1;
            }
            output.units += 1;
        }
        output.end = range.start + pos as u64;
        Ok(output)
    }
}
#[derive(Default)]
pub struct Page {
    pub text: String,
    pub end: u64,
    pub unmapped: usize,
    pub units: usize,
}
impl Page {
    pub fn decode(source: &Snapshot, range: Range<u64>, enc: Encoding) -> io::Result<Self> {
        let limit = range.end.min(range.start.saturating_add(PAGE as u64));
        let mut rd = Decoder::new(source, range, enc)?;
        let mut page = Self::default();
        while rd.position() < limit {
            let Some(c) = rd.display_char()? else {
                break;
            };
            page.text.push(c);
            page.units += 1;
        }
        page.end = rd.position();
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_round_trip_rejects_unmapped_ambiguous_and_oversize_data() -> io::Result<()> {
        let t = Table::parse("00=A\n81 02=Ω\nFF=fin")?;
        assert_eq!(t.encode_strict("ΩAfin", 4)?, [129, 2, 0, 255]);
        assert_eq!(t.decode_strict(&[129, 2, 0, 255], 6)?, "ΩAfin");
        assert!(t.encode_strict("ΩAfin", 3).is_err());
        assert!(t.decode_strict(&[129, 2, 0, 255], 5).is_err());
        assert!(t.encode_strict("X", 5).is_err());
        assert!(t.decode_strict(&[129], 9).is_err());
        for table in ["01=A\n02=A", "01=A\n02=AB", "01=A\n02=B\n0102=C"] {
            assert!(Table::parse(table)?.encode_strict("AB", 32).is_err());
        }
        Ok(())
    }
    #[test]
    fn longest_key_literal_equal_unicode_and_unknown_fallback() -> io::Result<()> {
        let t = Table::parse(
            "\u{feff}-name Test\r\n# exemple\n41=A\n4142=B\n41 42 43=C\n41=alt\n20=\n01=\\u03A9\n02==\n03=\\\\\n",
        )?;
        assert_eq!(t.name, "Test");
        assert_eq!(t.entries(), 7);
        let source = Snapshot::bytes(b"ABCABA \x01\x02\x03\xFA".to_vec());
        let p = t.page(&source, 0..source.len())?;
        assert_eq!(p.text, "CBA Ω=\\⟨FA⟩");
        assert_eq!((p.end, p.unmapped), (source.len(), 1));
        assert_eq!(t.page(&source, 0..2)?.text, "B");
        assert!(Table::parse("ZZ=x").is_err());
        assert!(Table::parse("-include sibling.tbl\n20= ").is_err());
        Ok(())
    }
    #[test]
    fn tokens_survive_page_boundaries_in_tables_and_unicode() -> io::Result<()> {
        let t = Table::parse("41=a\n424344=Ω\n")?;
        let mut s = vec![b'A'; PAGE - 1];
        s.extend_from_slice(b"BCDA");
        let s = Snapshot::bytes(s);
        let p = t.page(&s, 0..s.len())?;
        assert!(p.text.ends_with('Ω'));
        assert_eq!(t.page(&s, p.end..s.len())?.text, "a");
        let input = "a".repeat(PAGE - 1) + "🐟b";
        let s = Snapshot::bytes(input.as_bytes().to_vec());
        let p = Page::decode(&s, 0..s.len(), Encoding::Utf8)?;
        assert!(p.text.ends_with('🐟'));
        assert_eq!(Page::decode(&s, p.end..s.len(), Encoding::Utf8)?.text, "b");
        Ok(())
    }
}
