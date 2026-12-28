use crate::interface::say;
use crate::interface::tr;
use crate::{Action, Tab, tab::hex_string, theme::*};
use eframe::egui::*;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TabId(u64);
impl Default for TabId {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}
#[derive(Clone, Copy)]
pub struct Visit {
    id: TabId,
    pos: u64,
    anchor: Option<u64>,
    reason: &'static str,
}

impl Visit {
    pub fn at(t: &Tab) -> Self {
        Self {
            id: t.id,
            pos: t.cursor.pos,
            anchor: t.cursor.anchor,
            reason: tr("Départ"),
        }
    }
    fn same(&self, other: &Self) -> bool {
        (self.id, self.pos, self.anchor) == (other.id, other.pos, other.anchor)
    }
}

#[derive(Default)]
pub struct Timeline {
    points: Vec<Visit>,
    current: usize,
    replay: bool,
}
impl Timeline {
    const LIMIT: usize = 256;
    fn push(&mut self, visit: Visit) {
        if !self.points.last().is_some_and(|last| last.same(&visit)) {
            self.points.push(visit);
        }
    }
    pub fn forget(&mut self, closed: TabId) {
        let removed = self
            .points
            .iter()
            .take(self.current + 1)
            .filter(|v| v.id == closed)
            .count();
        self.points.retain(|v| v.id != closed);
        self.current = self.current.saturating_sub(removed);
    }
    pub fn record(&mut self, from: Visit, tabs: &mut [Tab], active: usize) {
        let reason = tabs[active].reason;
        for t in tabs.iter_mut() {
            t.reason = None;
        }
        let mut to = Visit::at(&tabs[active]);
        if std::mem::take(&mut self.replay) {
            return;
        }
        if from.id != to.id {
            if !tabs.iter().any(|t| t.id == from.id) {
                return;
            }
            to.reason = "Onglet";
        } else if let Some(reason) = reason {
            to.reason = reason;
        } else {
            return;
        }
        if from.same(&to) {
            return;
        }
        self.points.truncate(self.current + 1);
        self.push(from);
        self.push(to);
        self.points
            .drain(..self.points.len().saturating_sub(Self::LIMIT));
        self.current = self.points.len() - 1;
    }
    pub fn back(&self) -> bool {
        self.current > 0
    }
    pub fn forward(&self) -> bool {
        self.current + 1 < self.points.len()
    }
    pub fn go(&mut self, a: Action, tabs: &mut [Tab]) -> io::Result<usize> {
        let target = match a {
            Action::Back if self.back() => self.current - 1,
            Action::Forward if self.forward() => self.current + 1,
            Action::Visit(i) if i < self.points.len() => i,
            _ => {
                return Err(io::Error::other(tr(
                    "Aucun autre saut dans cette direction",
                )));
            }
        };
        let v = self.points[target];
        let index = tabs
            .iter()
            .position(|t| t.id == v.id)
            .ok_or_else(|| io::Error::other(tr("Onglet fermé")))?;
        let t = &mut tabs[index];
        let len = t.doc.len();
        t.cursor.go(v.pos, false, len);
        t.cursor.anchor = v.anchor.map(|p| p.min(len));
        t.nav.job = None;
        self.current = target;
        self.replay = true;
        Ok(index)
    }
    pub fn menu(&self, ui: &mut Ui, tabs: &[Tab], action: &mut Option<Action>) {
        if self.points.is_empty() {
            ui.label(small(tr("Aucun déplacement")));
            return;
        }
        let width = (ui.ctx().content_rect().width() - 60.).clamp(240., 520.);
        ui.set_width(width);
        ScrollArea::vertical().max_height(380.).show_rows(
            ui,
            40.,
            self.points.len(),
            |ui, range| {
                for n in range {
                    let i = self.points.len() - n - 1;
                    let v = self.points[i];
                    let Some(t) = tabs.iter().find(|t| t.id == v.id) else {
                        continue;
                    };
                    let offset = v.pos.min(v.anchor.unwrap_or(v.pos)).min(t.doc.len());
                    let preview = match t.doc.snapshot().preview(offset, 8) {
                        Ok(bytes) if bytes.is_empty() => tr("Fin du document").into(),
                        Ok(bytes) => hex_string(&bytes),
                        Err(_) => tr("Lecture impossible").into(),
                    };
                    let (rect, r) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
                    let painter = ui.painter_at(rect);
                    if r.hovered() || i == self.current {
                        painter.rect_filled(
                            rect,
                            4.,
                            if r.hovered() {
                                colors().surface
                            } else {
                                colors().selection
                            },
                        );
                    }
                    let name = t.title();
                    let text = if name.chars().count() > 26 {
                        format!("{}…", name.chars().take(25).collect::<String>())
                    } else {
                        name.clone()
                    };
                    let pt = rect.left_top() + vec2(8., 3.);
                    painter.text(
                        pt,
                        Align2::LEFT_TOP,
                        format!("{}   ·   {text}", crate::interface::tr(v.reason)),
                        FontId::proportional(14.),
                        colors().text,
                    );
                    painter.text(
                        rect.right_top() + vec2(-10., 3.),
                        Align2::RIGHT_TOP,
                        say!("Ligne {}" => "Line {}", offset / t.grid.cols.max(1)),
                        FontId::proportional(13.),
                        colors().muted,
                    );
                    painter.text(
                        pt + vec2(0., 18.),
                        Align2::LEFT_TOP,
                        format!("0x{:08X}    {preview}", t.base.display(offset)),
                        FontId::monospace(13.),
                        colors().accent,
                    );
                    if r.on_hover_text(name).clicked() {
                        *action = Some(Action::Visit(i));
                        ui.close();
                    }
                }
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn tab() -> Tab {
        Tab {
            doc: Document::from_bytes(vec![0; 64], Access::Resizable),
            ..Tab::default()
        }
    }
    #[test]
    fn visits_follow_files_and_restore_oriented_ranges_without_recording_replay() -> io::Result<()>
    {
        let mut tabs = [tab(), tab()];
        let mut h = Timeline::default();
        let from = Visit::at(&tabs[0]);
        tabs[0].cursor.select(4..9);
        tabs[0].cursor.reverse();
        tabs[0].reason = Some("Signet");
        h.record(from, &mut tabs, 0);
        h.record(Visit::at(&tabs[0]), &mut tabs, 1);
        let from = Visit::at(&tabs[1]);
        tabs[1].cursor.select(17..20);
        tabs[1].reason = Some("Recherche");
        h.record(from, &mut tabs, 1);
        assert_eq!(h.points.len(), 4);
        for (src, action, dst) in [
            (1, Action::Back, 1),
            (1, Action::Back, 0),
            (0, Action::Forward, 1),
            (1, Action::Visit(1), 0),
        ] {
            let from = Visit::at(&tabs[src]);
            let i = h.go(action, &mut tabs)?;
            assert_eq!(i, dst);
            h.record(from, &mut tabs, i);
        }
        assert_eq!(h.points.len(), 4);
        assert_eq!((tabs[0].cursor.pos, tabs[0].cursor.anchor), (8, Some(4)));
        assert!(h.forward());
        let from = Visit::at(&tabs[0]);
        tabs[0].cursor.go(52, false, 64);
        tabs[0].reason = Some("Champ du modèle");
        h.record(from, &mut tabs, 0);
        assert!(!h.forward());
        assert_eq!(h.points.len(), 3);
        h.record(Visit::at(&tabs[0]), &mut tabs, 1);
        h.forget(tabs[0].id);
        assert!(!h.back() && !h.forward());
        Ok(())
    }
    #[test]
    fn skips_small_steps_bounds_history_and_clamps_shortened_files() -> io::Result<()> {
        let mut tabs = [tab()];
        let mut h = Timeline::default();
        let from = Visit::at(&tabs[0]);
        tabs[0].cursor.go(18, false, 64);
        h.record(from, &mut tabs, 0);
        assert!(h.points.is_empty());
        for i in 0..500 {
            let from = Visit::at(&tabs[0]);
            tabs[0].cursor.select(i % 32..i % 32 + 2);
            tabs[0].reason = Some("Signet");
            h.record(from, &mut tabs, 0);
        }
        assert_eq!(h.points.len(), Timeline::LIMIT);
        tabs[0].doc.replace(3..64, vec![], "Réduire")?;
        h.go(Action::Back, &mut tabs)?;
        assert_eq!(tabs[0].cursor.pos, 3);
        assert!(tabs[0].cursor.selection(3).is_none());
        Ok(())
    }
}
