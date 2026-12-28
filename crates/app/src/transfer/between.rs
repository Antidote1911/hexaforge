use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, tab::hex_string, theme::*};
use eframe::egui::*;
use hexaforge_editor::number;
use std::{io, ops::Range};

struct Endpoint {
    tab: usize,
    start: String,
    size: String,
}
impl Endpoint {
    fn new(tabs: &[Tab], index: usize, source: bool) -> Self {
        let t = &tabs[index];
        let r = t.cursor.selection(t.doc.len()).unwrap_or_else(|| {
            if source {
                0..t.doc.len()
            } else {
                t.cursor.pos..t.cursor.pos
            }
        });
        Self {
            tab: index,
            start: format!("0x{:X}", t.base.display(r.start)),
            size: (r.end - r.start).to_string(),
        }
    }
    fn range(&self, tabs: &[Tab]) -> io::Result<Range<u64>> {
        let t = &tabs[self.tab];
        let start = t.base.parse(&self.start, t.cursor.pos, t.doc.len())?;
        let n = number(&self.size)?;
        let end = start
            .checked_add(n)
            .filter(|&p| p <= t.doc.len())
            .ok_or_else(|| {
                io::Error::other(say!("Plage hors de « {} »" => "Range outside “{}”", t.title()))
            })?;
        Ok(start..end)
    }
    fn show(&mut self, ui: &mut Ui, tabs: &[Tab], source: bool) {
        ui.push_id(source, |ui| {
            ui.horizontal_wrapped(|ui| {
                let before = self.tab;
                ComboBox::from_id_salt("doc")
                    .width(149.)
                    .selected_text(tabs[self.tab].title())
                    .show_ui(ui, |ui| {
                        for (i, t) in tabs.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.tab,
                                i,
                                format!("{}  ·  {}", i + 1, t.title()),
                            );
                        }
                    });
                if before != self.tab {
                    *self = Self::new(tabs, self.tab, source);
                }
                let t = &tabs[self.tab];
                ui.label(tr("Début"));
                ui.add(
                    TextEdit::singleline(&mut self.start)
                        .font(TextStyle::Monospace)
                        .desired_width(108.),
                );
                ui.label(tr("Longueur"));
                ui.add(
                    TextEdit::singleline(&mut self.size)
                        .font(TextStyle::Monospace)
                        .desired_width(74.),
                );
                if ui.button(tr("Tout")).clicked() {
                    self.start = "@0".into();
                    self.size = t.doc.len().to_string();
                }
                if ui
                    .button(tr("Reprendre"))
                    .on_hover_text(tr("Reprendre la sélection ou la plage initiale"))
                    .clicked()
                {
                    *self = Self::new(tabs, self.tab, source);
                }
            });
            let t = &tabs[self.tab];
            let line = self.range(tabs).and_then(|r| {
                if r.is_empty() {
                    return Ok(tr("Point d’insertion").into());
                }
                let bytes = t
                    .doc
                    .snapshot()
                    .preview(r.start, (r.end - r.start).min(16))?;
                Ok(say!(
                    "{}    ·    {} octets" => "{}    ·    {} bytes",
                    hex_string(&bytes),
                    r.end - r.start
                ))
            });
            ui.label(mono(
                line.unwrap_or_else(|_| "—".into()),
                if source {
                    colors().value
                } else {
                    colors().accent
                },
            ));
        });
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Before,
    After,
    Replace,
    Overwrite,
}
use Mode::*;
pub(super) struct Between {
    source: Endpoint,
    dest: Endpoint,
    mode: Mode,
    pub error: String,
}
struct Plan {
    source: Range<u64>,
    target: Range<u64>,
    size: u64,
}
impl Between {
    pub fn new(tabs: &[Tab], active: usize) -> io::Result<Self> {
        if tabs.len() < 2 {
            return Err(io::Error::other(tr(
                "Ouvrez deux documents pour transférer une plage",
            )));
        }
        let other = if active == 0 { 1 } else { active - 1 };
        let dest = Endpoint::new(tabs, active, false);
        let mode = if dest.size == "0" { Before } else { Replace };
        Ok(Self {
            source: Endpoint::new(tabs, other, true),
            dest,
            mode,
            error: String::new(),
        })
    }
    fn plan(&self, tabs: &[Tab]) -> io::Result<Plan> {
        if self.source.tab == self.dest.tab {
            return Err(io::Error::other(tr("Choisissez deux onglets différents")));
        }
        let source = self.source.range(tabs)?;
        let target = self.dest.range(tabs)?;
        if source.is_empty() {
            return Err(io::Error::other(tr("La plage source est vide")));
        }
        let n = source.end - source.start;
        let t = &tabs[self.dest.tab];
        if t.save.is_some() {
            return Err(io::Error::other(tr(
                "Écriture en cours dans la destination",
            )));
        }
        let target = match self.mode {
            Before => target.start..target.start,
            After => target.end..target.end,
            Replace => target,
            Overwrite => {
                target.start
                    ..target
                        .start
                        .checked_add(n)
                        .filter(|&end| end <= t.doc.len())
                        .ok_or_else(|| {
                            io::Error::other(tr("L’écrasement dépasserait la fin du document"))
                        })?
            }
        };
        let removed = target.end - target.start;
        t.doc.capabilities().check_edit(removed, n)?;
        let size = (t.doc.len() - removed)
            .checked_add(n)
            .ok_or_else(|| io::Error::other(tr("Taille finale hors limites")))?;
        Ok(Plan {
            source,
            target,
            size,
        })
    }
    pub fn apply(&self, tabs: &mut [Tab]) -> io::Result<usize> {
        let plan = self.plan(tabs)?;
        let block = tabs[self.source.tab].doc.snapshot().subrange(plan.source)?;
        let t = &mut tabs[self.dest.tab];
        let pos = plan.target.start;
        let len = block.len();
        t.doc
            .replace_snapshot(plan.target, block, tr("Coller depuis un onglet"))?;
        t.cursor.select(pos..pos + len);
        t.invalidate();
        Ok(self.dest.tab)
    }
    pub fn show(&mut self, ui: &mut Ui, tabs: &[Tab]) -> bool {
        ui.heading(tr("Transférer une plage"));
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Source")).color(colors().value).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr("Permuter les rôles")).clicked() {
                    std::mem::swap(&mut self.source, &mut self.dest);
                }
            });
        });
        self.source.show(ui, tabs, true);
        ui.separator();
        ui.label(RichText::new("Destination").color(colors().accent).strong());
        self.dest.show(ui, tabs, false);
        ui.add_space(4.);
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Before, tr("Insérer avant")),
                (After, tr("Insérer après")),
                (Replace, tr("Remplacer la plage")),
                (Overwrite, tr("Écraser au début")),
            ] {
                ui.selectable_value(&mut self.mode, mode, label);
            }
        });
        let plan = self.plan(tabs);
        match &plan {
            Ok(p) => {
                let t = &tabs[self.dest.tab];
                ui.label(mono(
                    say!(
                        "Début 0x{:08X}    ·    Taille finale {} octets" => "Start 0x{:08X}    ·    Final size {} bytes",
                        t.base.display(p.target.start),
                        p.size
                    ),
                    colors().accent,
                ));
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
        }
        ui.label(small(tr("La source reste intacte. Une seule annulation dans l’onglet de destination restitue la plage d’origine tant que son historique est disponible.")));
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                ui.close();
            }
            ui.add_enabled(
                plan.is_ok(),
                Button::new(tr("Transférer")).fill(colors().selection),
            )
            .clicked()
        })
        .inner
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document, Snapshot};
    fn tab(data: &[u8]) -> Tab {
        Tab {
            doc: Document::from_bytes(data.to_vec(), Access::Resizable),
            ..Default::default()
        }
    }
    #[test]
    fn all_operations_follow_ranges_and_are_reversible() -> io::Result<()> {
        let mut tabs = [tab(b"XYZ"), tab(b"12345")];
        tabs[0].cursor.select(0..2);
        tabs[1].cursor.select(1..4);
        let mut edit = Between::new(&tabs, 1)?;
        for (mode, expected) in [
            (Before, b"1XY2345".as_slice()),
            (After, b"1234XY5"),
            (Replace, b"1XY5"),
            (Overwrite, b"1XY45"),
        ] {
            edit.mode = mode;
            let i = edit.apply(&mut tabs)?;
            assert_eq!(i, 1);
            let d = &mut tabs[1].doc;
            assert_eq!(d.snapshot().slice(0..d.len())?, expected);
            d.undo();
            assert_eq!(d.snapshot().slice(0..5)?, b"12345");
        }
        edit.mode = Replace;
        std::mem::swap(&mut edit.source, &mut edit.dest);
        assert_eq!(edit.apply(&mut tabs)?, 0);
        tabs[1].doc.replace(0..5, b"other".to_vec(), "Éditer")?;
        assert_eq!(tabs[0].doc.snapshot().slice(0..4)?, b"234Z");
        Ok(())
    }
    #[test]
    fn multi_gib_transfer_preserves_snapshot_and_enforces_permissions() -> io::Result<()> {
        let mut tabs = [tab(b""), tab(b"hi")];
        let len = 5 << 30;
        tabs[0]
            .doc
            .replace_snapshot(0..0, Snapshot::repeated(vec![7, 9], len)?, "Motif")?;
        let mut edit = Between::new(&tabs, 1)?;
        tabs[1].doc.set_locked(true);
        assert!(edit.apply(&mut tabs).is_err());
        tabs[1].doc.set_locked(false);
        edit.mode = Overwrite;
        assert!(edit.apply(&mut tabs).is_err());
        edit.mode = Before;
        edit.apply(&mut tabs)?;
        tabs[0].doc.undo();
        assert_eq!(
            tabs[1].doc.snapshot().slice(len - 2..len + 2)?,
            [7, 9, b'h', b'i']
        );
        Ok(())
    }
}
