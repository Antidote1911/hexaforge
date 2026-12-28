use super::*;
use crate::{interface::tr, secondary};

impl App {
    fn panel_shown(&self, kind: Kind) -> bool {
        let search = &self.tabs[self.active].search;
        self.workspace_visibility(kind)
            && (kind != Results || !search.hits.is_empty() || search.report.is_some())
    }

    pub(crate) fn visible_panels(&self) -> Vec<Slot> {
        let mut slots = self.spaces.slots();
        slots.retain(|slot| self.panel_shown(slot.kind));
        slots
    }
}

impl Workspaces {
    pub(crate) fn panel_windows(&self, ui: &mut Ui, slots: &[Slot]) {
        if ui.ctx().embed_viewports() {
            return;
        }
        ui.menu_button(
            (
                crate::icons::Icon::Command(crate::Action::OpenRange).atom(),
                tr("Panneaux détachés"),
            ),
            |ui| {
                for slot in slots {
                    let id = self.window_id(*slot);
                    let mut detached = secondary::is_detached(ui.ctx(), id);
                    if ui.checkbox(&mut detached, tr(slot.kind.name())).changed() {
                        let rect = detached.then(|| {
                            let screen = ui.ctx().content_rect();
                            let size = Vec2::from(slot.window).min(screen.size());
                            Rect::from_center_size(screen.center(), size)
                        });
                        secondary::set_detached(ui.ctx(), id, rect);
                        ui.close();
                    }
                }
                if slots.is_empty() {
                    ui.label(tr("Aucun panneau visible"));
                }
            },
        );
    }

    fn window_id(&self, slot: Slot) -> Id {
        Id::unique(("panneau", slot.kind, slot.edge, self.revision))
    }

    pub fn draw(&mut self, ui: &mut Ui, mut slot: Slot, mut render: impl FnMut(&mut Ui)) {
        let locked = self.data.current().locked;
        let old = slot;
        let salt = ("panneau", slot.kind, slot.edge, self.revision);
        let temporary = slot.edge != Floating
            && !slot.kind.compact()
            && if slot.kind.vertical() {
                ui.available_width() < slot.kind.limits().0 + 176.
            } else {
                ui.available_height() < slot.kind.limits().0 + 98.
            };
        let id = self.window_id(slot);
        if slot.edge == Floating || temporary || secondary::is_detached(ui.ctx(), id) {
            let ctx = ui.ctx().clone();
            let screen = ctx.content_rect();
            let min = vec2(
                if slot.kind.vertical() {
                    slot.kind.limits().0
                } else {
                    365.
                },
                slot.kind.limits().0.min(115.),
            );
            let size = Vec2::from(slot.window)
                .min(screen.size() - vec2(34., 72.))
                .max(min);
            let pos = Pos2::from(slot.position)
                .min(screen.max - size - vec2(22., 50.))
                .max(screen.min);
            let mut open = true;
            let response = secondary::tool(
                &ctx,
                id,
                tr(slot.kind.name()),
                &mut open,
                ui.is_enabled(),
                |window| {
                    window
                        .min_size(min)
                        .default_size(size)
                        .default_pos(pos)
                        .constrain_to(screen)
                        .resizable(!locked)
                        .movable(!locked)
                        .collapsible(false)
                },
                |ui| {
                    let available = ui.available_size();
                    ui.set_min_size(available);
                    render(ui);
                },
            );
            if !open {
                self.close = Some(slot.kind);
            }
            if let Some(rect) = response
                && slot.edge == Floating
            {
                slot.position = [rect.min.x, rect.min.y];
                slot.window = [rect.width(), rect.height()];
            }
        } else {
            let mut panel = match slot.edge {
                Left => Panel::left(salt),
                Right => Panel::right(salt),
                Top => Panel::top(salt),
                Bottom => Panel::bottom(salt),
                Floating => unreachable!(),
            };
            let (min, _, max) = slot.kind.limits();
            if !slot.kind.compact() {
                let available = if slot.kind.vertical() {
                    ui.available_width() - 185.
                } else {
                    ui.available_height() - 132.
                };
                let max = available.clamp(min, max);
                panel = panel
                    .default_size(slot.size.min(max))
                    .size_range(min..=max)
                    .resizable(!locked);
            }
            let frame = if slot.kind.vertical() {
                Frame::new()
                    .fill(colors().panel)
                    .inner_margin(Margin::symmetric(
                        if slot.kind == Explorer { 10 } else { 14 },
                        if slot.kind == Explorer { 8 } else { 7 },
                    ))
            } else {
                strip(colors().panel)
            };
            let response = panel
                .frame(frame)
                .show(ui, |ui| {
                    if !slot.kind.compact() {
                        ui.set_min_size(ui.available_size());
                    }
                    render(ui)
                })
                .response;
            let spot = match slot.kind {
                Inspector => crate::learning::Spot::Inspector,
                kind => crate::learning::Spot::Panel(kind),
            };
            crate::learning::mark(ui.ctx(), spot, response.rect);
            if !slot.kind.compact() {
                slot.size = if slot.kind.vertical() {
                    response.rect.width()
                } else {
                    response.rect.height()
                };
            }
        }
        slot.normalize();
        if !locked && old != slot {
            *self.data.current_mut().slot(slot.kind) = slot;
            self.changed();
        }
    }
}
