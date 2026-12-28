//! Rectangular selections use physical spans so that unrelated bytes stay untouched.
use crate::{
    changes::Changes,
    lines::Index,
    text::{Decoder, Encoding},
};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::{Document, Snapshot};
use std::{fmt::Write, io, ops::Range, sync::Arc};

const MAX_ROWS: u64 = 16_384;
const MAX_SIZE: usize = 16 << 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    pub row: u64,
    pub col: u64,
}
impl Point {
    pub fn text(idx: &Index, at: u64) -> io::Result<Self> {
        let row = idx.locate(at)?;
        Ok(Self {
            row: row.index,
            col: row.column_at(at),
        })
    }
}
#[derive(Clone, Debug)]
struct Part {
    range: Range<u64>,
    padding: u64,
}
#[derive(Debug)]
pub struct Block {
    parts: Vec<Part>,
    pub width: u64,
    pub anchor: Point,
    pub tip: Point,
    pub encoding: Option<Encoding>,
}
fn large() -> io::Error {
    io::Error::other(tr(
        "Rectangle trop grand (16 384 lignes ou 16 Mio par opération)",
    ))
}
impl Block {
    fn new(anchor: Point, tip: Point, encoding: Option<Encoding>) -> io::Result<Self> {
        if anchor.row.abs_diff(tip.row) >= MAX_ROWS
            || anchor.col.abs_diff(tip.col) >= MAX_SIZE as u64
        {
            return Err(large());
        }
        Ok(Self {
            parts: Vec::new(),
            width: anchor.col.abs_diff(tip.col) + 1,
            anchor,
            tip,
            encoding,
        })
    }
    pub fn grid(page: Range<u64>, cols: u64, anchor: Point, tip: Point) -> io::Result<Self> {
        let mut block = Self::new(anchor, tip, None)?;
        if cols == 0 || anchor.col.max(tip.col) >= cols || page.is_empty() {
            return Err(io::Error::other(tr("Rectangle hors de la grille")));
        }
        let left = anchor.col.min(tip.col);
        for row in anchor.row.min(tip.row)..=anchor.row.max(tip.row) {
            let at = row
                .checked_mul(cols)
                .and_then(|v| page.start.checked_add(v))
                .and_then(|v| v.checked_add(left))
                .filter(|&v| v < page.end)
                .ok_or_else(|| io::Error::other(tr("Rectangle hors de la page")))?;
            block.parts.push(Part {
                range: at..at.saturating_add(block.width).min(page.end),
                padding: 0,
            });
        }
        Ok(block)
    }
    pub fn text(idx: &Index, anchor: Point, tip: Point) -> io::Result<Self> {
        let mut block = Self::new(anchor, tip, Some(idx.layout.encoding))?;
        let left = anchor.col.min(tip.col);
        let right = anchor.col.max(tip.col);
        let last = anchor.row.max(tip.row);
        let first = anchor.row.min(tip.row);
        if last >= idx.rows || right > idx.layout.columns {
            return Err(io::Error::other(tr("Rectangle hors du texte")));
        }
        let mut examined = 0;
        idx.visit(first, last - first + 1, |row| {
            examined += row.content_end - row.start;
            if examined > MAX_SIZE as u64 {
                return Err(large());
            }
            let start = row.byte_at(left);
            let stop = row.byte_at(right);
            let end = if stop >= row.content_end {
                row.content_end
            } else {
                row.next(stop)
            };
            block.parts.push(Part {
                range: start..end,
                padding: left.saturating_sub(row.width),
            });
            Ok(())
        })?;
        Ok(block)
    }
    pub fn rows(&self) -> usize {
        self.parts.len()
    }
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|p| p.range.end - p.range.start).sum()
    }
    pub fn start(&self) -> u64 {
        self.parts[0].range.start
    }
    pub fn caret(&self) -> u64 {
        let p = if self.tip.row < self.anchor.row {
            &self.parts[0]
        } else {
            self.parts.last().unwrap()
        };
        if self.encoding.is_some() || self.tip.col < self.anchor.col {
            p.range.start
        } else {
            p.range.end.saturating_sub(1).max(p.range.start)
        }
    }
    pub fn contains(&self, offset: u64) -> bool {
        let i = self.parts.partition_point(|p| p.range.end <= offset);
        self.parts.get(i).is_some_and(|p| p.range.contains(&offset))
    }
    pub fn has_caret(&self, offset: u64) -> bool {
        let i = self.parts.partition_point(|p| p.range.start < offset);
        self.parts
            .get(i)
            .is_some_and(|p| p.range.start == offset && p.range.is_empty())
    }
    pub fn copy(&self, source: &Snapshot) -> io::Result<String> {
        if self.size() > MAX_SIZE as u64 {
            return Err(large());
        }
        let mut output = String::new();
        for (i, part) in self.parts.iter().enumerate() {
            if i > 0 {
                output.push('\n');
            }
            if let Some(enc) = self.encoding {
                let mut rd = Decoder::new(source, part.range.clone(), enc)?;
                while let Some(c) = rd.character()? {
                    output.push(c);
                }
            } else {
                for (j, b) in source.slice(part.range.clone())?.iter().enumerate() {
                    if j > 0 {
                        output.push(' ');
                    }
                    write!(output, "{b:02X}").unwrap();
                }
            }
            if output.len() > MAX_SIZE {
                return Err(large());
            }
        }
        Ok(output)
    }
    pub fn paste(&self, doc: &mut Document, text: &str, raw_text: bool) -> io::Result<Self> {
        self.paste_with(doc, text, |line| {
            if let Some(enc) = self.encoding {
                enc.bytes(line)
            } else if raw_text || line.is_empty() {
                Ok(line.as_bytes().to_vec())
            } else {
                crate::parse_bytes(line)
            }
        })
    }
    pub fn paste_with(
        &self,
        doc: &mut Document,
        text: &str,
        encode: impl FnMut(&str) -> io::Result<Vec<u8>>,
    ) -> io::Result<Self> {
        if text.len() > MAX_SIZE {
            return Err(large());
        }
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines = text
            .split('\n')
            .take(self.parts.len() + 2)
            .collect::<Vec<_>>();
        if lines.last() == Some(&"")
            && (lines.len() == self.rows() + 1 || lines.len() == 2 && self.rows() != 2)
        {
            lines.pop();
        }
        if lines.len() != 1 && lines.len() != self.rows() {
            return Err(io::Error::other(say!(
                "Attendu une ligne commune ou {} lignes" => "Expected one shared line or {} lines",
                self.rows()
            )));
        }
        let bytes = lines
            .into_iter()
            .map(encode)
            .collect::<io::Result<Vec<_>>>()?;
        self.replace(doc, &bytes, false, tr("Collage en colonnes"))
    }
    pub fn remove(&self, doc: &mut Document) -> io::Result<()> {
        if self.size() != 0 {
            self.replace(doc, &[Vec::new()], false, tr("Suppression en colonnes"))?;
        }
        Ok(())
    }
    pub fn type_bytes(&self, doc: &mut Document, bytes: Vec<u8>) -> io::Result<Self> {
        self.replace(doc, &[bytes], true, tr("Saisie en colonnes"))
    }
    fn replace(
        &self,
        doc: &mut Document,
        values: &[Vec<u8>],
        typing: bool,
        label: &'static str,
    ) -> io::Result<Self> {
        let first = self.parts[0].range.start;
        let mut previous = first;
        let mut out = Snapshot::default();
        let mut changes = Vec::with_capacity(self.parts.len());
        let mut parts = Vec::with_capacity(self.parts.len());
        let mut size = 0usize;
        for (i, part) in self.parts.iter().enumerate() {
            let bytes = &values[if values.len() == 1 { 0 } else { i }];
            let mut range = part.range.clone();
            if typing && self.encoding.is_none() {
                if range.end - range.start < bytes.len() as u64 {
                    return Err(io::Error::other(tr(
                        "Saisie plus large que les colonnes restantes",
                    )));
                }
                range.end = range.start + bytes.len() as u64;
            }
            let mut data = if let Some(enc) = self.encoding
                && part.padding > 0
                && !bytes.is_empty()
            {
                enc.bytes(
                    &" ".repeat(
                        usize::try_from(part.padding)
                            .ok()
                            .filter(|&n| n <= MAX_SIZE)
                            .ok_or_else(large)?,
                    ),
                )?
            } else {
                Vec::new()
            };
            size = size.saturating_add(bytes.len()).saturating_add(data.len());
            if size > MAX_SIZE {
                return Err(large());
            }
            data.extend_from_slice(bytes);
            if previous > range.start || range.end > doc.len() {
                return Err(io::Error::other(tr("Position de colonne invalide")));
            }
            out = out.concat(&doc.snapshot().subrange(previous..range.start)?)?;
            let start = first.checked_add(out.len()).ok_or_else(large)?;
            out = out.concat(&Snapshot::bytes(data))?;
            let end = first.checked_add(out.len()).ok_or_else(large)?;
            previous = range.end;
            changes.push((range, start..end));
            let next = if !typing {
                start..end
            } else if self.encoding.is_none() {
                end..part.range.end
            } else {
                end..end
            };
            parts.push(Part {
                range: next,
                padding: 0,
            });
        }
        doc.replace_mapped(
            first..previous,
            out,
            label,
            Some(Arc::new(Changes(changes))),
        )?;
        let width = if typing && self.encoding.is_none() {
            self.width.saturating_sub(values[0].len() as u64)
        } else if typing {
            0
        } else {
            self.width
        };
        Ok(Self {
            parts,
            width,
            anchor: self.anchor,
            tip: self.tip,
            encoding: self.encoding,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::Layout;
    fn point(row: u64, col: u64) -> Point {
        Point { row, col }
    }
    fn document(data: &[u8]) -> Document {
        let mut d = Document::default();
        d.replace(0..0, data.to_vec(), "Données").unwrap();
        d
    }
    fn text(doc: &Document, encoding: Encoding) -> Index {
        Index::build(
            doc.snapshot(),
            Layout {
                encoding,
                ..Default::default()
            },
            &mut |_, _| true,
        )
        .unwrap()
    }
    #[test]
    fn reversed_rectangle_and_different_lengths_preserve_pins() {
        let mut doc = document(b"ABCD1234abcd");
        let b = Block::grid(0..12, 4, point(2, 2), point(0, 1)).unwrap();
        assert_eq!(b.copy(doc.snapshot()).unwrap(), "42 43\n32 33\n62 63");
        doc.pin(false, 7).unwrap();
        doc.pin(true, 11).unwrap();
        let rev = doc.revision();
        assert!(b.paste(&mut doc, "FF\n00", false).is_err());
        assert_eq!(doc.revision(), rev);
        let post = b
            .paste(&mut doc, "41\r\n42 42 42\r\n43 43\r\n", false)
            .unwrap();
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), b"AAD1BBB4aCCd");
        assert_eq!(doc.pins(), [Some(7), Some(11)]);
        assert_eq!(post.copy(doc.snapshot()).unwrap(), "41\n42 42 42\n43 43");
        doc.undo();
        assert_eq!(doc.revision(), rev);
        b.remove(&mut doc).unwrap();
        assert_eq!(doc.pins(), [Some(3), Some(5)]);
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), b"AD14ad");
    }
    #[test]
    fn partial_last_row_does_not_spill_into_the_next_page() {
        let b = Block::grid(3..13, 4, point(0, 1), point(2, 2)).unwrap();
        let mut d = document(b"0123456789abcdef");
        assert_eq!(b.copy(d.snapshot()).unwrap(), "34 35\n38 39\n63");
        assert!(b.type_bytes(&mut d, vec![0, 0]).is_err());
        let next = b.type_bytes(&mut d, vec![0x21]).unwrap();
        assert_eq!(d.snapshot().slice(0..d.len()).unwrap(), b"0123!567!9ab!def");
        assert_eq!(next.size(), 2);
    }
    #[test]
    fn wide_glyphs_tabs_and_short_lines_are_whole() {
        for enc in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf32Be] {
            let original = "a猫b\r\na\tc\nx\nabc";
            let mut d = document(&enc.bytes(original).unwrap());
            let idx = text(&d, enc);
            let block = Block::text(&idx, point(0, 2), point(3, 2)).unwrap();
            assert_eq!(block.copy(d.snapshot()).unwrap(), "猫\n\t\n\nc");
            let next = block.type_bytes(&mut d, enc.bytes("é").unwrap()).unwrap();
            next.type_bytes(&mut d, enc.bytes("!").unwrap()).unwrap();
            assert_eq!(
                d.snapshot().slice(0..d.len()).unwrap(),
                enc.bytes("aé!b\r\naé!c\nx é!\nabé!").unwrap()
            );
            d.undo();
            d.undo();
            assert_eq!(
                d.snapshot().slice(0..d.len()).unwrap(),
                enc.bytes(original).unwrap()
            );
        }
    }
    #[test]
    fn rectangular_paste_in_read_only_and_large_offsets() {
        let start = 5 << 30;
        let mut d = Document::default();
        d.replace_snapshot(
            0..0,
            Snapshot::repeated(vec![1], start + 32).unwrap(),
            "Plage",
        )
        .unwrap();
        let b = Block::grid(start..d.len(), 16, point(0, 2), point(1, 2)).unwrap();
        b.paste(&mut d, "FE", false).unwrap();
        assert_eq!(b.copy(d.snapshot()).unwrap(), "FE\nFE");
        d.undo();
        assert_eq!(b.copy(d.snapshot()).unwrap(), "01\n01");
        assert!(Block::grid(0..d.len(), 16, point(0, 2), point(MAX_ROWS, 2)).is_err());
        d.set_locked(true);
        assert!(b.paste(&mut d, "FE", false).is_err());
        assert_eq!(b.copy(d.snapshot()).unwrap(), "01\n01");
    }
}
