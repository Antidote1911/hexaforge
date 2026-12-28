mod data;
mod render;

use super::*;
use crate::interface::tr;
use data::{Geometry, Input};
use render::{Frame, View};
use std::sync::Arc;

fn siblings<'a>(parent: &'a Field, path: &str) -> Option<&'a [Field]> {
    if parent.children.iter().any(|f| f.path == path) {
        return Some(&parent.children);
    }
    parent
        .children
        .iter()
        .filter(|f| !f.children.is_empty())
        .find_map(|f| siblings(f, path))
}

struct Bindings {
    positions: Input,
    choices: Vec<Input>,
    slots: [Option<usize>; 5],
    index_size: u8,
}

impl Bindings {
    fn new(root: &Field, path: &str, range: Range<u64>) -> Self {
        let group = siblings(root, path).unwrap_or(&root.children);
        let positions = group
            .iter()
            .find(|f| f.path == path)
            .map(Input::from_field)
            .unwrap_or(Input {
                name: path.to_owned(),
                range,
                big: root.big,
                kind: None,
            });
        let choices = group
            .iter()
            .filter(|f| {
                f.path != path && !f.scattered && !f.range.is_empty() && !f.name.starts_with('[')
            })
            .take(512)
            .map(Input::from_field)
            .collect::<Vec<_>>();
        let find = |names: &[&str]| {
            choices
                .iter()
                .position(|f| names.iter().any(|name| f.name.eq_ignore_ascii_case(name)))
        };
        let slots = [
            find(&["indices", "indexes", "triangles"]),
            find(&["normals", "normales"]),
            find(&["couleurs", "colors", "colours"]),
            find(&["uv", "texcoords"]),
            find(&["texture", "texture_png"]),
        ];
        let mut b = Self {
            positions,
            choices,
            slots,
            index_size: 2,
        };
        b.infer_indices();
        b
    }
    fn infer_indices(&mut self) {
        if let Some(hexaforge_editor::inspector::Kind::Uint(n @ (1 | 2 | 4))) =
            self.slots[0].and_then(|i| self.choices[i].kind)
        {
            self.index_size = n as u8;
        }
    }
    fn layout(&self) -> data::Layout {
        let [indices, normals, colors, uv, texture] =
            self.slots.map(|slot| slot.map(|i| self.choices[i].clone()));
        data::Layout {
            positions: self.positions.clone(),
            indices,
            index_size: self.index_size,
            normals,
            colors,
            uv,
            texture,
        }
    }

    fn form(&mut self, ui: &mut Ui) {
        ui.label(small(tr(
            "Associez les tableaux du même groupe. Les attributs facultatifs peuvent rester vides.",
        )));
        let old = self.slots[0];
        Grid::new("mesh-input")
            .striped(true)
            .spacing([16., 6.])
            .show(ui, |ui| {
                ui.label(tr("Sommets XYZ"));
                ui.add_sized(
                    [220., 24.],
                    Label::new(mono(&self.positions.name, colors().value))
                        .truncate()
                        .halign(Align::Min),
                );
                ui.label(small(format!(
                    "Float32 × 3   ·   {} {}",
                    self.positions.len(),
                    tr("octets")
                )));
                ui.end_row();
                for (i, (name, format)) in [
                    ("Indices", ""),
                    (tr("Normales"), "Float32 × 3"),
                    (tr("Couleurs"), "RGB8 / RGBA8"),
                    (tr("Coordonnées UV"), "Float32 × 2"),
                    ("Texture", "PNG · JPEG · GIF · WebP · BMP"),
                ]
                .into_iter()
                .enumerate()
                {
                    ui.label(tr(name));
                    let slot = &mut self.slots[i];
                    let label = slot.map(|j| self.choices[j].name.as_str()).unwrap_or("—");
                    ComboBox::from_id_salt(("mesh-attr", i))
                        .width(220.)
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(slot, None, "—");
                            for (j, f) in self.choices.iter().enumerate() {
                                ui.selectable_value(
                                    slot,
                                    Some(j),
                                    format!("{}  ·  {} {}", f.name, f.len(), tr("octets")),
                                );
                            }
                        });
                    if i == 0 {
                        if self.slots[0] != old {
                            self.infer_indices();
                        }
                        ui.add_enabled_ui(self.slots[0].is_some(), |ui| {
                            ui.horizontal(|ui| {
                                for n in [1, 2, 4] {
                                    ui.selectable_value(
                                        &mut self.index_size,
                                        n,
                                        format!("UInt{}", 8 * n),
                                    );
                                }
                            })
                        });
                    } else {
                        ui.label(small(format));
                    }
                    ui.end_row();
                }
            });
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Request {
    view: View,
    size: [usize; 2],
}

