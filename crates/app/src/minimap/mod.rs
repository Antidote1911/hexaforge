mod visual;
pub use visual::Visual;
mod options;
mod raster;
use crate::interface::{say, tr};
use crate::{Tab, job::Job, theme::*, timeline::TabId};
use eframe::egui::*;
use options::Mode;
pub use options::Settings;
use raster::Geometry;
use std::{ops::Range, time::Duration};

#[derive(PartialEq, Eq)]
struct Key {
    tab: TabId,
    revision: u64,
    geometry: Geometry,
    big: bool,
    settings: Settings,
}
#[derive(Default)]
pub struct Map {
    text: crate::text_view::Overview,
    key: Option<Key>,
    sampled: Option<hexaforge_core::Snapshot>,
    work: Option<Job<ColorImage>>,
    texture: Option<TextureHandle>,
    error: Option<String>,
    wheel: f32,
    grab: Option<f32>,
    /// Width while its edge is dragged, saved on release.
    resizing: Option<u16>,
    /// Where the map was drawn and its largest width.
    area: Option<(Rect, f32)>,
}
fn zoom_span(len: u64, zoom: u16, focus: u64) -> Range<u64> {
    let size = len.div_ceil(zoom as u64);
    let at = focus.saturating_sub(size / 2).min(len - size);
    at..at + size
}
fn viewport(rect: Rect, g: &Geometry, range: Range<u64>) -> Option<Rect> {
    if range.end <= g.span.start || range.start >= g.span.end {
        return None;
    }
    let y = |i: usize| rect.top() + rect.height() * i as f32 / g.rows as f32;
    let a = y(g.row(range.start));
    let b = y(1 + g.row(range.end.min(g.span.end) - 1));
    let height = (b - a).max(4.).min(rect.height());
    Some(Rect::from_min_size(
        pos2(rect.left(), a.min(rect.bottom() - height)),
        vec2(rect.width(), height),
    ))
}
fn offset(rect: Rect, g: &Geometry, p: Pos2) -> u64 {
    let cell = |v: f32, n: usize| ((v.clamp(0., 1.) * n as f32) as usize).min(n - 1);
    let row = cell((p.y - rect.top()) / rect.height(), g.rows);
    let col = cell((p.x - rect.left()) / rect.width(), g.columns);
    g.at(row * g.columns + col)
        .min(g.span.end.saturating_sub(1))
}
/// Width that puts the free edge of `area` at `x`. `side` is 1 when the map is
/// on the left of the grid and -1 when it is on the right.
fn resized(area: Rect, x: f32, side: f32, most: f32) -> u16 {
    let fixed = if side > 0. { area.left() } else { area.right() };
    let (min, max) = (*Settings::WIDTHS.start(), *Settings::WIDTHS.end());
    ((x - fixed) * side)
        .clamp(f32::from(min), f32::from(max).min(most))
        .round() as u16
}
impl Map {
    pub fn panel(&mut self, ui: &mut Ui, t: &mut Tab, settings: &mut Settings) {
        if !settings.enabled {
            if self.key.is_some() || self.text.active() {
                *self = Self::default();
            }
            return;
        }
        let panel = if settings.left {
            Panel::left("mini-left")
        } else {
            Panel::right("mini-right")
        };
        let most = (ui.available_width() - 205.).max(56.);
        let width = f32::from(self.resizing.unwrap_or(settings.width)).min(most);
        let area = panel
            .exact_size(width)
            .resizable(false)
            .frame(Frame::new().fill(colors().panel).inner_margin(4.))
            .show(ui, |ui| {
                if t.text.visible {
                    self.texture = None;
                    self.work = None;
                    self.key = None;
                    self.sampled = None;
                    self.text.show(ui, t, settings);
                    return;
                }
                if self.text.active() {
                    self.text = Default::default();
                }
                let title = if width < 91. { "•••" } else { tr("Carte") };
                ui.horizontal(|ui| {
                    let button = ui.button(title).on_hover_text(tr("Configurer la mini-carte"));
                    Popup::menu(&button)
                        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                        .show(|ui| settings.menu(ui));
                    if width >= 98. {
                        ui.label(small(format!("×{}", settings.zoom)));
                    }
                });
                let (r, response) = ui.allocate_exact_size(
                    ui.available_size().max(vec2(1., 1.)),
                    Sense::click_and_drag(),
                );
                ui.painter().rect_filled(r, 2., colors().background);
                if t.doc.is_empty() || r.height() < 10. {
                    return;
                }
                if response.hovered() {
                    self.wheel += ui.input(|i| i.smooth_scroll_delta.y);
                    if self.wheel.abs() > 32. {
                        settings.zoom = if self.wheel > 0. {
                            (settings.zoom * 2).min(4096)
                        } else {
                            (settings.zoom / 2).max(1)
                        };
                        self.wheel = 0.;
                    }
                }
                let len = t.doc.len();
                let focus = t.cursor.pos.min(len - 1);
                let span = self
                    .key
                    .as_ref()
                    .filter(|old| {
                        old.tab == t.id
                            && old.settings.zoom == settings.zoom
                            && old.geometry.span.contains(&focus)
                            && old.geometry.span.end <= len
                            && old.geometry.span.end - old.geometry.span.start
                                == len.div_ceil(settings.zoom as u64)
                    })
                    .map_or_else(
                        || zoom_span(len, settings.zoom, focus),
                        |k| k.geometry.span.clone(),
                    );
                let g = Geometry::new(span, r.height() as usize, *settings);
                let key = Key {
                    tab: t.id,
                    revision: t.doc.revision(),
                    geometry: g.clone(),
                    big: t.big,
                    // The image is stretched, so its width does not matter.
                    settings: Settings {
                        width: 0,
                        ..*settings
                    },
                };
                if self.key.as_ref() != Some(&key)
                    || !self
                        .sampled
                        .as_ref()
                        .is_some_and(|s| s.same_root(t.doc.snapshot()))
                {
                    let source = t.doc.snapshot().clone();
                    self.sampled = Some(source.clone());
                    let geom = g.clone();
                    let s = *settings;
                    let big = t.big;
                    self.work = Some(Job::spawn(move |progress| {
                        raster::render(&source, &geom, s, big, progress)
                    }));
                    self.key = Some(key);
                    self.error = None;
                    self.texture = None;
                }
                if let Some(result) = Job::poll(&mut self.work) {
                    match result {
                        Ok(image) => {
                            self.texture = Some(ui.ctx().load_texture(
                                "mini-map",
                                image,
                                TextureOptions::NEAREST,
                            ))
                        }
                        Err(err) => self.error = Some(err.to_string()),
                    }
                }
                if self.work.is_some() {
                    ui.ctx().request_repaint_after(Duration::from_millis(16));
                }
                let p = ui.painter_at(r);
                if let Some(texture) = &self.texture {
                    p.image(
                        texture.id(),
                        r,
                        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                        Color32::WHITE,
                    );
                }
                if let Some(err) = &self.error {
                    p.text(
                        r.center(),
                        Align2::CENTER_CENTER,
                        "!",
                        FontId::proportional(17.),
                        colors().warning,
                    );
                    response.clone().on_hover_text(err);
                }
                if let Some(job) = &self.work {
                    let end = r.left() + r.width() * job.percent() as f32 / 100.;
                    p.hline(r.left()..=end, r.top() + 2., (2., colors().value));
                }
                if settings.marks || settings.mode == Mode::Marks {
                    Self::highlights(t, &p, r, &g, settings.mode == Mode::Marks);
                }
                if let Some(selection) = t.cursor.selection(len)
                    && let Some(s) = viewport(r, &g, selection)
                {
                    p.rect_filled(
                        Rect::from_min_max(s.left_top(), pos2(s.left() + 4., s.bottom())),
                        0.,
                        colors().accent,
                    );
                }
                let frame = viewport(r, &g, t.grid.visible(t.cursor.pos, len));
                if let Some(frame) = frame {
                    p.rect_filled(frame, 1., colors().veil(26));
                    p.rect_stroke(
                        frame,
                        1.,
                        Stroke::new(1.5, colors().text),
                        StrokeKind::Inside,
                    );
                }
                let y = r.top() + r.height() * (g.row(focus) as f32 + 0.5) / g.rows as f32;
                p.hline(r.x_range(), y, (1.5, colors().accent));
                let down = response.is_pointer_button_down_on();
                if !down {
                    self.grab = None;
                }
                if let Some(pos) = response.interact_pointer_pos()
                    && (down || response.clicked())
                {
                    let dy = if down {
                        *self.grab.get_or_insert_with(|| {
                            frame
                                .filter(|f| f.contains(pos))
                                .map_or(0., |f| pos.y - f.center().y)
                        })
                    } else {
                        0.
                    };
                    if response.dragged()
                        || response.clicked()
                        || frame.is_none_or(|f| !f.contains(pos))
                    {
                        let at = offset(r, &g, pos - vec2(0., dy));
                        t.cursor.go(at, false, len);
                        t.grid.center(at, len);
                        t.cursor.reveal = false;
                        t.reason = Some("Mini-carte");
                        ui.ctx().request_repaint();
                    }
                }
                if let Some(pos) = response.hover_pos() {
                    let at = offset(r, &g, pos);
                    response
                        .clone()
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .on_hover_ui_at_pointer(|ui| {
                            ui.strong(settings.mode.label());
                            ui.label(mono(
                                format!("0x{:08X}", t.base.display(at)),
                                colors().accent,
                            ));
                            if g.step > settings.mode.unit() {
                                ui.label(small(say!(
                                    "Échantillon · {} octets par point" => "Sample · {} bytes per point",
                                    g.step
                                )));
                            }
                            let label = t.book.tooltip(at, t.cursor.pos);
                            if !label.is_empty() {
                                ui.label(label);
                            }
                        });
                }
                Popup::context_menu(&response)
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| settings.menu(ui));
            })
            .response
            .rect;
        crate::learning::mark(ui.ctx(), crate::learning::Spot::Map, area);
        self.area = Some((area, most));
    }
    /// Edge shared with the grid. Dragging it resizes the map. Called once the
    /// grid is drawn, or its scroll bar would take the pointer.
    pub fn edge(&mut self, ui: &mut Ui, settings: &mut Settings) {
        let Some((area, most)) = self.area.take() else {
            return;
        };
        let x = if settings.left {
            area.right()
        } else {
            area.left()
        };
        let strip = Rect::from_x_y_ranges(x - 3.0..=x + 3.0, area.y_range());
        let response = ui
            .interact(strip, Id::unique("mini-edge"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        if response.double_clicked() {
            self.resizing = None;
            settings.width = Settings::default().width;
        } else if response.dragged()
            && let Some(p) = response.interact_pointer_pos()
        {
            let side = if settings.left { 1. } else { -1. };
            self.resizing = Some(resized(area, p.x, side, most));
            ui.ctx().request_repaint();
        } else if let Some(width) = self.resizing.take() {
            settings.width = width;
            ui.ctx().request_repaint();
        }
        if response.hovered() || response.dragged() {
            ui.painter().vline(x, area.y_range(), (2., colors().accent));
        }
    }
    fn highlights(t: &Tab, p: &Painter, r: Rect, g: &Geometry, full: bool) {
        if !t.search.hits.is_empty() {
            for row in 0..g.rows {
                let start = g.at(row * g.columns);
                let end = g.at((row + 1) * g.columns);
                if let Some((_, at)) = t.search.hits.predecessor(end.saturating_sub(1))
                    && at.saturating_add(t.search.width) > start
                {
                    let y = r.top() + (row as f32 + 0.5) * r.height() / g.rows as f32;
                    let width = if full { r.width() } else { 7. };
                    p.hline(
                        r.right() - width..=r.right(),
                        y,
                        ((r.height() / g.rows as f32).max(1.5), colors().warning),
                    );
                }
            }
        }
        for (span, color) in t.book.swatches(t.cursor.pos) {
            if let Some(mark) = viewport(r, g, span) {
                let width = if full { r.width() } else { 8. };
                p.rect_filled(
                    Rect::from_min_size(mark.left_top(), vec2(width, mark.height())),
                    0.,
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_at_the_end_of_an_address_space() {
        let r = Rect::from_min_size(pos2(7., 10.), vec2(80., 660.));
        for len in [1, 11, 1025, 5 << 30, u64::MAX] {
            for zoom in [1, 4, 1024, 4096] {
                let span = zoom_span(len, zoom, len - 1);
                let g = Geometry::new(span.clone(), 660, Settings::default());
                assert!(span.contains(&(len - 1)));
                assert_eq!(offset(r, &g, r.left_top()), span.start);
                assert!(offset(r, &g, r.right_bottom()) < len);
                assert!(g.row(len - 1) < g.rows);
                let frame = viewport(r, &g, len - 1..len).unwrap();
                assert!(frame.top() >= r.top() && frame.bottom() <= r.bottom() + 0.001);
                assert_eq!(g.at(g.columns * g.rows), len);
            }
        }
    }
    #[test]
    fn edge_follows_the_pointer_within_its_limits() {
        let area = Rect::from_min_max(pos2(700., 0.), pos2(805., 400.));
        assert_eq!(resized(area, 600., -1., 900.), 205);
        assert_eq!(resized(area, 800., -1., 900.), 56);
        assert_eq!(resized(area, 0., -1., 900.), 600);
        assert_eq!(resized(area, 0., -1., 320.), 320);
        assert_eq!(resized(area, 850., 1., 900.), 150);
    }
    #[test]
    fn exact_cell_hit_and_zoom_anchor() {
        let g = Geometry::new(
            40..56,
            20,
            Settings {
                columns: 4,
                ..Default::default()
            },
        );
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(40., 40.));
        assert_eq!(offset(rect, &g, pos2(15., 25.)), 49);
        assert_eq!(viewport(rect, &g, 48..52).unwrap().height(), 10.);
        assert!(viewport(rect, &g, 0..40).is_none());
        assert_eq!(zoom_span(100, 4, 32), 20..45);
        assert_eq!(zoom_span(100, 4, 99), 75..100);
    }
}
