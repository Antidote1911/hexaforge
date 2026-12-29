//! Les octets de A, B et C autour du changement, chacun à ses propres adresses.
use super::*;
use crate::theme::*;
use eframe::egui::*;

const ROW: f32 = 21.;
const CELL: f32 = 22.;
const GLYPH: f32 = 8.;

pub(super) fn tint(slot: usize) -> Color32 {
    [colors().accent, colors().value, readable(196, 160, 255)][slot]
}

/// Le changement d’une référence qui contient cette adresse.
fn owner(changes: &[Change], slot: usize, pos: u64) -> Option<usize> {
    let span = |c: &Change| {
        if slot == 0 {
            c.before.clone()
        } else {
            c.after.clone()
        }
    };
    let i = changes.partition_point(|c| span(c).end <= pos);
    changes.get(i).filter(|c| span(c).contains(&pos)).map(|_| i)
}

/// L’octet de A en regard d’une adresse de C, autour du changement.
pub(super) fn facing(change: &Change, place: &Range<u64>, pos: u64) -> Option<u64> {
    if pos < place.start {
        change.before.start.checked_sub(place.start - pos)
    } else if pos >= place.end {
        change.before.end.checked_add(pos - place.end)
    } else {
        None
    }
}

pub(super) enum Click {
    Tab(usize),
    Change(usize),
    Manual(u64),
}

