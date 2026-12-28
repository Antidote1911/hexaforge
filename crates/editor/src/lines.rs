//! Index clairsemé des lignes logiques et des retours visuels.
use crate::text::{Decoder, Encoding, Ending};
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use std::{collections::VecDeque, io};
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    pub encoding: Encoding,
    pub tab: u64,
    pub columns: u64,
    /// Break long lines between words when possible.
    pub words: bool,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            encoding: Encoding::Utf8,
            tab: 4,
            columns: 4096,
            words: false,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub c: char,
    pub begin: u64,
    pub end: u64,
    pub col: u64,
    pub width: u64,
}
#[derive(Clone, Copy, Default, Debug)]
struct Anchor {
    index: u64,
    offset: u64,
    line: u64,
    column: u64,
    breaks: [u16; 4],
    width: u32,
}
#[derive(Clone, Debug)]
pub struct Row {
    pub index: u64,
    pub number: u64,
    pub column: u64,
    pub start: u64,
    pub content_end: u64,
    pub end: u64,
    pub ending: Ending,
    pub cells: Vec<Glyph>,
    pub width: u64,
}
impl Row {
    pub fn byte_at(&self, column: u64) -> u64 {
        let index = self.cells.partition_point(|g| g.col + g.width <= column);
        self.cells.get(index).map_or(self.content_end, |g| g.begin)
    }
    pub fn column_at(&self, offset: u64) -> u64 {
        let index = self.cells.partition_point(|g| g.end <= offset);
        self.cells.get(index).map_or(self.width, |g| g.col)
    }
    pub fn floor(&self, offset: u64) -> u64 {
        self.byte_at(self.column_at(offset))
    }
    pub fn next(&self, offset: u64) -> u64 {
        let i = self.cells.partition_point(|g| g.end <= offset);
        self.cells.get(i).map_or(self.end, |g| g.end)
    }
    pub fn previous(&self, offset: u64) -> Option<u64> {
        let i = self.cells.partition_point(|g| g.begin < offset);
        i.checked_sub(1).map(|p| self.cells[p].begin)
    }
}
#[derive(Clone, Copy)]
struct Token {
    c: char,
    at: u64,
    end: u64,
}
struct Reader<'a> {
    layout: Layout,
    head: Anchor,
    decoder: Decoder<'a>,
    /// Characters read but left to the next row.
    look: VecDeque<Token>,
    /// Characters read since the last possible break.
    tail: Vec<Token>,
}
impl<'a> Reader<'a> {
    fn new(source: &'a Snapshot, layout: Layout, head: Anchor) -> io::Result<Self> {
        Ok(Self {
            layout,
            head,
            decoder: Decoder::new(source, head.offset..source.len(), layout.encoding)?,
            look: VecDeque::new(),
            tail: vec![],
        })
    }
    fn take(&mut self) -> io::Result<Option<Token>> {
        if let Some(t) = self.look.pop_front() {
            return Ok(Some(t));
        }
        let at = self.decoder.position();
        Ok(self.decoder.display_char()?.map(|c| Token {
            c,
            at,
            end: self.decoder.position(),
        }))
    }
    fn row(&mut self, capture: bool) -> io::Result<Row> {
        let h = self.head;
        let mut row = Row {
            index: h.index,
            number: h.line,
            column: h.column,
            start: h.offset,
            content_end: h.offset,
            end: h.offset,
            ending: Ending::Keep,
            cells: vec![],
            width: 0,
        };
        // End of the last word: cells, width and offset.
        let mut stop = None;
        let mut filled = false;
        self.tail.clear();
        while let Some(t) = self.take()? {
            let c = t.c;
            if matches!(c, '\r' | '\n' | '\u{85}') {
                row.end = t.end;
                row.ending = match c {
                    '\r' => match self.take()? {
                        Some(next) if next.c == '\n' => {
                            row.end = next.end;
                            Ending::CrLf
                        }
                        next => {
                            self.look.extend(next);
                            Ending::Cr
                        }
                    },
                    '\n' => Ending::Lf,
                    _ => Ending::Nel,
                };
                break;
            }
            let width = if c == '\t' {
                self.layout.tab - (h.column + row.width) % self.layout.tab
            } else {
                c.width().unwrap_or(1).max(1) as u64
            };
            if row.width > 0 && row.width + width > self.layout.columns {
                self.look.push_front(t);
                if let Some((cells, width, end)) = stop {
                    for t in self.tail.drain(..).rev() {
                        self.look.push_front(t);
                    }
                    row.cells.truncate(cells);
                    row.width = width;
                    row.content_end = end;
                    row.end = end;
                }
                break;
            }
            if capture {
                row.cells.push(Glyph {
                    c,
                    begin: t.at,
                    end: t.end,
                    col: row.width,
                    width,
                });
            }
            row.width += width;
            row.content_end = t.end;
            row.end = t.end;
            if self.layout.words {
                let space = c.is_whitespace() && !matches!(c, '\u{a0}' | '\u{202f}');
                filled |= !space;
                // An indentation stays with its first word.
                if filled && (space || width == 2) {
                    stop = Some((row.cells.len(), row.width, row.end));
                    self.tail.clear();
                } else {
                    self.tail.push(t);
                }
            }
        }
        let line_break = row.ending != Ending::Keep;
        self.head = Anchor {
            index: h.index + 1,
            offset: row.end,
            line: h.line + u64::from(line_break),
            column: if line_break { 0 } else { h.column + row.width },
            ..Default::default()
        };
        Ok(row)
    }
}
pub struct Index {
    pub source: Snapshot,
    pub layout: Layout,
    anchors: Vec<Anchor>,
    pub rows: u64,
    pub lines: u64,
    pub max_width: u64,
    pub breaks: [u64; 4],
    pub start: u64,
}
impl Index {
    pub fn build(
        source: &Snapshot,
        layout: Layout,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        if !(1..=64).contains(&layout.tab)
            || !(2..=65536).contains(&layout.columns)
            || source.has_gaps()
        {
            return Err(io::Error::other(tr(
                "Paramètres de texte invalides ou données discontinues",
            )));
        }
        let bom = layout.encoding.bom();
        let start = if source.len() >= bom.len() as u64 && source.slice(0..bom.len() as u64)? == bom
        {
            bom.len() as u64
        } else {
            0
        };
        let mut result = Self {
            source: source.clone(),
            layout,
            anchors: vec![],
            rows: 0,
            lines: 0,
            max_width: 0,
            breaks: [0; 4],
            start,
        };
        let mut rd = Reader::new(
            source,
            layout,
            Anchor {
                offset: start,
                line: 1,
                ..Default::default()
            },
        )?;
        loop {
            let h = rd.head;
            if result
                .anchors
                .last()
                .is_none_or(|a| h.index - a.index >= 256 || h.offset - a.offset >= 32768)
            {
                if !progress(h.offset, source.len()) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Indexation interrompue"),
                    ));
                }
                result.anchors.push(h);
            }
            let row = rd.row(false)?;
            result.record(&row);
            if row.ending == Ending::Keep && row.end == source.len() {
                break;
            }
        }
        result.summarize();
        Ok(result)
    }
    fn record(&mut self, row: &Row) {
        self.rows = row.index + 1;
        self.lines = row.number;
        let h = self.anchors.last_mut().unwrap();
        h.width = h.width.max(row.width as u32);
        let i = match row.ending {
            Ending::CrLf => 0,
            Ending::Lf => 1,
            Ending::Cr => 2,
            Ending::Nel => 3,
            Ending::Keep => return,
        };
        h.breaks[i] += 1;
    }
    fn summarize(&mut self) {
        self.breaks = [0; 4];
        self.max_width = 0;
        for a in &self.anchors {
            self.max_width = self.max_width.max(a.width as u64);
            for (dst, n) in self.breaks.iter_mut().zip(a.breaks) {
                *dst += n as u64;
            }
        }
    }

    /// Relire depuis le repère précédent jusqu’à retrouver une limite de ligne
    /// commune. Une trop longue propagation reprend l’indexation en arrière-plan.
    pub fn updated(&self, doc: &hexaforge_core::Document) -> io::Result<Option<Self>> {
        let Some(edit) = doc.transition_from(&self.source) else {
            return Ok(None);
        };
        let source = doc.snapshot();
        let layout = self.layout;
        let bom = layout.encoding.bom();
        let start = if source.len() >= bom.len() as u64 && source.slice(0..bom.len() as u64)? == bom
        {
            bom.len() as u64
        } else {
            0
        };
        // Between words, a row also depends on the word that starts the next one.
        let margin = 8 + if layout.words { 4 * layout.columns } else { 0 };
        let first = self
            .anchors
            .partition_point(|h| h.offset < edit.offset.saturating_sub(margin))
            .saturating_sub(1);
        let h = if first == 0 {
            Anchor {
                offset: start,
                line: 1,
                ..Default::default()
            }
        } else {
            self.anchors[first]
        };
        let mut result = Self {
            source: source.clone(),
            layout,
            anchors: self.anchors[..first].to_vec(),
            rows: 0,
            lines: 0,
            max_width: 0,
            breaks: [0; 4],
            start,
        };
        let mut rd = Reader::new(source, layout, h)?;
        let mut resume = self
            .anchors
            .partition_point(|a| a.offset <= edit.offset + edit.removed);
        loop {
            let at = rd.head;
            if at.offset - h.offset > 256 * 1024 || at.index - h.index > 8192 {
                return Ok(None);
            }
            while let Some(old) = self.anchors.get(resume) {
                let adjusted = old.offset - edit.removed + edit.added;
                if adjusted > at.offset {
                    break;
                }
                if adjusted == at.offset && at.column == old.column {
                    result.rows = at.index + (self.rows - old.index);
                    result.lines = at.line + (self.lines - old.line);
                    result
                        .anchors
                        .extend(self.anchors[resume..].iter().map(|anchor| Anchor {
                            index: at.index + (anchor.index - old.index),
                            line: at.line + (anchor.line - old.line),
                            offset: anchor.offset - edit.removed + edit.added,
                            ..*anchor
                        }));
                    result.summarize();
                    return Ok(Some(result));
                }
                resume += 1;
            }
            if at.index == h.index
                || result
                    .anchors
                    .last()
                    .is_none_or(|a| at.index - a.index >= 256 || at.offset - a.offset >= 32768)
            {
                result.anchors.push(Anchor {
                    width: 0,
                    breaks: [0; 4],
                    ..at
                });
            }
            let row = rd.row(false)?;
            result.record(&row);
            if row.ending == Ending::Keep && row.end == source.len() {
                break;
            }
        }
        result.summarize();
        Ok(Some(result))
    }
    pub fn preferred(&self) -> Ending {
        let mut choice = Ending::Lf;
        let mut count = 0;
        for (n, e) in
            self.breaks
                .into_iter()
                .zip([Ending::CrLf, Ending::Lf, Ending::Cr, Ending::Nel])
        {
            if n > count {
                choice = e;
                count = n;
            }
        }
        choice
    }
    pub fn page(&self, top: u64, count: u64) -> io::Result<Vec<Row>> {
        let mut rows = Vec::new();
        self.visit(top, count, |row| {
            rows.push(row);
            Ok(())
        })?;
        Ok(rows)
    }
    pub fn visit(
        &self,
        top: u64,
        count: u64,
        mut visit: impl FnMut(Row) -> io::Result<()>,
    ) -> io::Result<()> {
        let at = self
            .anchors
            .partition_point(|h| h.index <= top)
            .saturating_sub(1);
        let mut rd = Reader::new(&self.source, self.layout, self.anchors[at])?;
        while rd.head.index < top.saturating_add(count).min(self.rows) {
            let capture = rd.head.index >= top;
            let row = rd.row(capture)?;
            if capture {
                visit(row)?;
            }
        }
        Ok(())
    }
    pub fn row(&self, i: u64) -> io::Result<Row> {
        self.page(i.min(self.rows - 1), 1)?
            .pop()
            .ok_or_else(|| io::Error::other(tr("Ligne introuvable")))
    }
    pub fn locate(&self, offset: u64) -> io::Result<Row> {
        let at = self
            .anchors
            .partition_point(|h| h.offset <= offset)
            .saturating_sub(1);
        let mut rd = Reader::new(&self.source, self.layout, self.anchors[at])?;
        loop {
            let previous = rd.head;
            let row = rd.row(false)?;
            if row.end > offset || rd.head.index == self.rows {
                return Reader::new(&self.source, self.layout, previous)?.row(true);
            }
        }
    }
    /// Coordonnées utilisateur à partir de 1. Une cellule large occupe plusieurs colonnes.
    pub fn address(&self, line: u64, column: u64) -> io::Result<u64> {
        if line == 0 || line > self.lines || column == 0 {
            return Err(io::Error::other(tr("Ligne ou colonne hors limites")));
        }
        let col = column - 1;
        let at = self
            .anchors
            .partition_point(|h| h.line < line || (h.line == line && h.column <= col))
            .saturating_sub(1);
        let mut rd = Reader::new(&self.source, self.layout, self.anchors[at])?;
        while rd.head.line < line {
            rd.row(false)?;
        }
        loop {
            let row = rd.row(true)?;
            if col <= row.column + row.width {
                return Ok(row.byte_at(col - row.column));
            }
            if row.ending != Ending::Keep || row.end == self.source.len() {
                return Err(io::Error::other(tr("Colonne hors de cette ligne")));
            }
        }
    }
    pub fn line(&self, line: u64) -> io::Result<Row> {
        let line = line.clamp(1, self.lines);
        let at = self
            .anchors
            .partition_point(|h| h.line < line || (h.line == line && h.column == 0))
            .saturating_sub(1);
        let mut rd = Reader::new(&self.source, self.layout, self.anchors[at])?;
        while rd.head.line < line {
            rd.row(false)?;
        }
        rd.row(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn index(text: &str, layout: Layout) -> io::Result<Index> {
        Index::build(
            &Snapshot::bytes(layout.encoding.bytes(text)?),
            layout,
            &mut |_, _| true,
        )
    }
    #[test]
    fn addresses_and_visual_columns_preserve_through_wrap() -> io::Result<()> {
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Utf32Le,
            Encoding::Utf32Be,
        ] {
            let layout = Layout {
                encoding,
                tab: 4,
                columns: 6,
                words: false,
            };
            let idx = index("\u{feff}a\t界z\r\n\rX\nÿ\u{85}", layout)?;
            assert_eq!(idx.breaks, [1, 1, 1, 1]);
            assert_eq!((idx.rows, idx.lines), (6, 5));
            let first = idx.row(0)?;
            assert_eq!(first.width, 6);
            let wide = encoding.bytes("\u{feff}a\t")?.len() as u64;
            assert_eq!(first.byte_at(5), wide);
            assert_eq!(first.column_at(wide + 1), 4);
            let continuation = idx.locate(first.end)?;
            assert_eq!((continuation.number, continuation.column), (1, 6));
            assert_eq!(idx.locate(continuation.end - 1)?.index, 1);
            assert_eq!(idx.locate(continuation.end)?.number, 2);
            assert_eq!(idx.line(3)?.cells[0].c, 'X');
            assert_eq!(idx.line(5)?.start, idx.source.len());
        }
        Ok(())
    }
    #[test]
    fn restart_from_sparse_checkpoints_and_replace_bad_units() -> io::Result<()> {
        let mut bytes = b"ABCD\r\n".repeat(9000);
        bytes.extend_from_slice(b"\xF0!\xFF\x7F");
        let s = Snapshot::bytes(bytes);
        let idx = Index::build(&s, Layout::default(), &mut |_, _| true)?;
        assert!(idx.anchors.len() < 50);
        let row = idx.locate(54001)?;
        assert_eq!(row.number, 9001);
        assert_eq!(
            row.cells.iter().map(|g| g.c).collect::<String>(),
            "�!�\u{7f}"
        );
        assert_eq!(idx.line(7501)?.start, 45000);
        assert_eq!(idx.page(8250, 30)?[29].number, 8280);
        assert!(Index::build(&s, Layout::default(), &mut |_, _| false).is_err());
        Ok(())
    }
    #[test]
    fn long_lines_break_between_words() -> io::Result<()> {
        let layout = Layout {
            columns: 8,
            words: true,
            ..Default::default()
        };
        let rows = |text: &str| -> io::Result<Vec<String>> {
            let idx = index(text, layout)?;
            let rows = idx.page(0, idx.rows)?;
            let mut end = 0;
            for row in &rows {
                assert!(row.start == end && row.width <= 8);
                assert_eq!(idx.locate(row.start)?.index, row.index);
                end = row.end;
            }
            assert_eq!(end, idx.source.len());
            Ok(rows
                .iter()
                .map(|r| r.cells.iter().map(|g| g.c).collect())
                .collect())
        };
        assert_eq!(rows("un deux trois\nab")?, ["un deux ", "trois", "ab"]);
        assert_eq!(rows("    abcdef gh")?, ["    abcd", "ef gh"]);
        assert_eq!(rows("a 123456789012 b")?, ["a ", "12345678", "9012 b"]);
        assert_eq!(rows("ab 12\u{a0}345 c")?, ["ab ", "12\u{a0}345 c"]);
        assert_eq!(rows("")?, [""]);
        Ok(())
    }
    #[test]
    fn edits_update_word_breaks_like_a_new_index() -> io::Result<()> {
        let layout = Layout {
            columns: 40,
            words: true,
            ..Default::default()
        };
        let mut text = String::new();
        for i in 0..9000 {
            text += &"x".repeat(1 + i * 7 % 23);
            text.push(if i % 97 == 0 { '\n' } else { ' ' });
        }
        let mut doc = hexaforge_core::Document::default();
        doc.replace(0..0, text.into_bytes(), "Essai")?;
        let mut idx = Index::build(doc.snapshot(), layout, &mut |_, _| true)?;
        let mut updated = 0;
        for i in 0..400_u64 {
            let at = i * 7919 % (doc.len() - 40);
            let new = [&b""[..], b"y", b" ", b"\n", b"un mot long"][i as usize % 5];
            doc.replace(at..at + i % 30, new.to_vec(), "Essai")?;
            let full = Index::build(doc.snapshot(), layout, &mut |_, _| true)?;
            if let Some(next) = idx.updated(&doc)? {
                updated += 1;
                assert_eq!((next.rows, next.lines), (full.rows, full.lines), "{i}");
                for row in [next.locate(at)?.index, next.rows / 2, next.rows - 1] {
                    let (a, b) = (next.row(row)?, full.row(row)?);
                    assert_eq!(
                        (a.start, a.end, a.column),
                        (b.start, b.end, b.column),
                        "{i}"
                    );
                }
            }
            idx = full;
        }
        assert!(updated > 300, "{updated}");
        Ok(())
    }
}
