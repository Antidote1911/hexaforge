mod overview;
pub(crate) mod tree;
pub(crate) use overview::Overview;
mod code;
mod settings;
pub use code::Command as CodeCommand;
pub use settings::CodeOptions;
mod edit;
mod syntax;
pub(crate) use syntax::{Lexer, Syntax};
mod ui;
pub use edit::{COMMANDS, Command, TRANSFORMS};

use crate::interface::tr;
use crate::{Tab, job::Job};
use eframe::egui::{Key, Modifiers};
use hexaforge_core::Snapshot;
use hexaforge_editor::{
    Cursor,
    lines::{Index, Layout, Row},
    text::{Decoder, Encoding, Ending},
};
use std::{io, ops::Range, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Highlight {
    enabled: bool,
    case: bool,
    word: bool,
}
impl Default for Highlight {
    fn default() -> Self {
        Self {
            enabled: true,
            case: true,
            word: true,
        }
    }
}

pub struct View {
    highlight: Highlight,
    occurrences: hexaforge_editor::text::occurrences::Occurrences,
    detected: std::cell::RefCell<Option<syntax::Detection>>,
    context: syntax::Context,
    aligned: Option<u64>,
    code: code::Code,
    tree: tree::Tree,
    options: Option<CodeOptions>,
    previous_limits: Option<(bool, u64)>,
    pub visible: bool,
    pub encoding: Encoding,
    syntax: Option<syntax::Syntax>,
    new_line: Ending,
    previous_insert: bool,
    encoding_by_revision: std::collections::BTreeMap<u64, Encoding>,
    revision: u64,
    initialized: bool,
    numbers: bool,
    ruler: bool,
    whitespace: bool,
    wrap: bool,
    maximum: u64,
    tab: u64,
    width: u64,
    rows: u64,
    top: u64,
    pub(crate) scroll: crate::grid::Vertical,
    location: String,
    selection: Option<(u64, u64)>,
    desired_col: Option<u64>,
    index: Option<Arc<Index>>,
    job: Option<Job<Index>>,
    pending: Option<(Snapshot, Layout)>,
    requested_line: Option<RequestedLine>,
    error: String,
    drag: Option<u64>,
}
impl Default for View {
    fn default() -> Self {
        Self {
            highlight: Default::default(),
            occurrences: Default::default(),
            visible: false,
            encoding: Encoding::Utf8,
            initialized: false,
            syntax: None,
            aligned: None,
            detected: Default::default(),
            context: Default::default(),
            code: Default::default(),
            tree: Default::default(),
            options: None,
            previous_limits: None,
            new_line: Ending::Keep,
            previous_insert: false,
            encoding_by_revision: Default::default(),
            revision: 0,
            numbers: true,
            ruler: true,
            whitespace: false,
            wrap: true,
            maximum: 4096,
            tab: 4,
            width: 80,
            rows: 24,
            top: 0,
            scroll: Default::default(),
            location: String::new(),
            selection: None,
            desired_col: None,
            index: None,
            job: None,
            pending: None,
            requested_line: None,
            error: String::new(),
            drag: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedView {
    #[serde(default)]
    highlight: Highlight,
    visible: bool,
    #[serde(default)]
    initialized: bool,
    #[serde(default)]
    previous_insert: bool,
    encoding: String,
    syntax: Option<syntax::Syntax>,
    wrap: bool,
    tab: u64,
    maximum: u64,
    numbers: bool,
    ruler: bool,
    whitespace: bool,
}
impl View {
    #[cfg(test)]
    pub(crate) fn tree_ready(&self) -> bool {
        self.tree.settled()
    }
    pub(crate) fn open_tree(&mut self) {
        self.tree.open = true;
    }
    pub fn duplicate(&self) -> Self {
        let mut v = Self::default();
        v.restore(&self.state(), false);
        v.top = self.top;
        v.width = self.width;
        v.index = self.index.clone();
        v.rows = self.rows;
        v.new_line = self.new_line;
        v.revision = self.revision;
        v.selection = self.selection;
        v.options = self.options;
        v.previous_limits = self.previous_limits;
        v.encoding_by_revision = self.encoding_by_revision.clone();
        v
    }
    /// Encoding for the first display, already known from the content.
    pub(crate) fn open_as(&mut self, encoding: Encoding) {
        self.encoding = encoding;
        self.initialized = true;
    }
    pub fn align_to(&mut self, at: u64) {
        self.aligned = Some(at);
    }
    pub fn first_byte(&self) -> Option<u64> {
        self.index
            .as_ref()?
            .row(self.code.physical(self.top))
            .ok()
            .map(|r| r.start)
    }
    pub fn configure(&mut self, p: &crate::profiles::Text) {
        if let Some(e) = Encoding::ALL.into_iter().find(|e| e.name() == p.encoding) {
            self.encoding = e;
            self.initialized = true;
        }
        self.syntax = p.syntax;
        self.tab = p.tab as u64;
        self.wrap = p.wrap;
        self.numbers = p.numbers;
        self.ruler = p.ruler;
        self.whitespace = p.whitespace;
        self.selection = None;
        self.desired_col = None;
        self.job = None;
        self.index = None;
        self.pending = None;
    }
    pub fn state(&self) -> SavedView {
        SavedView {
            highlight: self.highlight,
            visible: self.visible,
            initialized: self.initialized,
            previous_insert: self.previous_insert,
            encoding: self.encoding.name().into(),
            syntax: self.syntax,
            wrap: self.wrap,
            tab: self.tab,
            maximum: self.maximum,
            numbers: self.numbers,
            ruler: self.ruler,
            whitespace: self.whitespace,
        }
    }
    pub fn restore(&mut self, s: &SavedView, gaps: bool) {
        self.job = None;
        self.index = None;
        self.pending = None;
        self.requested_line = None;
        self.visible = s.visible && !gaps;
        self.highlight = s.highlight;
        self.occurrences = Default::default();
        self.encoding = Encoding::ALL
            .into_iter()
            .find(|e| e.name() == s.encoding)
            .unwrap_or_default();
        self.initialized = s.initialized || s.visible;
        self.previous_insert = s.previous_insert;
        self.syntax = s.syntax;
        self.wrap = s.wrap;
        self.tab = s.tab.clamp(1, 64);
        self.maximum = s.maximum.clamp(8, 65536);
        self.numbers = s.numbers;
        self.ruler = s.ruler;
        self.whitespace = s.whitespace;
        self.selection = None;
        self.desired_col = None;
    }
}
impl View {
    pub(crate) fn set_syntax(&mut self, syntax: Syntax) {
        self.syntax = Some(syntax);
    }
    pub(crate) fn current_syntax(&self) -> Option<Syntax> {
        self.syntax
    }
    pub fn model_syntax(&mut self, language: hexaforge_models::language::Language) {
        use hexaforge_models::language::Language;
        self.syntax = Some(match language {
            Language::Template => syntax::Syntax::Template,
            Language::Pattern => syntax::Syntax::Pattern,
        });
    }
    pub fn converted(&mut self, before: u64, after: u64, from: Encoding, to: Encoding) {
        self.encoding_by_revision.insert(before, from);
        self.encoding_by_revision.insert(after, to);
        self.initialized = true;
        self.encoding = to;
        self.revision = after;
    }
    pub fn revision(&mut self, current: u64) {
        if current == self.revision {
            return;
        }
        if let Some(enc) = self.encoding_by_revision.get(&current) {
            self.encoding = *enc;
        } else if !self.encoding_by_revision.is_empty() {
            self.encoding_by_revision.insert(current, self.encoding);
        }
        self.revision = current;
    }

    fn layout(&self) -> Layout {
        Layout {
            encoding: self.encoding,
            tab: self.tab,
            columns: if self.wrap {
                self.maximum.min(self.width.max(8))
            } else {
                self.maximum
            },
            words: self.wrap,
        }
    }
    pub(crate) fn model_layout(&self) -> Option<Layout> {
        self.visible.then(|| Layout {
            columns: 4096,
            words: false,
            ..self.layout()
        })
    }
    fn sync(&mut self, doc: &hexaforge_core::Document) -> io::Result<()> {
        let source = doc.snapshot();
        let layout = self.layout();
        if self
            .index
            .as_ref()
            .is_some_and(|idx| idx.layout == layout && idx.source.same_root(source))
        {
            return Ok(());
        }
        if let Some(idx) = &self.index
            && idx.layout == layout
            && let Some(next) = idx.updated(doc)?
        {
            self.index = Some(Arc::new(next));
            self.pending = Some((source.clone(), layout));
            return Ok(());
        }
        self.index = None;
        if !self
            .pending
            .as_ref()
            .is_some_and(|(s, l)| s.same_root(source) && *l == layout)
        {
            self.pending = Some((source.clone(), layout));
            self.error.clear();
            self.job = None;
            if source.len() <= 256 * 1024 {
                self.index = Some(Arc::new(Index::build(source, layout, &mut |_, _| true)?));
                return Ok(());
            }
            let source = source.clone();
            self.job = Some(Job::named(tr("Indexation du texte"), move |progress| {
                Index::build(&source, layout, progress)
            }));
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(idx) => self.index = Some(Arc::new(idx)),
                Err(e) => self.error = e.to_string(),
            }
        }
        Ok(())
    }
    // Resolve only after the actual view (including its wrapping and encoding)
    // has an index. Large documents can take several frames to reach this point.
    fn resolve_line(&mut self, idx: &Index, cursor: &mut Cursor) -> io::Result<bool> {
        let Some(target) = self.requested_line.take() else {
            return Ok(false);
        };
        if !idx.source.same_root(&target.source) {
            return Err(io::Error::other(tr(
                "Document modifié avant le saut à la ligne",
            )));
        }
        let start = idx.address(target.line, target.column)?;
        let end = start
            .checked_add(target.bytes)
            .filter(|&n| n <= idx.source.len())
            .ok_or_else(|| io::Error::other(tr("Sélection hors du document")))?;
        self.selection = None;
        cursor.select(start..end);
        Ok(true)
    }

    fn selection(&self, c: &Cursor, len: u64) -> Option<(u64, u64)> {
        let r = c.selection(len)?;
        if let Some((a, b)) = self.selection
            && r == (a.min(b)..a.max(b))
            && c.pos == if b > a { b - 1 } else { b }
        {
            return Some((a, b));
        }
        if c.pos == r.start {
            Some((r.end, r.start))
        } else {
            Some((r.start, r.end))
        }
    }
    fn caret(&self, c: &Cursor, len: u64) -> u64 {
        self.selection(c, len).map_or(c.pos, |(_, b)| b)
    }
    fn select(&mut self, c: &mut Cursor, anchor: u64, end: u64, len: u64) {
        let (a, b) = (anchor.min(len), end.min(len));
        if a == b {
            c.go(b, false, len);
            self.selection = None;
        } else {
            c.select(a.min(b)..a.max(b));
            if b > a {
                c.reverse();
            }
            self.selection = Some((a, b));
        }
    }
    fn goto(&mut self, c: &mut Cursor, pos: u64, extend: bool, len: u64) {
        let anchor = if extend {
            self.selection(c, len).map_or(c.pos, |(a, _)| a)
        } else {
            pos
        };
        self.select(c, anchor, pos, len);
    }
    pub(super) fn ready(&mut self, source: &hexaforge_core::Document) -> io::Result<Arc<Index>> {
        self.sync(source)?;
        self.index
            .clone()
            .ok_or_else(|| io::Error::other(tr("Index du texte indisponible")))
    }
}
fn previous(idx: &Index, row: &Row, at: u64) -> io::Result<u64> {
    if let Some(v) = row.previous(at) {
        return Ok(v);
    }
    if row.index == 0 {
        return Ok(idx.start);
    }
    let before = idx.row(row.index - 1)?;
    Ok(if before.ending == Ending::Keep {
        before.previous(at).unwrap_or(before.start)
    } else {
        before.content_end
    })
}
fn encoded_line(ending: Ending) -> &'static str {
    match ending {
        Ending::CrLf => "\r\n",
        Ending::Cr => "\r",
        Ending::Nel => "\u{85}",
        _ => "\n",
    }
}
struct RequestedLine {
    source: Snapshot,
    line: u64,
    column: u64,
    bytes: u64,
}

impl Tab {
    pub(crate) fn launch_view(
        &mut self,
        text: Option<bool>,
        line: Option<(u64, u64)>,
        bytes: u64,
    ) -> io::Result<()> {
        if text.is_some_and(|show| self.text.visible != show) {
            self.toggle_text()?;
        }
        self.text.requested_line = line.map(|(line, column)| RequestedLine {
            source: self.doc.snapshot().clone(),
            line,
            column,
            bytes,
        });
        Ok(())
    }

    pub fn toggle_text(&mut self) -> io::Result<()> {
        let v = &mut self.text;
        if v.visible {
            v.requested_line = None;
            v.code = Default::default();
            v.job = None;
            v.pending = None;
            v.index = None;
            self.cursor.insert = v.previous_insert && self.doc.capabilities().can_insert();
        } else {
            if self.doc.snapshot().has_gaps() {
                return Err(io::Error::other(tr(
                    "La vue texte exige une plage continue",
                )));
            }
            if !v.initialized {
                v.encoding =
                    Encoding::detect(&self.doc.snapshot().preview(0, 4)?).unwrap_or_default();
                v.initialized = true;
            }
            v.previous_insert = self.cursor.insert;
            self.cursor.insert = self.doc.capabilities().can_insert();
        }
        v.visible = !v.visible;
        v.selection = None;
        self.cursor.cancel_partial();
        self.cursor.reveal = true;
        Ok(())
    }
    pub fn write_text(&mut self, text: &str, label: &'static str) -> io::Result<()> {
        if self.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        if text.is_empty() {
            return Ok(());
        }
        let len = self.doc.len();
        let data = self.text.encoding.bytes(text)?;
        let dest = if let Some(r) = self.cursor.selection(len) {
            r
        } else {
            let idx = self.text.ready(&self.doc)?;
            let at = self.cursor.pos.max(idx.start);
            let start = idx.locate(at)?.floor(at);
            let mut end = start;
            if !self.cursor.insert {
                let mut rd = Decoder::new(self.doc.snapshot(), start..len, self.text.encoding)?;
                for _ in text.chars() {
                    if rd.display_char()?.is_none() {
                        break;
                    }
                    end = rd.position();
                }
            }
            start..end
        };
        let next = dest
            .start
            .checked_add(data.len() as u64)
            .ok_or_else(|| io::Error::other(tr("Taille hors limites")))?;
        self.doc.replace(dest, data, label)?;
        self.cursor.go(next, false, self.doc.len());
        self.text.selection = None;
        self.text.desired_col = None;
        Ok(())
    }
    pub fn text_range(&self) -> io::Result<Range<u64>> {
        if let Some(r) = self.cursor.selection(self.doc.len()) {
            return Ok(r);
        }
        let idx = self
            .text
            .index
            .as_ref()
            .filter(|idx| idx.source.same_root(self.doc.snapshot()))
            .ok_or_else(|| io::Error::other(tr("Indexation en cours")))?;
        let row = idx.locate(self.cursor.pos)?;
        Ok(row.floor(self.cursor.pos)..row.next(self.cursor.pos))
    }
    pub fn text_key(&mut self, key: Key, m: Modifiers) -> io::Result<bool> {
        use Key::*;
        if !matches!(
            key,
            ArrowLeft
                | ArrowRight
                | ArrowUp
                | ArrowDown
                | PageUp
                | PageDown
                | Home
                | End
                | Delete
                | Backspace
                | Tab
                | Enter
        ) {
            return Ok(false);
        }
        let len = self.doc.len();
        let idx = self.text.ready(&self.doc)?;
        let v = &mut self.text;
        let caret = v.caret(&self.cursor, len).max(idx.start);
        let row = idx.locate(caret)?;
        let at = row.floor(caret);
        if !matches!(key, ArrowUp | ArrowDown | PageUp | PageDown) {
            v.desired_col = None;
        }
        let dest = match key {
            Home => {
                if m.command {
                    idx.start
                } else {
                    row.start
                }
            }
            End => {
                if m.command {
                    len
                } else {
                    row.content_end
                }
            }
            ArrowLeft | ArrowRight if !m.shift && self.cursor.anchor.is_some() => {
                let selection = self.cursor.selection(len).unwrap();
                if key == ArrowLeft {
                    selection.start
                } else {
                    selection.end
                }
            }
            ArrowLeft => previous(&idx, &row, at)?,
            ArrowRight => row.next(at),
            ArrowUp | ArrowDown | PageUp | PageDown => {
                let col = *v.desired_col.get_or_insert_with(|| row.column_at(at));
                let shift = if matches!(key, PageUp | PageDown) {
                    v.rows.max(1)
                } else {
                    1
                };
                let visible = v.code.visual(row.index);
                let i = if matches!(key, ArrowUp | PageUp) {
                    visible.saturating_sub(shift)
                } else {
                    visible
                        .saturating_add(shift)
                        .min(v.code.visual(idx.rows).saturating_sub(1))
                };
                idx.row(v.code.physical(i))?.byte_at(col)
            }
            Delete | Backspace => {
                if self.save.is_some() {
                    return Ok(true);
                }
                let r = if let Some(r) = self.cursor.selection(len) {
                    r
                } else if key == Delete {
                    at..row.next(at)
                } else {
                    previous(&idx, &row, at)?..at
                };
                if !r.is_empty() {
                    let start = r.start;
                    self.doc.replace(r, vec![], "Suppression")?;
                    self.cursor.go(start, false, self.doc.len());
                    self.text.selection = None;
                }
                return Ok(true);
            }
            Tab | Enter => {
                if !m.command && !m.alt {
                    let text = if let Some(options) = v
                        .options
                        .or_else(|| v.tree.ready().then(CodeOptions::default))
                    {
                        let tree_indent = key == Enter && v.tree.indent(row.start, at);
                        options.insertion(&idx, &row, at, key == Tab, v.new_line, tree_indent)?
                    } else if key == Tab {
                        "\t".into()
                    } else {
                        encoded_line(if v.new_line == Ending::Keep {
                            idx.preferred()
                        } else {
                            v.new_line
                        })
                        .to_owned()
                    };
                    self.write_text(&text, "Saisie de texte")?;
                }
                return Ok(true);
            }
            _ => unreachable!(),
        };
        v.goto(&mut self.cursor, dest, m.shift, len);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn make(text: &str, codec: Encoding) -> io::Result<Tab> {
        let mut data = codec.bom().to_vec();
        data.extend(codec.bytes(text)?);
        let mut t = Tab {
            doc: Document::from_bytes(data, Access::Resizable),
            ..Default::default()
        };
        t.toggle_text()?;
        t.text.sync(&t.doc)?;
        Ok(t)
    }
    #[test]
    fn line_requests_use_display_columns_and_byte_lengths() -> io::Result<()> {
        for codec in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf32Be] {
            let mut t = make("A\r\n\técole\r\n", codec)?;
            let count = codec.bytes("éco")?.len() as u64;
            t.launch_view(Some(true), Some((2, 5)), count)?;
            let index = t.text.ready(&t.doc)?;
            assert!(t.text.resolve_line(&index, &mut t.cursor)?);
            assert_eq!(t.payload()?.text, "éco");
            let previous = t.cursor.pos;
            for (position, len) in [((2, 16), 0), ((9, 1), 0), ((2, 1), u64::MAX)] {
                t.launch_view(Some(true), Some(position), len)?;
                assert!(t.text.resolve_line(&index, &mut t.cursor).is_err());
                assert_eq!(t.cursor.pos, previous);
                assert!(!t.text.resolve_line(&index, &mut t.cursor)?);
            }
        }
        Ok(())
    }

    #[test]
    fn pending_position_waits_for_async_index_and_expires_on_change() -> io::Result<()> {
        let mut t = make(&"mesure\n".repeat(45_000), Encoding::Utf8)?;
        t.launch_view(Some(true), Some((44_001, 3)), 0)?;
        if let Some(job) = t.text.job.take() {
            t.text.index = Some(Arc::new(job.join()?));
        }
        let index = t.text.ready(&t.doc)?;
        assert!(t.text.resolve_line(&index, &mut t.cursor)?);
        assert_eq!(
            t.cursor.pos,
            Encoding::Utf8.bom().len() as u64 + 44_000 * 7 + 2
        );
        t.launch_view(Some(true), Some((1, 1)), 0)?;
        t.toggle_text()?;
        assert!(!t.text.resolve_line(&index, &mut t.cursor)?);
        let mut t = make("un\ndeux", Encoding::Utf8)?;
        t.launch_view(Some(true), Some((2, 1)), 0)?;
        t.doc.replace(4..4, vec![65], "Test")?;
        let next = t.text.ready(&t.doc)?;
        assert!(t.text.resolve_line(&next, &mut t.cursor).is_err());
        Ok(())
    }

    #[test]
    fn new_line_override_preserves_existing_breaks_and_encoding() -> io::Result<()> {
        let mut t = make("A\nB", Encoding::Utf16Le)?;
        t.text.new_line = Ending::CrLf;
        t.cursor.insert = true;
        t.cursor.go(t.doc.len(), false, t.doc.len());
        t.text_key(Key::Enter, Modifiers::NONE)?;
        assert_eq!(
            t.doc.snapshot().slice(2..t.doc.len())?,
            Encoding::Utf16Le.bytes("A\nB\r\n")?
        );
        Ok(())
    }
    #[test]
    fn shift_and_backspace_never_split_surrogate_pairs_or_crlf() -> io::Result<()> {
        for codec in [
            Encoding::Utf8,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Utf32Be,
        ] {
            let mut t = make("A🐟B\r\nC", codec)?;
            t.text_key(Key::ArrowRight, Modifiers::NONE)?;
            let pos = t.cursor.pos;
            t.text_key(Key::ArrowRight, Modifiers::SHIFT)?;
            assert_eq!(t.payload()?.text, "🐟");
            assert_eq!(t.payload()?.bytes, codec.bytes("🐟")?);
            let r = t.cursor.selection(t.doc.len());
            t.toggle_text()?;
            assert_eq!(t.cursor.selection(t.doc.len()), r);
            t.toggle_text()?;
            t.write_text("é", "Saisie de texte")?;
            assert_eq!(t.cursor.pos, pos + codec.bytes("é")?.len() as u64);
            t.text_key(Key::End, Modifiers::NONE)?;
            t.text_key(Key::ArrowRight, Modifiers::NONE)?;
            t.text_key(Key::Backspace, Modifiers::NONE)?;
            let mut want = codec.bom().to_vec();
            want.extend(codec.bytes("AéBC")?);
            assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, want);
        }
        Ok(())
    }
    #[test]
    fn consecutive_edits_in_a_large_text_share_the_line_index() -> io::Result<()> {
        let mut t = make(&"text to edit\r\n".repeat(25_000), Encoding::Utf8)?;
        let start = std::time::Instant::now();
        while t.text.index.is_none() {
            t.text.sync(&t.doc)?;
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::yield_now();
        }
        t.cursor.go(165_003, false, t.doc.len());
        for value in ["é", "🐟", "X", "\r", "\n", "Y"] {
            t.write_text(value, "Saisie de texte")?;
            t.text.sync(&t.doc)?;
            assert!(t.text.job.is_none());
            let idx = t.text.index.as_ref().unwrap();
            let rebuilt = Index::build(t.doc.snapshot(), idx.layout, &mut |_, _| true)?;
            assert_eq!(
                (idx.lines, idx.rows, idx.max_width, idx.breaks),
                (
                    rebuilt.lines,
                    rebuilt.rows,
                    rebuilt.max_width,
                    rebuilt.breaks
                )
            );
            for i in [0, 500, 11800, 20000, 25000] {
                assert_eq!(idx.row(i)?.start, rebuilt.row(i)?.start);
            }
        }
        t.history(false);
        t.text.sync(&t.doc)?;
        assert!(t.text.job.is_none());
        Ok(())
    }
}
