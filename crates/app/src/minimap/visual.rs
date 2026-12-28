use super::{Geometry, Job, Map, Mode, Settings, Tab, TabId, options::Palette, raster};
use crate::interface::say;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use hexaforge_core::Snapshot;
use std::time::Duration;

const TILE: u64 = 128;
struct Tile {
    row: u64,
    task: Option<Job<ColorImage>>,
    texture: Option<TextureHandle>,
    error: Option<String>,
}
pub struct Visual {
    visible: bool,
    detached: Option<crate::secondary::Placement>,
    opening: bool,
    settings: Settings,
    source: Option<(TabId, Snapshot, bool, Settings)>,
    tiles: Vec<Tile>,
    top: u64,
    fraction: f64,
    speed: f64,
    play: bool,
    wheel: f32,
    follow: bool,
    last_position: Option<u64>,
}
impl Default for Visual {
    fn default() -> Self {
        Self {
            visible: false,
            detached: None,
            opening: true,
            settings: Settings {
                columns: 96,
                ..Default::default()
            },
            source: None,
            tiles: Vec::new(),
            top: 0,
            fraction: 0.,
            speed: 12.,
            play: false,
            wheel: 0.,
            follow: true,
            last_position: None,
        }
    }
}
fn address(top: u64, row: u64, line: u64, column: u64, unit: u64) -> u64 {
    top.saturating_add(row)
        .saturating_mul(line)
        .saturating_add(column.saturating_mul(unit))
}
impl Visual {
    pub fn toggle(&mut self) {
        self.visible = !self.visible;
        if !self.visible {
            self.stop();
        }
    }
    fn stop(&mut self) {
        self.opening = true;
        self.play = false;
        self.source = None;
        self.tiles.clear();
        self.last_position = None;
    }
    /// Open with one shade per value, which reveals drawings.
    pub(crate) fn demonstrate(&mut self) {
        self.visible = true;
        self.settings.mode = Mode::Value;
    }
    pub fn show(&mut self, ctx: &Context, enabled: bool, t: &mut Tab) {
        if !self.visible {
            return;
        }
        if std::mem::take(&mut self.opening) {
            self.detached = crate::secondary::initial_tool(ctx, vec2(570., 590.));
        }
        let mut open = true;
        if let Some(placement) = self.detached.filter(|_| !ctx.embed_viewports()) {
            let builder = ViewportBuilder::default()
                .with_title(say!("Visualisation — {}" => "Visualization — {}", t.title()))
                .with_inner_size([570., 590.])
                .with_min_inner_size([330., 250.]);
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("visualize-view"),
                placement.apply(builder),
                |root, _| {
                    if root.input(|i| i.viewport().close_requested()) {
                        open = false;
                        return;
                    }
                    if !enabled {
                        root.disable();
                    }
                    CentralPanel::default().show(root, |ui| {
                        self.draw(ui, t);
                    });
                },
            );
        } else {
            let window = Window::new(tr("Visualisation des octets"))
                .id(Id::unique("visualize-window"))
                .default_pos(if crate::secondary::held(ctx) {
                    ctx.content_rect().min + vec2(14., 96.)
                } else {
                    ctx.content_rect().center() - vec2(260., 242.)
                })
                .default_size(if crate::secondary::held(ctx) {
                    // Tall enough for the whole example.
                    vec2(400., (ctx.content_rect().height() - 150.).min(690.))
                } else {
                    vec2(520., 486.)
                })
                .min_size(vec2(320., 220.))
                .open(&mut open)
                .enabled(enabled);
            if let Some(shown) = window.show(ctx, |ui| self.draw(ui, t)) {
                crate::learning::mark(ctx, crate::learning::Spot::Window, shown.response.rect);
            }
        }
        self.visible = open;
        if !open {
            self.stop();
        }
    }

    fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let s = &mut self.settings;
            let button = ui
                .button(s.mode.label())
                .on_hover_text(tr("Rendu et couleurs indépendants de la mini-carte"));
            Popup::menu(&button)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    ui.set_width(314.);
                    s.mode.picker(ui, tr("Données"));
                    if s.mode.aggregate() || s.mode == Mode::Value {
                        s.palette.picker(ui, "Palette");
                        if s.palette == Palette::Gradient {
                            ui.horizontal(|ui| {
                                ui.color_edit_button_srgb(&mut s.low);
                                ui.color_edit_button_srgb(&mut s.high);
                            });
                        }
                    }
                    ui.add(slider(
                        Slider::new(&mut s.contrast, -100..=100).text(tr("Contraste")),
                    ));
                    ui.add(slider(
                        Slider::new(&mut s.brightness, -100..=100).text(tr("Luminosité")),
                    ));
                    ui.checkbox(&mut s.marks, tr("Signets et résultats"));
                });
            ui.label(tr("Colonnes"));
            ui.add(DragValue::new(&mut s.columns).range(1..=128));
            if ui
                .checkbox(&mut self.follow, tr("Suivre le curseur"))
                .changed()
            {
                self.last_position = None;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.play, tr("Défilement"));
            ui.add(slider(
                Slider::new(&mut self.speed, -180.0..=180.0)
                    .suffix(tr(" lignes/s"))
                    .step_by(0.5),
            ))
            .on_hover_text(tr("Vitesse négative pour remonter"));
            if ui.small_button(tr("Début")).clicked() {
                self.top = 0;
                self.play = false;
                self.fraction = 0.;
            }
            if ui.small_button(tr("Fin")).clicked() {
                self.top = u64::MAX;
                self.play = false;
                self.fraction = 0.;
            }
        });
    }

    fn advance(&mut self, limit: u64, dt: f64) {
        self.fraction += self.speed * dt.clamp(0., 0.1);
        let rows = self.fraction.trunc() as i64;
        self.fraction -= rows as f64;
        self.top = self.top.saturating_add_signed(rows).min(limit);
        if (self.speed < 0. && self.top == 0) || (self.speed > 0. && self.top == limit) {
            self.play = false;
            self.fraction = 0.;
        }
    }
    fn draw(&mut self, ui: &mut Ui, t: &mut Tab) {
        self.controls(ui);
        let settings = self.settings;
        let len = t.doc.len();
        if len == 0 {
            ui.label(tr("Document vide"));
            return;
        }
        let unit = settings.mode.unit();
        let columns = u64::from(settings.columns);
        let line = unit * columns;
        let total = len.div_ceil(line);
        let response = ui.allocate_response(
            vec2(ui.available_width(), (ui.available_height() - 25.).max(80.)),
            Sense::click_and_drag(),
        );
        let area = response.rect;
        let cell = (area.width() / columns as f32).clamp(1.0, 28.);
        let rows = ((area.height() / cell).floor() as u64).clamp(1, 768);
        let limit = total.saturating_sub(rows);
        let changed = self.source.as_ref().is_none_or(|(id, data, big, s)| {
            *id != t.id || !data.same_root(t.doc.snapshot()) || *big != t.big || settings != *s
        });
        if changed {
            if self.source.as_ref().is_none_or(|(id, _, _, _)| *id != t.id) {
                self.top = 0;
                self.last_position = None;
                self.play = false;
            } else if let Some((_, _, _, old)) = &self.source {
                self.top = self
                    .top
                    .saturating_mul(u64::from(old.columns) * old.mode.unit())
                    / line;
            }
            self.tiles.clear();
            self.source = Some((t.id, t.doc.snapshot().clone(), t.big, settings));
        }
        let pos = t.cursor.pos.min(len - 1);
        if self.follow && self.last_position != Some(pos) {
            self.top = (pos / line).saturating_sub(rows / 2);
            self.play = false;
        }
        self.last_position = Some(pos);
        self.top = self.top.min(limit);
        if response.hovered() {
            self.wheel += ui.input(|i| i.smooth_scroll_delta.y);
            let steps = (self.wheel / 14.).trunc() as i64;
            if steps != 0 {
                self.wheel -= steps as f32 * 14.;
                self.top = self.top.saturating_add_signed(-steps).min(limit);
                self.play = false;
            }
        }
        if self.play && ui.is_enabled() && self.speed != 0. {
            self.advance(limit, ui.input(|i| i.stable_dt) as f64);
            ui.ctx().request_repaint_after(Duration::from_millis(16));
        }
        let bottom = self.top.saturating_add(rows).min(total);
        let first_tile = self.top / TILE;
        let last_tile = (bottom - 1) / TILE;
        self.tiles.retain(|tile| {
            tile.row >= first_tile.saturating_sub(1) && tile.row <= last_tile.saturating_add(1)
        });
        let p = ui.painter_at(area);
        p.rect_filled(area, 2., colors().background);
        let mut loading = false;
        for row in first_tile..=last_tile {
            let tile = if let Some(tile) = self.tiles.iter_mut().find(|tile| tile.row == row) {
                tile
            } else {
                let start = row * TILE * line;
                let geometry = Geometry {
                    span: start..start.saturating_add(TILE * line).min(len),
                    step: unit,
                    columns: columns as usize,
                    rows: TILE as usize,
                };
                let source = t.doc.snapshot().clone();
                let big = t.big;
                let task = Job::spawn(move |progress| {
                    raster::render(&source, &geometry, settings, big, progress)
                });
                self.tiles.push(Tile {
                    row,
                    task: Some(task),
                    texture: None,
                    error: None,
                });
                self.tiles.last_mut().unwrap()
            };
            if let Some(result) = Job::poll(&mut tile.task) {
                match result {
                    Ok(image) => {
                        tile.texture = Some(ui.ctx().load_texture(
                            "visual-tile",
                            image,
                            TextureOptions::NEAREST,
                        ))
                    }
                    Err(e) => tile.error = Some(e.to_string()),
                }
            }
            loading |= tile.task.is_some();
            if let Some(texture) = &tile.texture {
                let y = area.top() + (i128::from(row * TILE) - i128::from(self.top)) as f32 * cell;
                let dst = Rect::from_min_size(
                    pos2(area.left(), y),
                    vec2(area.width(), TILE as f32 * cell),
                );
                p.image(
                    texture.id(),
                    dst,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
            }
        }
        if loading {
            ui.ctx().request_repaint_after(Duration::from_millis(24));
        }
        let from = self.top * line;
        let to = bottom.saturating_mul(line).min(len);
        let screen = Rect::from_min_size(
            area.min,
            vec2(area.width(), (bottom - self.top) as f32 * cell),
        );
        if settings.marks || settings.mode == Mode::Marks {
            let g = Geometry {
                span: from..to,
                step: unit,
                columns: columns as usize,
                rows: (bottom - self.top) as usize,
            };
            Map::highlights(t, &p, screen, &g, settings.mode == Mode::Marks);
        }
        if (from..to).contains(&pos) {
            let x = (pos - from) % line / unit;
            let y = (pos - from) / line;
            let w = area.width() / columns as f32;
            let rect = Rect::from_min_size(
                area.min + vec2(x as f32 * w, y as f32 * cell),
                vec2(w, cell),
            )
            .expand(1.5);
            p.rect_stroke(rect, 0., (1.7, Color32::WHITE), StrokeKind::Inside);
        }
        let target = |pt: Pos2| {
            let x = ((pt.x - screen.left()) / screen.width() * columns as f32) as u64;
            let y = ((pt.y - screen.top()) / cell) as u64;
            address(self.top, y, line, x.min(columns - 1), unit)
        };
        if let Some(pt) = response.interact_pointer_pos()
            && screen.contains(pt)
            && (response.clicked() || response.dragged())
        {
            let at = target(pt);
            if at < to {
                t.clear_columns();
                t.cursor.select(at..at.saturating_add(unit).min(len));
                t.reason = Some(tr("Visualisation"));
                self.last_position = Some(at);
                self.play = false;
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
        }
        if let Some(pt) = response.hover_pos()
            && screen.contains(pt)
            && target(pt) < to
        {
            response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!("0x{:08X}", t.base.display(target(pt))));
        }
        if let Some(e) = self.tiles.iter().find_map(|t| t.error.as_deref()) {
            ui.colored_label(colors().warning, e);
        } else {
            ui.label(mono(
                say!(
                    "0x{:08X} → 0x{:08X}   ·   {line} o / ligne" => "0x{:08X} → 0x{:08X}   ·   {line} B / row",
                    t.base.display(from),
                    t.base.display(to - 1)
                ),
                colors().accent,
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scroll_preserves_fractional_motion_both_ways_and_stops_at_bounds() {
        let mut v = Visual {
            play: true,
            speed: 5.0,
            ..Default::default()
        };
        v.advance(120, 0.1);
        assert_eq!(v.top, 0);
        v.advance(120, 0.1);
        assert_eq!(v.top, 1);
        v.speed = -12.;
        v.advance(120, 0.1);
        assert_eq!(v.top, 0);
        assert!(!v.play);
        v.top = 119;
        v.speed = 180.;
        v.play = true;
        v.advance(120, 0.1);
        assert_eq!(v.top, 120);
        assert!(!v.play);
    }
    #[test]
    fn pixel_addresses_are_exact_for_large_sources_and_packed_colors() {
        assert_eq!(
            address(1 << 32, 3, 384, 4, 4),
            (1u64 << 32) * 384 + 3 * 384 + 16
        );
        assert_eq!(address(0, 1, 92, 3, 2), 98);
        assert_eq!(address(u64::MAX, 1, 4, 2, 2), u64::MAX);
    }
}