struct Canvas {
    texture: TextureHandle,
    ids: Vec<u32>,
    size: [usize; 2],
    marker: Option<Vec2>,
}

fn locate(ids: &[u32], [width, height]: [usize; 2], face: usize) -> Option<Vec2> {
    let first = ids.iter().position(|&id| id as usize == face)?;
    let last = ids.iter().rposition(|&id| id as usize == face)?;
    let mid = (first + last) / 2;
    let i = ids[mid..=last].iter().position(|&id| id as usize == face)? + mid;
    Some(
        vec2((i % width) as f32 + 0.5, (i / width) as f32 + 0.5)
            / vec2(width as f32, height as f32),
    )
}

#[derive(Default)]
struct Preview {
    view: View,
    last: Option<Request>,
    task: Option<Job<Frame>>,
    ready: Option<Canvas>,
    props: bool,
    error: String,
    selected: Option<usize>,
}

impl Preview {
    fn update(&mut self, ui: &mut Ui, geo: &Arc<Geometry>, size: [usize; 2]) {
        if let Some(result) = Job::poll(&mut self.task) {
            match result {
                Ok(Frame { image, ids }) => {
                    let resolution = image.resolution();
                    let texture = ui.ctx().load_texture("mesh", image, TextureOptions::LINEAR);
                    self.ready = Some(Canvas {
                        texture,
                        marker: self.selected.and_then(|i| locate(&ids, resolution, i)),
                        ids,
                        size: resolution,
                    });
                }
                Err(e) => {
                    self.error = e.to_string();
                    self.ready = None;
                }
            }
        }
        let next = Request {
            view: self.view,
            size,
        };
        if self.last != Some(next) && self.task.is_none() {
            self.last = Some(next);
            self.error.clear();
            let geo = geo.clone();
            self.task = Some(Job::spawn(move |check| {
                render::raster(&geo, next.view, next.size, check)
            }));
        }
        if self.task.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(12));
        }
    }

    fn draw(&mut self, ui: &mut Ui, geo: &Arc<Geometry>, base: Base) -> Option<Range<u64>> {
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.props, tr("Éclairage"));
            ui.checkbox(&mut self.view.edges, tr("Arêtes"));
            ui.add_enabled_ui(geo.texture.is_some(), |ui| {
                ui.checkbox(&mut self.view.texture, tr("Texture"));
            });
            ui.label(tr("Zoom"));
            ui.add(slider(
                Slider::new(&mut self.view.zoom, 0.2..=4.).fixed_decimals(2),
            ));
            if ui.button(tr("Réinitialiser la vue")).clicked() {
                self.view = View::default();
            }
        });
        if self.props {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Azimut"));
                ui.add(slider(
                    Slider::new(&mut self.view.light, -180.0..=180.).suffix("°"),
                ));
                ui.label(tr("Hauteur"));
                ui.add(slider(
                    Slider::new(&mut self.view.elevation, -90.0..=90.).suffix("°"),
                ));
                ui.label(tr("Ambiance"));
                ui.add(slider(Slider::new(&mut self.view.ambient, 0.0..=1.0)));
            });
        }
        let size = vec2(
            ui.available_width().max(180.),
            (ui.available_height() - 34.).clamp(150., 1200.),
        );
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        if response.dragged() {
            let change = response.drag_delta() * 0.012;
            self.view.yaw += change.x;
            self.view.pitch += change.y;
        }
        let max_side = ui.ctx().input(|i| i.max_texture_side).min(1200) as f32;
        let scale = ui.ctx().pixels_per_point().min(max_side / size.max_elem());
        self.update(
            ui,
            geo,
            [
                (size.x * scale).max(1.) as usize,
                (size.y * scale).max(1.) as usize,
            ],
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4., colors().background);
        for i in -30..=30 {
            let offset = 24. * i as f32;
            let grid = (
                1.,
                colors()
                    .border
                    .gamma_multiply(if i == 0 { 0.65 } else { 0.27 }),
            );
            painter.vline(rect.center().x + offset, rect.y_range(), grid);
            painter.hline(rect.x_range(), rect.center().y + offset, grid);
        }
        let Some(canvas) = &mut self.ready else {
            let msg = if self.error.is_empty() {
                tr("Calcul du maillage…")
            } else {
                &self.error
            };
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                msg,
                FontId::proportional(ui_size()),
                colors().text,
            );
            return None;
        };
        painter.image(
            canvas.texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let mut hover = None;
        let mut target = None;
        if let Some(p) = response.hover_pos() {
            let uv = (p - rect.min) / rect.size();
            let [w, h] = canvas.size;
            let x = ((uv.x * w as f32) as usize).min(w - 1);
            let y = ((uv.y * h as f32) as usize).min(h - 1);
            let i = canvas.ids[y * w + x] as usize;
            if i < geo.triangles.len() {
                hover = Some(i);
                if response.clicked() {
                    self.selected = hover;
                    canvas.marker = Some(uv);
                    target = Some(geo.span(i));
                }
            }
        }
        if let Some(uv) = canvas.marker {
            let p = rect.min + uv * rect.size();
            painter.circle_stroke(p, 6., (3.5, Color32::BLACK));
            painter.circle_stroke(p, 6., (1.7, Color32::WHITE));
            painter.circle_filled(p, 1.4, Color32::WHITE);
        }
        if let Some(i) = hover.or(self.selected) {
            let span = geo.span(i);
            let [a, b, c] = geo.triangles[i];
            ui.label(mono(
                format!(
                    "{} {i}    ·    [{a}, {b}, {c}]    ·    0x{:X} – 0x{:X}",
                    tr("Triangle"),
                    base.display(span.start),
                    base.display(span.end - 1)
                ),
                colors().accent,
            ));
        } else {
            ui.label(small(tr("Glissez pour tourner le maillage. Cliquez sur un triangle pour sélectionner ses octets.")));
        }
        target
    }
}