impl Relocation {
    pub(super) fn bytes_view(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        trio: [usize; 3],
        active: usize,
    ) -> Option<Click> {
        let refs = self.refs.clone()?;
        let change = self.change()?.clone();
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        if !area.is_positive() {
            return None;
        }
        let width = (area.width() - 16.) / 3.;
        let longest = trio.iter().map(|&i| tabs[i].doc.len()).max().unwrap_or(0);
        let digits = format!("{longest:08X}").len();
        let left = digits as f32 * 8. + 12.;
        let columns = [16, 8, 4]
            .into_iter()
            .find(|&n| left + n as f32 * (CELL + GLYPH) + 8. <= width)
            .unwrap_or(4_i64);
        let rows = (((area.height() - 24.) / ROW) as i64).max(1);
        let lead = rows / 3;
        let spans = self.spans();
        // Le début du changement occupe la même colonne dans les trois volets.
        let place = spans[2].clone().unwrap_or_else(|| {
            let at = self
                .preferred
                .map_or(change.before.start, |(pos, _)| pos)
                .min(tabs[trio[2]].doc.len());
            at..at
        });
        let starts = [change.before.start, change.after.start, place.start].map(|v| v as i64);
        if ui.rect_contains_pointer(area) && ui.is_enabled() {
            self.wheel -= ui.input(|i| i.smooth_scroll_delta.y) / ROW;
            self.shift += self.wheel.trunc() as i64;
            self.wheel = self.wheel.fract();
        }
        let above = starts.into_iter().max().unwrap_or(0) / columns;
        let below = (0..3)
            .map(|k| tabs[trio[k]].doc.len() as i64 - starts[k])
            .max()
            .unwrap_or(0)
            / columns;
        self.shift = self.shift.clamp((lead - above).min(0), below.max(0));
        let column = starts[0] % columns;

        let mut click = None;
        for slot in 0..3 {
            let pane = Rect::from_min_size(
                area.min + vec2(slot as f32 * (width + 8.), 0.),
                vec2(width, area.height()),
            );
            let tab = &tabs[trio[slot]];
            let color = tint(slot);
            let p = ui.painter_at(pane);
            p.rect_filled(pane, 3., colors().surface);
            let head = Rect::from_min_size(pane.min, vec2(width, 22.));
            let response = ui
                .interact(
                    head,
                    ui.make_persistent_id(("relocation-head", slot)),
                    Sense::click(),
                )
                .on_hover_text(tr("Afficher cet onglet"));
            p.text(
                head.left_center() + vec2(6., 0.),
                Align2::LEFT_CENTER,
                format!("{}   {}", LETTERS[slot], tab.title()),
                FontId::proportional(13.),
                if active == trio[slot] || response.hovered() {
                    color
                } else {
                    colors().text
                },
            );
            if response.clicked() {
                click = Some(Click::Tab(trio[slot]));
            }
            let len = tab.doc.len() as i64;
            let first = starts[slot] - column + (self.shift - lead) * columns;
            let from = first.clamp(0, len);
            let to = (first + rows * columns).clamp(0, len);
            let Ok(bytes) = tab.doc.snapshot().window(from as u64..to as u64) else {
                p.text(
                    pane.center(),
                    Align2::CENTER_CENTER,
                    tr("Lecture indisponible"),
                    FontId::proportional(13.),
                    colors().muted,
                );
                continue;
            };
            let known = slot < 2 || spans[2].is_some();
            let span = match slot {
                0 => &change.before,
                1 => &change.after,
                _ => &place,
            };
            for row in 0..rows {
                let start = first + row * columns;
                let y = pane.top() + 24. + row as f32 * ROW;
                if start + columns <= 0 || start > len {
                    continue;
                }
                p.text(
                    pos2(pane.left() + 6., y + ROW / 2.),
                    Align2::LEFT_CENTER,
                    format!("{:0digits$X}", tab.base.display(start.max(0) as u64)),
                    FontId::monospace(13.),
                    colors().muted,
                );
                for col in 0..columns {
                    let at = start + col;
                    let x = pane.left() + left + col as f32 * CELL;
                    let cell = Rect::from_min_size(pos2(x, y), vec2(CELL, ROW - 1.));
                    // Une plage vide se place entre deux octets.
                    if known && span.is_empty() && at == span.start as i64 {
                        p.rect_filled(
                            Rect::from_min_size(cell.min - vec2(1., 0.), vec2(2., ROW - 1.)),
                            0.,
                            color,
                        );
                    }
                    let Some(value) = (at >= from && at < to)
                        .then(|| bytes[(at - from) as usize])
                        .flatten()
                    else {
                        continue;
                    };
                    let pos = at as u64;
                    let current = known && span.contains(&pos);
                    let other = (slot < 2 && !current)
                        .then(|| owner(&refs.changes, slot, pos))
                        .flatten();
                    let near =
                        pos.abs_diff(span.start).min(pos.abs_diff(span.end)) <= self.radius as u64;
                    let own = slot == 2
                        && known
                        && near
                        && facing(&change, span, pos).is_some_and(|i| {
                            owner(&refs.changes, 0, i).is_none()
                                && refs.a.get(i as usize) != Some(&value)
                        });
                    let ink = if current {
                        color
                    } else if own || other.is_some() {
                        colors().warning
                    } else if known && near {
                        colors().text
                    } else {
                        colors().muted
                    };
                    let response = ui.interact(
                        cell,
                        ui.make_persistent_id(("relocation-byte", slot, pos)),
                        Sense::click(),
                    );
                    if current || response.hovered() {
                        p.rect_filled(cell, 2., colors().selection);
                    } else if own {
                        p.rect_filled(cell, 2., colors().warning.gamma_multiply(0.18));
                    }
                    p.text(
                        cell.center(),
                        Align2::CENTER_CENTER,
                        format!("{value:02X}"),
                        FontId::monospace(14.),
                        ink,
                    );
                    p.text(
                        pos2(
                            pane.left() + left + columns as f32 * CELL + 6. + col as f32 * GLYPH,
                            y + ROW / 2.,
                        ),
                        Align2::LEFT_CENTER,
                        if value.is_ascii_graphic() {
                            char::from(value)
                        } else {
                            '·'
                        },
                        FontId::monospace(13.),
                        ink,
                    );
                    if response.clicked() {
                        click = if slot == 2 {
                            Some(Click::Manual(pos))
                        } else {
                            other.map(Click::Change)
                        };
                    }
                }
            }
        }
        click
    }
}
