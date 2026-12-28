//! Scale controls in the bottom right corner.
//!
//! The scale follows the drag. The controls then keep their place and size on
//! the screen, so that the handle stays under the pointer while everything
//! else is resized.
use super::*;
use crate::interface::tr;

const RAIL: f32 = 90.;
const MIN: u16 = 75;
const MAX: u16 = 200;
const STEP: u16 = 5;

/// Places are in physical pixels, which do not depend on the scale.
struct Drag {
    group: Rect,
    rail: Rangef,
    grab: f32,
    zoom: f32,
    value: u16,
}
impl Drag {
    fn follow(&mut self, x: f32) {
        self.value = remap_clamp(
            x + self.grab,
            self.rail,
            Rangef::new(f32::from(MIN), f32::from(MAX)),
        )
        .round() as u16;
    }
}

#[derive(Default)]
pub(super) struct Scale {
    drag: Option<Drag>,
    /// Number being typed or dragged, applied once the pointer is released.
    pending: Option<u16>,
    width: Option<f32>,
    /// Scale that starts with the next frame.
    next: Option<f32>,
    /// Last pointer position in the main window, in physical pixels.
    pointer: Option<Vec2>,
}
impl Scale {
    pub fn width(&self) -> f32 {
        self.width.unwrap_or(290.) + 8.
    }
    pub fn set(&mut self, ctx: &Context, factor: f32) {
        self.next = Some(factor);
        ctx.set_zoom_factor(factor);
    }
    /// The backend converts the pointer position with the scale in use when
    /// the mouse moved. Convert it again after a change: otherwise a still
    /// pointer would point elsewhere, and the next click would miss.
    pub fn correct_pointer(&mut self, ctx: &Context, input: &mut RawInput) {
        if input.viewport_id != ViewportId::ROOT {
            return;
        }
        let old = ctx.pixels_per_point();
        let new = self
            .next
            .take()
            .map_or(old, |zoom| old / ctx.zoom_factor() * zoom);
        let mut moved = false;
        for event in &mut input.events {
            match event {
                Event::PointerMoved(pos) => {
                    let place = pos.to_vec2() * old;
                    self.pointer = Some(place);
                    *pos = (place / new).to_pos2();
                    moved = true;
                }
                Event::PointerButton { pos, .. } => {
                    if let Some(place) = self.pointer {
                        *pos = (place / new).to_pos2();
                    }
                }
                Event::PointerGone => self.pointer = None,
                _ => {}
            }
        }
        if old != new
            && !moved
            && let Some(place) = self.pointer
        {
            input
                .events
                .insert(0, Event::PointerMoved((place / new).to_pos2()));
        }
    }
    /// Returns a scale to keep. During a drag, it is only shown.
    pub fn show(&mut self, ui: &mut Ui) -> Option<u16> {
        let ctx = ui.ctx().clone();
        let pixels = ctx.pixels_per_point();
        let first = ctx.current_pass_index() == 0;
        let shown = (ctx.zoom_factor() * 100.).round() as u16;
        let mut chosen = None;
        if first && let Some(drag) = &mut self.drag {
            let moved = ui.input(|i| {
                i.events.iter().rev().find_map(|e| match e {
                    Event::PointerMoved(p) => Some(p.x),
                    _ => None,
                })
            });
            if let Some(x) = moved {
                drag.follow(x * pixels);
                let factor = f32::from(drag.value) / 100.;
                self.next = Some(factor);
                ctx.set_zoom_factor(factor);
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                chosen = Some(drag.value);
                self.drag = None;
            }
        }
        let mut value = chosen
            .or(self.drag.as_ref().map(|d| d.value))
            .or(self.pending)
            .unwrap_or(shown);

        let height = ui.spacing().interact_size.y;
        let size = vec2(self.width() - 8., height);
        let (mut rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut k = 1.;
        if let Some(drag) = &self.drag {
            rect = drag.group / pixels;
            k = drag.zoom / ctx.zoom_factor();
        }
        let mut ui = ui.new_child(
            UiBuilder::new()
                .id_salt("scale")
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center)),
        );
        if self.drag.is_some() {
            // Panels below may have grown under the controls.
            ui.set_clip_rect(ctx.content_rect());
            ui.painter()
                .rect_filled(rect.expand(4. * k), 4. * k, super::colors().panel);
        }
        let style = ui.style_mut();
        for font in style.text_styles.values_mut() {
            font.size *= k;
        }
        style.spacing.item_spacing = vec2(6., 0.) * k;
        style.spacing.button_padding = vec2(6., 2.) * k;
        style.spacing.interact_size *= k;
        let height = height * k;

