use crate::interface::tr;
use crate::{App, Tab, addressing::Base, theme::*, timeline::TabId};
use eframe::egui::*;
use hexaforge_core::{Access, Document, Snapshot};
use std::{io, ops::Range};

pub struct Source {
    tab: TabId,
    name: String,
    snapshot: Snapshot,
    span: Range<u64>,
    base: Base,
}
impl Source {
    pub fn show(&self, ui: &mut Ui) -> bool {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(colors().accent, tr("Vue de plage"));
            ui.separator();
            ui.add(Label::new(&self.name).truncate());
            ui.label(mono(
                format!(
                    "0x{:08X} – 0x{:08X}",
                    self.base.display(self.span.start),
                    self.base.display(self.span.end - 1)
                ),
                colors().text,
            ));
            ui.label(small(tr("Instantané en lecture seule")));
            ui.button(tr("Revoir dans la source")).clicked()
        })
        .inner
    }
}
impl Tab {
    fn section(&self, range: Range<u64>, alias: String) -> io::Result<Tab> {
        if range.is_empty() || range.end > self.doc.len() {
            return Err(io::Error::other(tr("Plage vide ou hors du document")));
        }
        let source = self.doc.snapshot();
        let data = source.subrange(range.clone())?;
        let mut caps = Access::ReadOnly.capabilities();
        caps.save_as = !data.has_gaps();
        let doc = Document::from_source(data, caps)?;
        let base = Base(self.base.display(range.start));
        Ok(Tab {
            alias,
            base,
            big: self.big,
            doc,
            book: self.book.subset(range.clone()),
            section: Some(Source {
                tab: self.id,
                name: self.title(),
                snapshot: source.clone(),
                span: range,
                base: self.base,
            }),
            ..Default::default()
        })
    }
}
impl App {
    pub fn open_range(&mut self, range: Range<u64>, label: String) -> io::Result<()> {
        let mut section = self.tabs[self.active].section(range, label)?;
        self.serial += 1;
        section.untitled = self.serial;
        self.tabs.push(section);
        self.active = self.tabs.len() - 1;
        self.show_marks = false;
        self.history = false;
        self.comparison.close();
        Ok(())
    }
    pub fn return_to_source(&mut self) -> io::Result<()> {
        let Some(source) = &self.tabs[self.active].section else {
            return Ok(());
        };
        let index = self
            .tabs
            .iter()
            .position(|t| t.id == source.tab)
            .ok_or_else(|| io::Error::other(tr("L’onglet source a été fermé")))?;
        if !self.tabs[index].doc.snapshot().same_root(&source.snapshot) {
            return Err(io::Error::other(tr(
                "La source a changé depuis la création de cette vue",
            )));
        }
        let span = source.span.clone();
        let t = &mut self.tabs[index];
        t.cursor.select(span);
        t.reason = Some(tr("Source de la plage"));
        self.active = index;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn readonly_section_tracks_physical_bytes_after_source_edit() -> io::Result<()> {
        let mut t = Tab {
            base: Base(u64::MAX - 3),
            big: true,
            doc: Document::from_bytes((0..32).collect(), Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(9..14);
        t.toggle_mark()?;
        let view = t.section(8..20, "Test".into())?;
        assert_eq!(view.base, Base(4));
        assert!(view.big && !view.doc.dirty() && !view.doc.can_lock());
        assert_eq!(view.book.range(0, 0)?.0, 1..6);
        assert!(view.doc.capabilities().save_as);
        assert_eq!(view.doc.snapshot().slice(0..3)?, [8, 9, 10]);
        t.doc.replace(8..10, vec![45, 46], "Édition")?;
        assert_eq!(view.doc.snapshot().slice(0..3)?, [8, 9, 10]);
        assert!(
            !view
                .section
                .as_ref()
                .unwrap()
                .snapshot
                .same_root(t.doc.snapshot())
        );
        assert!(t.section(1..1, "".into()).is_err());
        assert!(t.section(30..35, "".into()).is_err());
        Ok(())
    }
}
