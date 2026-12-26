use super::*;

impl Workspaces {
    pub fn draw(&mut self, ui: &mut Ui, mut slot: Slot, render: impl FnOnce(&mut Ui)) {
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
        if slot.edge == Floating || temporary {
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
            let response = Window::new(slot.kind.name())
                .id(Id::unique(salt))
                .enabled(ui.is_enabled())
                .min_size(min)
                .default_size(size)
                .default_pos(pos)
                .constrain_to(screen)
                .resizable(!locked)
                .movable(!locked)
                .collapsible(false)
                .open(&mut open)
                .show(&ctx, |ui| {
                    let available = ui.available_size();
                    ui.set_min_size(available);
                    render(ui);
                });
            if !open {
                self.close = Some(slot.kind);
            }
            if let Some(response) = response
                && response.inner.is_some()
                && !temporary
            {
                slot.position = [response.response.rect.min.x, response.response.rect.min.y];
                slot.window = [
                    response.response.rect.width(),
                    response.response.rect.height(),
                ];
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