        for (label, hint, enabled, target) in [
            (
                "+",
                tr("Agrandir l’interface"),
                value < MAX,
                (value / STEP + 1) * STEP,
            ),
            (
                "−",
                tr("Réduire l’interface"),
                value > MIN,
                value.saturating_sub(1) / STEP * STEP,
            ),
            ("100 %", tr("Rétablir l’échelle à 100 %"), value != 100, 100),
        ] {
            let button = Button::new(label).min_size(Vec2::splat(height));
            if ui
                .add_enabled(enabled, button)
                .on_hover_text(tr(hint))
                .clicked()
            {
                chosen = Some(target.clamp(MIN, MAX));
            }
        }
        // The buttons and the number are enough in a very narrow window.
        if self.drag.is_some() || ctx.content_rect().width() >= 480. {
            let (rect, response) = ui.allocate_exact_size(vec2(RAIL * k, height), Sense::drag());
            let handle = vec2(height * 0.24, height * 0.8);
            let rail = rect.x_range().shrink(handle.x / 2.);
            let x = remap_clamp(
                f32::from(value),
                Rangef::new(f32::from(MIN), f32::from(MAX)),
                rail,
            );
            if first
                && self.drag.is_none()
                && ui.input(|i| i.pointer.primary_pressed())
                && response.is_pointer_button_down_on()
                && let Some(pointer) = response.interact_pointer_pos()
            {
                // Taking the handle by its edge must not move it.
                let grab = if (x - pointer.x).abs() <= handle.x {
                    x - pointer.x
                } else {
                    0.
                };
                let mut drag = Drag {
                    group: Rect::from_min_size(ui.max_rect().min, size) * pixels,
                    rail: Rangef::new(rail.min * pixels, rail.max * pixels),
                    grab: grab * pixels,
                    zoom: ctx.zoom_factor(),
                    value,
                };
                if grab == 0. {
                    drag.follow(pointer.x * pixels);
                    self.set(&ctx, f32::from(drag.value) / 100.);
                }
                self.drag = Some(drag);
            }
            let line = Rect::from_center_size(rect.center(), vec2(rect.width(), 4. * k));
            ui.painter()
                .rect_filled(line, 2. * k, super::colors().control());
            ui.painter().rect_filled(
                Rect::from_center_size(pos2(x, rect.center().y), handle),
                ui.visuals().widgets.inactive.corner_radius,
                super::colors().accent,
            );
            response.on_hover_text(tr("Échelle de l’interface"));
        }
        let number = ui
            .add(
                DragValue::new(&mut value)
                    .range(MIN..=MAX)
                    .clamp_existing_to_range(false)
                    .update_while_editing(false)
                    .suffix(" %"),
            )
            .on_hover_text(tr("Échelle de l’interface"));
        if self.drag.is_none() {
            if number.changed() {
                self.pending = Some(value);
            }
            if !ctx.input(|i| i.pointer.any_down()) {
                chosen = chosen.or(self.pending.take());
            }
            let width = ui.min_rect().width();
            if self.width.is_none_or(|w| (w - width).abs() > 0.5) {
                self.width = Some(width);
                ctx.request_repaint();
            }
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = vec2(1000., 200.);

    #[derive(Default)]
    struct Screen {
        ctx: Context,
        scale: Scale,
        /// As in the window backend, converted when the mouse moves.
        mouse: Pos2,
    }
    impl Screen {
        fn new(zoom: f32) -> Self {
            let mut screen = Self::default();
            screen.ctx.set_zoom_factor(zoom);
            for _ in 0..3 {
                assert_eq!(screen.frame(vec![]), None);
            }
            screen
        }
        fn frame(&mut self, events: Vec<Event>) -> Option<u16> {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    SCREEN / self.ctx.zoom_factor(),
                )),
                events,
                ..Default::default()
            };
            self.scale.correct_pointer(&self.ctx, &mut input);
            let mut chosen = None;
            let mut output = self
                .ctx
                .run_ui(input, |ui| chosen = chosen.or(self.scale.show(ui)));
            output.textures_delta.clear();
            if let Some(value) = chosen {
                self.scale.set(&self.ctx, f32::from(value) / 100.);
            }
            chosen
        }
        /// `x` is in physical pixels.
        fn move_to(&mut self, x: f32) -> Option<u16> {
            self.mouse = pos2(x, 12.) / self.ctx.zoom_factor();
            self.frame(vec![Event::PointerMoved(self.mouse)])
        }
        fn button(&mut self, pressed: bool) -> Option<u16> {
            self.frame(vec![Event::PointerButton {
                pos: self.mouse,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }])
        }
        fn zoom(&self) -> u16 {
            (self.ctx.zoom_factor() * 100.).round() as u16
        }
    }

    #[test]
    fn interface_follows_the_drag_and_the_scale_is_kept_on_release() {
        let mut screen = Screen::new(1.);
        // Middle of the rail: right after the number, on the left.
        screen.move_to(110.);
        assert_eq!(screen.button(true), None);
        let rail = screen.scale.drag.as_ref().expect("rail").rail;
        for target in [150_u16, 200, 90, 75, 160] {
            let x = remap(f32::from(target), 75.0..=200.0, rail.min..=rail.max);
            assert_eq!(screen.move_to(x), None);
            // The scale stays put while the pointer does.
            for _ in 0..4 {
                assert_eq!(screen.frame(vec![]), None);
                assert_eq!(screen.zoom(), target);
            }
            assert_eq!(screen.scale.drag.as_ref().unwrap().rail, rail);
        }
        assert_eq!(screen.button(false), Some(160));
        assert_eq!(screen.frame(vec![]), None);
        assert_eq!(screen.zoom(), 160);
        // A scale set by the command line or egui itself is only displayed.
        screen.ctx.set_zoom_factor(2.5);
        for _ in 0..3 {
            assert_eq!(screen.frame(vec![]), None);
        }
    }

    #[test]
    fn buttons_step_and_restore_the_scale() {
        for (from, right, expected) in [
            (100_u16, 12., 105),
            (112, 12., 115),
            (112, 42., 110),
            (155, 80., 100),
        ] {
            let mut screen = Screen::new(f32::from(from) / 100.);
            let x = (screen.scale.width() - 8. - right) * screen.ctx.zoom_factor();
            screen.move_to(x);
            assert_eq!(screen.button(true), None);
            assert_eq!(screen.button(false), Some(expected));
        }
    }

    #[test]
    fn a_still_pointer_keeps_its_place_when_the_scale_changes() {
        let mut screen = Screen::new(1.);
        screen.move_to(600.);
        for zoom in [1.5, 0.75, 2.] {
            screen.scale.set(&screen.ctx, zoom);
            screen.frame(vec![]);
            screen.button(true);
            screen.button(false);
            let pos = screen.ctx.input(|i| i.pointer.latest_pos()).unwrap();
            assert!((pos.x * zoom - 600.).abs() < 0.01, "{zoom} · {pos}");
        }
    }
}
