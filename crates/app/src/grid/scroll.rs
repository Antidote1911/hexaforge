use super::{SCROLL, colors};
use crate::interface::tr;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Scrolling {
    pub middle: bool,
    animated: bool,
    lines: u8,
    horizontal: u16,
    speed: u16,
}
impl Default for Scrolling {
    fn default() -> Self {
        Self {
            middle: true,
            animated: true,
            lines: 3,
            horizontal: 100,
            speed: 100,
        }
    }
}
impl Scrolling {
    pub fn normalize(&mut self) {
        self.lines = self.lines.clamp(1, 24);
        self.horizontal = self.horizontal.min(400);
        self.speed = self.speed.clamp(10, 400);
    }
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(315.);
        ui.checkbox(&mut self.animated, tr("Animer le défilement à la molette"));
        ui.add(crate::theme::slider(
            Slider::new(&mut self.lines, 1..=24).text(tr("Lignes par pas")),
        ));
        ui.add(crate::theme::slider(Slider::new(&mut self.horizontal,0..=400).suffix(" %").text("Horizontal")))
          .on_hover_text(tr("Maj + molette, pavé tactile et défilement automatique. 0 désactive ces mouvements horizontaux."));
        ui.separator();
        ui.checkbox(
            &mut self.middle,
            tr("Défilement automatique au clic central"),
        );
        ui.add_enabled(
            self.middle,
            crate::theme::slider(
                Slider::new(&mut self.speed, 10..=400)
                    .suffix(" %")
                    .text(tr("Vitesse")),
            ),
        );
        ui.label(crate::theme::small(tr("Éloignez le pointeur du repère pour accélérer. Un clic ou une touche arrête le mouvement.")));
        #[cfg(target_os = "linux")]
        ui.label(crate::theme::small(tr(
            "La sélection primaire a priorité si elle est activée dans le presse-papiers.",
        )));
    }
    fn wheel(self, events: &[Event], rows: u64, stride: f32) -> Vec2 {
        let mut total = Vec2::ZERO;
        for event in events {
            if let Event::MouseWheel {
                delta,
                unit,
                modifiers,
                ..
            } = event
                && !(modifiers.command || modifiers.ctrl)
            {
                let v = if modifiers.shift {
                    vec2(delta.x + delta.y, 0.)
                } else {
                    *delta
                };
                total += v * match unit {
                    MouseWheelUnit::Point => self.lines as f32 / 3.,
                    MouseWheelUnit::Line => stride * self.lines as f32,
                    MouseWheelUnit::Page => stride * rows as f32,
                };
            }
        }
        total
    }
}

#[derive(Default, Clone)]
pub struct Vertical {
    delta: f64,
    grab: Option<f32>,
    pending: Vec2,
    origin: Option<Pos2>,
    previous_frame: Option<u64>,
}

