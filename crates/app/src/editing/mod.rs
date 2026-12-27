mod bars;
mod ime;
mod settings;
#[cfg(test)]
mod tests;

use crate::{Tab, theme::*};
pub(crate) use bars::BarTimer;
use eframe::egui::*;
pub(crate) use ime::Composition;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
#[serde(rename_all = "snake_case")]
enum Shape {
    #[default]
    Auto,
    Thin,
    Line,
    Bold,
    Thick,
    Underline,
    Block,
    Outline,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default, Debug)]
#[serde(rename_all = "snake_case")]
enum Animation {
    #[default]
    Steady,
    Blink,
    Fade,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
struct Style {
    shape: Shape,
    animation: Animation,
    period_ms: u16,
}

impl Default for Style {
    fn default() -> Self {
        Self {
            shape: Shape::Auto,
            animation: Animation::Steady,
            period_ms: 1000,
        }
    }
}

impl Style {
    fn phase(self, seconds: f64) -> (f32, Option<Duration>) {
        let period = f64::from(self.period_ms) / 1000.;
        let phase = (seconds.max(0.) / period).fract();
        match self.animation {
            Animation::Steady => (1., None),
            Animation::Blink => {
                let on = phase < 0.5;
                let next = if on { 0.5 } else { 1. };
                (
                    if on { 1. } else { 0. },
                    Some(Duration::from_secs_f64((next - phase) * period)),
                )
            }
            Animation::Fade => (
                (0.5 + 0.5 * (phase * std::f64::consts::TAU).cos()) as f32,
                Some(Duration::from_millis(32)),
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub(crate) struct Settings {
    insert: Style,
    overwrite: Style,
    height: u8,
    show_inactive: bool,
    pub spacing: [u8; 2],
    ime: bool,
    bottom: bool,
    auto_hide: bool,
    delay: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            insert: Style::default(),
            overwrite: Style::default(),
            height: 0,
            show_inactive: true,
            spacing: [4, 4],
            ime: false,
            bottom: false,
            auto_hide: false,
            delay: 10,
        }
    }
}

#[derive(Default)]
pub(crate) struct Blink {
    start: Option<f64>,
}

#[derive(Clone, Copy)]
struct Pen {
    shape: Shape,
    opacity: f32,
    height: f32,
}

impl Pen {
    fn new(ctx: &Context, style: Style, settings: Settings, elapsed: f64, block: bool) -> Self {
        let (opacity, repaint) = style.phase(elapsed);
        if let Some(after) = repaint {
            ctx.request_repaint_after(after);
        }
        let shape = match style.shape {
            Shape::Auto if block => Shape::Block,
            Shape::Auto => Shape::Line,
            other => other,
        };
        Self {
            shape,
            opacity,
            height: settings.height.into(),
        }
    }

    fn inactive(settings: Settings) -> Self {
        Self {
            shape: Shape::Outline,
            opacity: if settings.show_inactive { 0.8 } else { 0. },
            height: 0.,
        }
    }

    /// Returns true when the glyph needs a dark foreground over the block.
    fn paint(self, painter: &Painter, cell: Rect) -> bool {
        if self.opacity <= 0. {
            return false;
        }
        let color = colors().accent.gamma_multiply(self.opacity);
        let rect = cell.expand2(vec2(0., self.height));
        match self.shape {
            Shape::Block => {
                painter.rect_filled(rect, 0., color);
                return self.opacity > 0.55;
            }
            Shape::Outline => {
                painter.rect_stroke(rect.shrink(0.5), 1., (1.3, color), StrokeKind::Inside);
            }
            Shape::Underline => {
                painter.hline(rect.x_range(), rect.bottom() - 1., (2., color));
            }
            shape => {
                let width = match shape {
                    Shape::Thin => 1.,
                    Shape::Bold => 3.,
                    Shape::Thick => 4.,
                    _ => 2.,
                };
                painter.vline(
                    rect.left() + width * 0.5,
                    rect.shrink(2.).y_range(),
                    (width, color),
                );
            }
        }
        false
    }
}

/// One animation clock per view, shared by every row of a column selection.
pub(crate) struct Surface {
    pub response: Option<Response>,
    pub primary: Option<Rect>,
    pen: Pen,
    pub focused: bool,
    /// Byte width chosen by dragging the line between two columns.
    pub hex_step: Option<u16>,
}

impl Surface {
    pub fn new(
        ui: &Ui,
        settings: Settings,
        blink: &mut Blink,
        tab: &Tab,
        active: bool,
        highlight: bool,
    ) -> Self {
        let ctx = ui.ctx();
        let focused = active
            && ui.is_enabled()
            && ctx.input(|i| i.focused)
            && !ctx.egui_wants_keyboard_input()
            && !Popup::is_any_open(ctx);
        let pen = if focused {
            let now = ctx.time();
            if tab.cursor.reveal
                || ctx.input(|i| {
                    i.pointer.any_pressed()
                        || i.events.iter().any(|e| {
                            matches!(
                                e,
                                Event::Key { pressed: true, .. } | Event::Text(_) | Event::Ime(_)
                            )
                        })
                })
            {
                blink.start = Some(now);
            }
            let elapsed = now - *blink.start.get_or_insert(now);
            let style = if tab.cursor.insert {
                settings.insert
            } else {
                settings.overwrite
            };
            Pen::new(
                ctx,
                style,
                settings,
                elapsed,
                highlight && !tab.text.visible,
            )
        } else {
            blink.start = None;
            Pen::inactive(settings)
        };
        Self {
            hex_step: None,
            response: None,
            primary: None,
            pen,
            focused,
        }
    }

    pub fn paint(&mut self, painter: &Painter, cell: Rect, primary: bool) -> bool {
        if primary && painter.clip_rect().intersects(cell) {
            self.primary = Some(cell.intersect(painter.clip_rect()));
        }
        self.pen.paint(painter, cell)
    }

    pub fn underlined(&self) -> bool {
        self.pen.shape == Shape::Underline
    }

    pub fn shows_position(&self) -> bool {
        self.focused || self.pen.opacity > 0.
    }
}
