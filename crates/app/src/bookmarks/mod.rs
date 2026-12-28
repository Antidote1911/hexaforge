mod exchange;
mod ui;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, config, preferences::Recent, query::NUMBERS, tab::hex_string};
use eframe::egui::Color32;
pub use exchange::Format;
use serde::{Deserialize, Serialize};
use std::{io, ops::Range, path::PathBuf};
pub use ui::{Form, panel};

#[derive(Clone, Serialize, Deserialize)]
struct Mark {
    name: String,
    span: Range<u64>,
    note: String,
    bg: [u8; 3],
    fg: [u8; 3],
    type_name: String,
    big: bool,
    follow: bool,
    hidden: bool,
    locked: bool,
    quick: bool,
    #[serde(default)]
    attributes: exchange::Attributes,
}
impl Mark {
    fn new(t: &Tab, quick: bool) -> io::Result<Self> {
        let span = t.cursor.selected_or_byte(t.doc.len());
        if span.is_empty() {
            return Err(io::Error::other(tr("Placez le curseur sur un octet")));
        }
        let colors = [
            [39, 86, 109],
            [92, 57, 122],
            [110, 74, 40],
            [35, 96, 79],
            [112, 46, 74],
        ];
        Ok(Self {
            name: if quick {
                say!("Signet 0x{:X}" => "Bookmark 0x{:X}", t.base.display(span.start))
            } else {
                String::new()
            },
            span,
            quick,
            note: String::new(),
            bg: colors[t.book.marks.len() % colors.len()],
            fg: [235, 247, 255],
            type_name: String::new(),
            big: t.big,
            follow: false,
            hidden: false,
            locked: false,
            attributes: Default::default(),
        })
    }
    fn span(&self, cursor: u64) -> Range<u64> {
        if self.follow {
            cursor..cursor.saturating_add(self.span.end - self.span.start)
        } else {
            self.span.clone()
        }
    }
    fn colors(&self) -> (Color32, Color32) {
        (
            Color32::from_rgb(self.bg[0], self.bg[1], self.bg[2]),
            Color32::from_rgb(self.fg[0], self.fg[1], self.fg[2]),
        )
    }
    fn value(&self, t: &Tab) -> String {
        let r = self.span(t.cursor.pos);
        if r.end > t.doc.len() || r.is_empty() {
            return tr("Hors du document").into();
        }
        let kind = NUMBERS
            .iter()
            .find(|(name, _)| *name == self.type_name)
            .map(|(_, k)| *k);
        let width = kind.map_or(1, |k| k.width(&[]));
        let take = if kind.is_some() { 4 * width } else { 10 };
        let end = r.start.saturating_add(take as u64).min(r.end);
        let Ok(bytes) = t.doc.snapshot().slice(r.start..end) else {
            return tr("Indisponible").into();
        };
        let mut text = if let Some(kind) = kind {
            let values = bytes
                .chunks_exact(width)
                .filter_map(|b| kind.decode(b, self.big))
                .collect::<Vec<_>>()
                .join(", ");
            format!(
                "{} {}   {values}",
                self.type_name,
                if self.big { "BE" } else { "LE" }
            )
        } else {
            hex_string(&bytes)
        };
        if end < r.end {
            text.push_str(" …");
        }
        text
    }
}
#[derive(Default)]
pub struct Book {
    marks: Vec<Mark>,
    filter: String,
    pub changed: bool,
}
pub struct ReportMark {
    pub name: String,
    pub span: Range<u64>,
    pub note: String,
    pub kind: String,
    pub color: [u8; 3],
}
impl Book {
    pub(crate) fn for_template(
        &self,
        cursor: u64,
        range: &Range<u64>,
    ) -> Vec<hexaforge_models::language::Bookmark> {
        self.marks
            .iter()
            .filter_map(|m| {
                let span = m.span(cursor);
                if m.hidden || span.start < range.start || span.end > range.end {
                    return None;
                }
                Some(hexaforge_models::language::Bookmark {
                    name: m.name.clone(),
                    ty: m.type_name.clone(),
                    position: span.start - range.start,
                    array: m.attributes.array,
                    moving: m.follow,
                    foreground: (!m.attributes.auto_fg).then_some(m.fg),
                    background: (!m.attributes.auto_bg).then_some(m.bg),
                })
            })
            .collect()
    }
    pub fn for_report(&self, cursor: u64) -> impl Iterator<Item = ReportMark> + '_ {
        self.marks
            .iter()
            .filter(|m| !m.hidden)
            .map(move |m| ReportMark {
                name: m.name.clone(),
                span: m.span(cursor),
                note: m.note.clone(),
                kind: m.type_name.clone(),
                color: m.bg,
            })
    }
    pub fn range(&self, id: usize, cursor: u64) -> io::Result<(Range<u64>, String)> {
        self.marks
            .get(id)
            .map(|m| (m.span(cursor), m.name.clone()))
            .ok_or_else(|| io::Error::other(tr("Signet introuvable")))
    }
    pub fn subset(&self, range: Range<u64>) -> Self {
        let marks = self
            .marks
            .iter()
            .filter(|m| !m.follow && m.span.start >= range.start && m.span.end <= range.end)
            .cloned()
            .map(|mut m| {
                m.span = m.span.start - range.start..m.span.end - range.start;
                m
            })
            .collect();
        Self {
            marks,
            ..Default::default()
        }
    }
    pub fn swatches(&self, cursor: u64) -> impl Iterator<Item = (Range<u64>, Color32)> + '_ {
        self.marks
            .iter()
            .filter(|m| !m.hidden)
            .map(move |m| (m.span(cursor), m.colors().0))
    }
    pub fn empty(&self) -> bool {
        self.marks.is_empty()
    }
    pub fn highlight(&self, cursor: u64, window: Range<u64>) -> Vec<Option<(Color32, Color32)>> {
        if self.empty() {
            return vec![];
        }
        let mut cells = vec![None; (window.end - window.start) as usize];
        for mark in self.marks.iter().filter(|m| !m.hidden) {
            let span = mark.span(cursor);
            let start = span.start.max(window.start);
            let end = span.end.min(window.end);
            if start < end {
                cells[(start - window.start) as usize..(end - window.start) as usize]
                    .fill(Some(mark.colors()));
            }
        }
        cells
    }
    pub fn tooltip(&self, at: u64, cursor: u64) -> String {
        self.marks
            .iter()
            .filter(|m| !m.hidden && m.span(cursor).contains(&at))
            .map(|m| {
                if m.note.is_empty() {
                    m.name.clone()
                } else {
                    format!("{}\n{}", m.name, m.note)
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn clear(&mut self) {
        self.marks.retain(|m| m.locked);
        self.changed = true;
    }
}
impl Tab {
    pub fn bookmark_results(
        &mut self,
        count: u64,
        mut get: impl FnMut(u64) -> Range<u64>,
    ) -> io::Result<()> {
        if count == 0 || count > exchange::MAX_MARKS.saturating_sub(self.book.marks.len()) as u64 {
            return Err(io::Error::other(tr(
                "Les résultats doivent tenir dans la limite de 50 000 signets par document",
            )));
        }
        let mut batch = Vec::with_capacity(count as usize);
        for i in 0..count {
            let span = get(i);
            if span.is_empty() || span.end > self.doc.len() {
                return Err(io::Error::other(tr(
                    "Impossible de créer un signet pour une occurrence vide ou hors du document",
                )));
            }
            batch.push(Mark {
                name: say!("Résultat {} · 0x{:X}" => "Result {} · 0x{:X}", i + 1, self.base.display(span.start)),
                span,
                quick: false,
                note: String::new(),
                bg: [39, 86, 109],
                fg: [235, 247, 255],
                type_name: String::new(),
                big: self.big,
                follow: false,
                hidden: false,
                locked: false,
                attributes: Default::default(),
            });
        }
        self.book.marks.extend(batch);
        self.book.filter.clear();
        self.book.changed = true;
        Ok(())
    }
    pub fn toggle_mark(&mut self) -> io::Result<()> {
        let mark = Mark::new(self, true)?;
        if let Some(i) = self
            .book
            .marks
            .iter()
            .position(|m| m.quick && m.span.start == mark.span.start)
        {
            if self.book.marks[i].locked {
                return Err(io::Error::other(tr("Ce signet est verrouillé")));
            }
            self.book.marks.remove(i);
        } else {
            self.book.marks.push(mark);
        }
        self.book.changed = true;
        Ok(())
    }
    pub fn next_mark(&mut self, back: bool) -> io::Result<()> {
        let pos = self.cursor.selected_or_byte(self.doc.len()).start;
        let mut marks = self
            .book
            .marks
            .iter()
            .filter(|m| !m.follow && m.span.end <= self.doc.len())
            .map(|m| m.span.clone())
            .collect::<Vec<_>>();
        marks.sort_by_key(|r| r.start);
        let span = if back {
            marks.iter().rev().find(|r| r.start < pos).or(marks.last())
        } else {
            marks.iter().find(|r| r.start > pos).or(marks.first())
        }
        .ok_or_else(|| io::Error::other(tr("Aucun signet fixe dans le document")))?;
        self.cursor.select(span.clone());
        self.reason = Some(tr("Signet"));
        Ok(())
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct SavedBook {
    source: Recent,
    marks: Vec<Mark>,
}
#[derive(Default)]
pub struct Store {
    path: Option<PathBuf>,
    books: Vec<SavedBook>,
}
impl Store {
    pub fn annotated(&self) -> impl Iterator<Item = &Recent> {
        self.books.iter().map(|b| &b.source)
    }
    pub fn load(&mut self) -> io::Result<()> {
        let path = config::path("bookmarks.json")?;
        self.books = config::load(&path)?;
        self.path = Some(path);
        for b in &mut self.books {
            b.marks.retain(|m| m.span.start < m.span.end);
        }
        self.books.retain(|b| !b.marks.is_empty());
        Ok(())
    }
    pub fn rename(&mut self, old: &std::path::Path, next: &std::path::Path) -> io::Result<()> {
        if !self.books.iter().any(|b| b.source.path == old) {
            return Ok(());
        }
        for b in &mut self.books {
            if b.source.path == old {
                b.source.path = next.into();
            }
        }
        if let Some(path) = &self.path {
            config::save(path, &self.books)?;
        }
        Ok(())
    }
    pub fn attach(&self, t: &mut Tab) {
        if let Some(p) = t.source_path()
            && let Some(b) = self
                .books
                .iter()
                .find(|b| b.source.path == p && b.source.mapped == t.mapping.is_some())
        {
            t.book.marks = b.marks.clone();
        }
    }
    pub fn flush(&mut self, t: &mut Tab) -> io::Result<()> {
        if !std::mem::take(&mut t.book.changed) {
            return Ok(());
        }
        let Some(p) = t.source_path() else {
            return Ok(());
        };
        let source = Recent {
            path: p.to_owned(),
            mapped: t.mapping.is_some(),
        };
        self.books.retain(|b| b.source != source);
        if !t.book.marks.is_empty() {
            self.books.insert(
                0,
                SavedBook {
                    source,
                    marks: t.book.marks.clone(),
                },
            );
        }
        if let Some(path) = &self.path {
            config::save(path, &self.books)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Document;
    #[test]
    fn toggle_jump_lock_clear_and_reopen_annotated_file() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("notes.bin");
        std::fs::write(&path, [0u8; 32])?;
        let mut t = Tab {
            doc: Document::open(&path)?,
            ..Default::default()
        };
        for pos in [7, 21, 0] {
            t.cursor.go(pos, false, 32);
            t.toggle_mark()?;
        }
        t.next_mark(true)?;
        assert_eq!(t.cursor.pos, 21);
        t.next_mark(false)?;
        assert_eq!(t.cursor.pos, 0);
        t.toggle_mark()?;
        assert_eq!(t.book.marks.len(), 2);
        t.book.marks[1].locked = true;
        t.book.clear();
        let db = dir.path().join("marks.json");
        let mut store = Store {
            path: Some(db.clone()),
            ..Default::default()
        };
        store.flush(&mut t)?;
        assert_eq!(t.book.marks.len(), 1);
        let mut opened = Tab {
            doc: Document::open(path)?,
            ..Default::default()
        };
        store.books = config::load(&db)?;
        store.attach(&mut opened);
        opened.next_mark(false)?;
        assert_eq!(opened.cursor.pos, 21);
        assert!(opened.toggle_mark().is_err());
        opened.book.marks[0].locked = false;
        opened.book.clear();
        store.flush(&mut opened)?;
        assert!(store.books.is_empty());
        Ok(())
    }
}