pub(super) struct Panel {
    bindings: Bindings,
    geometry: Option<Arc<Geometry>>,
    loading: Option<Job<Geometry>>,
    editing: bool,
    error: String,
    preview: Preview,
}

impl Panel {
    pub fn new(root: &Field, path: &str, range: Range<u64>) -> Self {
        Self {
            bindings: Bindings::new(root, path, range),
            geometry: None,
            loading: None,
            editing: true,
            error: String::new(),
            preview: Preview::default(),
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, source: &Snapshot, base: Base) -> Option<Range<u64>> {
        if let Some(result) = Job::poll(&mut self.loading) {
            match result {
                Ok(g) => {
                    self.geometry = Some(Arc::new(g));
                    self.preview = Preview::default();
                    self.editing = false;
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(job) = &self.loading {
            ui.horizontal_wrapped(|ui| {
                crate::widgets::progress(ui, tr("Lecture du maillage"), job)
            });
            ui.ctx().request_repaint_after(Duration::from_millis(30));
            return None;
        }
        if self.editing {
            self.bindings.form(ui);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Afficher le maillage")).clicked() {
                    let src = source.clone();
                    let request = self.bindings.layout();
                    self.error.clear();
                    self.loading = Some(Job::named(tr("Lecture du maillage"), move |check| {
                        request.load(&src, check)
                    }));
                    ui.ctx().request_repaint();
                }
                if self.geometry.is_some() && ui.button(tr("Revenir à la vue")).clicked() {
                    self.editing = false;
                }
            });
            if !self.error.is_empty() {
                ui.colored_label(colors().warning, &self.error);
            }
            return None;
        }
        let geo = self.geometry.as_ref()?;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Tableaux du modèle")).clicked() {
                self.editing = true;
            }
            ui.label(small(format!(
                "{} {}   ·   {} {}",
                geo.positions.len(),
                tr("sommets"),
                geo.triangles.len(),
                tr("triangles")
            )));
        });
        self.preview.draw(ui, geo, base)
    }
}

#[cfg(test)]
mod tests;