#[derive(Default)]
pub struct Motion {
    x: f32,
    origin: Option<Pos2>,
}
impl Motion {
    pub fn area(&self, animation: Scrolling) -> ScrollArea {
        ScrollArea::horizontal()
            .scroll_source(eframe::egui::containers::scroll_area::ScrollSource {
                mouse_wheel: false,
                ..Default::default()
            })
            .animated(animation.animated)
            .auto_shrink(false)
    }
    pub fn apply(&self, ui: &Ui) {
        if self.x != 0. {
            ui.scroll_with_delta_animation(vec2(self.x, 0.), style::ScrollAnimation::none());
        }
    }
    pub fn marker(&self, ui: &Ui, clip: Rect) {
        let Some(center) = self.origin else { return };
        let p = ui.painter_at(clip);
        p.circle(center, 15., colors().surface, (1.5, colors().accent));
        p.circle_filled(center, 2., colors().accent);
        for d in [Vec2::UP, Vec2::DOWN, Vec2::LEFT, Vec2::RIGHT] {
            let side = d.rot90() * 3.;
            p.line(
                vec![
                    center + d * 7. - side,
                    center + d * 10.,
                    center + d * 7. + side,
                ],
                (1.5, colors().accent),
            );
        }
    }
}
fn velocity(distance: f32) -> f32 {
    let displacement = (distance.abs() - 10.).max(0.);
    distance.signum() * (displacement * 0.075 + displacement.powi(2) * 0.0015).min(1000.)
}
impl Vertical {
    pub fn stop_auto(&mut self) -> bool {
        self.origin.take().is_some()
    }
    fn advance(&mut self, top: &mut u64, limit: u64, lines: f64) {
        self.delta += lines;
        let rounded = self.delta.round();
        let step = if (self.delta - rounded).abs() < 0.0001 {
            rounded
        } else {
            self.delta.trunc()
        };
        self.delta -= step;
        *top = top.saturating_add_signed(step as i64).min(limit);
        if (*top == 0 && self.delta < 0.) || (*top == limit && self.delta > 0.) {
            self.delta = 0.;
        }
    }
    fn smooth(&mut self, delta: Vec2, dt: f32, animated: bool) -> Vec2 {
        self.pending += delta;
        let step = if !animated || self.pending.length_sq() < 0.04 {
            self.pending
        } else {
            self.pending * (1. - (-24. * dt).exp())
        };
        self.pending -= step;
        step
    }
    pub fn vertical(
        &mut self,
        ui: &mut Ui,
        options: Scrolling,
        bar: Rect,
        (rows, stride): (u64, f32),
        limit: u64,
        top: &mut u64,
    ) -> Motion {
        let rect = ui.available_rect_before_wrap();
        let frame = ui.ctx().cumulative_frame_nr();
        if self.previous_frame.is_some_and(|f| frame > f + 1) || !ui.is_enabled() {
            self.origin = None;
            self.pending = Vec2::ZERO;
            self.delta = 0.;
        }
        self.previous_frame = Some(frame);
        let hover = ui.is_enabled() && ui.rect_contains_pointer(rect);
        let (dt, pos, stop, click, wheel) = ui.input(|i| {
            let stop = i.pointer.any_pressed()
                || i.events
                    .iter()
                    .any(|e| matches!(e, Event::Key { pressed: true, .. }))
                || !i.focused;
            (
                i.stable_dt.clamp(0.001, 0.06),
                i.pointer.hover_pos(),
                stop,
                i.pointer.button_pressed(PointerButton::Middle),
                if hover {
                    options.wheel(&i.events, rows, stride)
                } else {
                    Vec2::ZERO
                },
            )
        });
        if !options.middle || !ui.is_enabled() {
            self.origin = None;
        } else if self.origin.is_some() {
            if stop || wheel != Vec2::ZERO || pos.is_none() {
                self.origin = None;
            }
        } else if click
            && hover
            && let Some(p) = pos
            && p.x < bar.left()
            && p.y >= bar.top()
        {
            self.origin = Some(p);
            self.pending = Vec2::ZERO;
        }
        let mut delta = self.smooth(wheel, dt, options.animated);
        if let (Some(anchor), Some(pointer)) = (self.origin, pos) {
            let d = pointer - anchor;
            delta -=
                vec2(velocity(d.x), velocity(d.y)) * dt * stride * (options.speed as f32 / 100.);
        }
        if self.pending != Vec2::ZERO || self.origin.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(12));
        }
        self.advance(top, limit, -f64::from(delta.y) / f64::from(stride));
        let grab = &mut self.grab;
        if limit > 0 && bar.height() > 40. {
            let response = ui.interact(bar, ui.scope_id().with("bar"), Sense::click_and_drag());
            let size = (bar.height() * rows as f32 / (limit + rows) as f32).max(28.);
            let track = bar.height() - size;
            let y = bar.top() + ((*top as f64 / limit as f64) * track as f64) as f32;
            if let Some(pos) = response.interact_pointer_pos() {
                let grab = *grab.get_or_insert_with(|| {
                    if (y..=y + size).contains(&pos.y) {
                        pos.y - y
                    } else {
                        size / 2.
                    }
                });
                let t = ((pos.y - bar.top() - grab) / track).clamp(0., 1.);
                *top = ((t as f64 * limit as f64).round() as u64).min(limit);
            }
            if !response.is_pointer_button_down_on() {
                *grab = None;
            }
            let thumb = Rect::from_min_size(pos2(bar.left() + 3., y), vec2(SCROLL - 6., size));
            ui.painter().rect_filled(
                thumb,
                4.,
                if response.hovered() || response.dragged() {
                    colors().muted
                } else {
                    colors().border.lerp_to_gamma(colors().muted, 0.2)
                },
            );
        }

        Motion {
            x: delta.x * (options.horizontal as f32 / 100.),
            origin: self.origin,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_and_page_wheel_preserve_axes_and_ctrl_does_not_scroll() {
        let options = Scrolling::default();
        let event = |unit, modifiers| Event::MouseWheel {
            unit,
            delta: vec2(0., -1.),
            modifiers,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
        };
        let read = |unit, modifiers| options.wheel(&[event(unit, modifiers)], 15, 20.);
        assert_eq!(read(MouseWheelUnit::Line, Modifiers::NONE), vec2(0., -60.));
        assert_eq!(read(MouseWheelUnit::Line, Modifiers::SHIFT), vec2(-60., 0.));
        assert_eq!(read(MouseWheelUnit::Page, Modifiers::NONE), vec2(0., -300.));
        assert_eq!(read(MouseWheelUnit::Line, Modifiers::CTRL), Vec2::ZERO);
    }

    #[test]
    fn animation_keeps_whole_lines_above_the_floating_point_precision_limit() {
        for animated in [false, true] {
            let start = (1u64 << 55) + 19;
            let mut top = start;
            let mut state = Vertical::default();
            for frame in 0..100 {
                let v = state.smooth(
                    if frame == 0 {
                        vec2(0., -69.)
                    } else {
                        Vec2::ZERO
                    },
                    1. / 60.,
                    animated,
                );
                state.advance(&mut top, u64::MAX, -f64::from(v.y) / 23.);
            }
            assert_eq!(top, start + 3);
            state.advance(&mut top, start + 8, 200.);
            assert_eq!(top, start + 8);
            state.advance(&mut top, start + 8, -1.);
            assert_eq!(top, start + 7);
        }
    }

    #[test]
    fn center_stops_and_panning_speed_is_symmetric_and_bounded() {
        assert_eq!(velocity(9.), 0.);
        assert_eq!(velocity(-63.), -velocity(63.));
        assert!(velocity(100.) > velocity(40.));
        assert_eq!(velocity(10000.), 1000.);
    }
}
