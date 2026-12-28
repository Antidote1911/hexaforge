//! Decoding and inspection are local. Only a separate, explicit browser
//! confirmation may pass the current numeric pair to the system opener.
use super::*;
use crate::interface::tr;
use hexaforge_editor::inspector::{Kind, Number};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Encoding {
    F32,
    F64,
    E6,
    E7,
}

impl Encoding {
    fn label(self) -> &'static str {
        match self {
            Self::F32 => "Float32",
            Self::F64 => "Float64",
            Self::E6 => "Int32 / 10⁶",
            Self::E7 => "Int32 / 10⁷",
        }
    }
    fn width(self) -> usize {
        if self == Self::F64 { 8 } else { 4 }
    }

    fn scalar(self, b: &[u8], big: bool) -> Option<f64> {
        let kind = match self {
            Self::F32 => Kind::Float(4),
            Self::F64 => Kind::Float(8),
            _ => Kind::Int(4),
        };
        let v = match kind.number(b, big)? {
            Number::Single(v) => v as f64,
            Number::Double(v) => v,
            Number::Integer(v) => v as f64 / if self == Self::E6 { 1e6 } else { 1e7 },
        };
        v.is_finite().then_some(v)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    lat: f64,
    lon: f64,
}

fn dms(value: f64, positive: &str, negative: &str) -> String {
    let ticks = (value.abs() * 3_600_000.).round() as u64;
    let suffix = if value < 0. { negative } else { positive };
    format!(
        "{}° {:02}′ {:02}.{:03}″ {suffix}",
        ticks / 3_600_000,
        ticks / 60_000 % 60,
        ticks / 1000 % 60,
        ticks % 1000
    )
}

impl Point {
    fn decimal(self) -> String {
        format!("{:.7}, {:.7}", self.lat, self.lon)
    }
    fn url(self) -> String {
        format!(
            "https://www.google.com/maps/search/?api=1&query={:.7}%2C{:.7}",
            self.lat, self.lon
        )
    }

    fn show(self, ui: &mut Ui) {
        let west = match crate::interface::Language::current() {
            crate::interface::Language::Fr => "O",
            crate::interface::Language::En => "W",
        };
        Grid::new("coords")
            .striped(true)
            .spacing([20., 6.])
            .show(ui, |ui| {
                for (name, value, dir) in [
                    ("Latitude", self.lat, dms(self.lat, "N", "S")),
                    ("Longitude", self.lon, dms(self.lon, "E", west)),
                ] {
                    ui.label(tr(name));
                    ui.label(mono(format!("{value:.7}°"), colors().value));
                    ui.label(mono(dir, colors().text));
                    ui.end_row();
                }
            });
        let (r, _) =
            ui.allocate_exact_size(vec2(ui.available_width().max(200.), 94.), Sense::hover());
        let p = ui.painter_at(r);
        p.rect_filled(r, 3., colors().background);
        let grid = r.shrink2(vec2(42., 12.));
        for j in 0..=12 {
            let at = j as f32 / 12.;
            p.vline(
                lerp(grid.x_range(), at),
                grid.y_range(),
                (
                    1.,
                    if j == 6 {
                        colors().muted
                    } else {
                        colors().border
                    },
                ),
            );
            if j % 2 == 0 {
                p.hline(
                    grid.x_range(),
                    lerp(grid.y_range(), at),
                    (
                        1.,
                        if j == 6 {
                            colors().muted
                        } else {
                            colors().border
                        },
                    ),
                );
            }
        }
        let point = pos2(
            lerp(grid.x_range(), ((self.lon + 180.) / 360.) as f32),
            lerp(grid.y_range(), ((90. - self.lat) / 180.) as f32),
        );
        p.vline(point.x, grid.y_range(), (1., colors().accent));
        p.hline(grid.x_range(), point.y, (1., colors().accent));
        p.circle_filled(point, 5., colors().value);
        p.circle_stroke(point, 6., (1., colors().text));
        for (pos, text) in [
            (grid.left_top(), "+90°"),
            (grid.left_bottom(), "−90°"),
            (grid.left_center(), "−180°"),
            (grid.right_center(), "+180°"),
        ] {
            let right = pos.x > grid.center().x;
            let align = if right {
                Align2::LEFT_CENTER
            } else {
                Align2::RIGHT_CENTER
            };
            p.text(
                pos + vec2(if right { 4. } else { -4. }, 0.),
                align,
                text,
                FontId::monospace(11.),
                colors().muted,
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Settings {
    encoding: Encoding,
    big: bool,
    swap: bool,
    index: u64,
}

impl Settings {
    fn pairs(self, r: &Range<u64>) -> io::Result<u64> {
        let stride = 2 * self.encoding.width() as u64;
        if r.is_empty() || !(r.end - r.start).is_multiple_of(stride) {
            return Err(io::Error::other(tr(
                "Paire incomplète. Chaque point exige deux valeurs de même type.",
            )));
        }
        Ok((r.end - r.start) / stride)
    }

    fn read(self, source: &Snapshot, range: &Range<u64>) -> io::Result<(Point, Range<u64>)> {
        if self.index >= self.pairs(range)? {
            return Err(io::Error::other(tr("Indice hors limites")));
        }
        let w = self.encoding.width();
        let start = range.start + self.index * 2 * w as u64;
        let span = start..start + 2 * w as u64;
        let mut bytes = [0; 16];
        source.read(start, &mut bytes[..2 * w])?;
        let read = |b: &[u8]| {
            self.encoding
                .scalar(b, self.big)
                .ok_or_else(|| io::Error::other(tr("Coordonnée non finie.")))
        };
        let a = read(&bytes[..w])?;
        let b = read(&bytes[w..2 * w])?;
        let (lat, lon) = if self.swap { (b, a) } else { (a, b) };
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err(io::Error::other(tr(
                "Latitude attendue de −90 à 90°, longitude de −180 à 180°. Vérifiez le type et l’ordre.",
            )));
        }
        Ok((Point { lat, lon }, span))
    }
}

#[derive(Default)]
struct Search {
    pending: Option<Point>,
    job: Option<Job<()>>,
    status: String,
}

impl Search {
    fn confirm(&mut self, point: Point, online: bool) -> Option<String> {
        let current = self.pending.take();
        (online && current == Some(point) && self.job.is_none()).then(|| point.url())
    }

    fn show(&mut self, ui: &mut Ui, point: Point, online: bool) {
        if let Some(result) = Job::poll(&mut self.job) {
            self.status = match result {
                Ok(()) => tr("Recherche transmise au navigateur.").into(),
                Err(_) => tr("Impossible d’ouvrir le navigateur.").into(),
            };
        }
        if !online || self.pending != Some(point) {
            self.pending = None;
        }
        if !online {
            ui.label(small(tr("Recherche désactivée. Activez les services en ligne dans Outils → Paramètres généraux.")));
        } else if self.job.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(80));
        } else if self.pending.is_some() {
            ui.label(tr("Le navigateur transmettra cette paire à Google Maps avec ses propres réglages réseau."));
            ui.label(mono(point.decimal(), colors().accent));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Ouvrir Google Maps")).clicked()
                    && let Some(url) = self.confirm(point, online)
                {
                    self.job = Some(Job::spawn(move |_| {
                        if crate::documents::open_with_system(url.as_ref())? {
                            Ok(())
                        } else {
                            Err(io::Error::other(tr("Navigateur indisponible")))
                        }
                    }));
                    ui.ctx().request_repaint();
                }
                if ui.button(tr("Annuler")).clicked() {
                    self.pending = None;
                }
            });
        } else if ui.button(tr("Rechercher l’adresse en ligne…")).clicked() {
            self.pending = Some(point);
            self.status.clear();
        }
        if !self.status.is_empty() {
            ui.label(small(&self.status));
        }
    }
}

pub(super) struct Coordinates {
    settings: Settings,
    search: Search,
}

impl Coordinates {
    pub fn new(field: &Field) -> Self {
        let kind = field
            .page
            .as_ref()
            .and_then(|p| p.element_kind)
            .or_else(|| field.children.first().and_then(|f| f.kind));
        let encoding = match kind {
            Some(Kind::Float(4)) => Encoding::F32,
            Some(Kind::Int(4)) => Encoding::E7,
            Some(Kind::Float(8)) => Encoding::F64,
            _ if (field.range.end - field.range.start).is_multiple_of(16) => Encoding::F64,
            _ => Encoding::F32,
        };
        Self {
            settings: Settings {
                encoding,
                big: field.big,
                swap: false,
                index: 0,
            },
            search: Search::default(),
        }
    }

    pub fn cancel_confirmation(&mut self) {
        self.search.pending = None;
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: &Range<u64>,
        base: Base,
        online: bool,
    ) -> Option<Range<u64>> {
        let s = &mut self.settings;
        let before = *s;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("degrees")
                .width(125.)
                .selected_text(s.encoding.label())
                .show_ui(ui, |ui| {
                    for t in [Encoding::F32, Encoding::F64, Encoding::E6, Encoding::E7] {
                        ui.selectable_value(&mut s.encoding, t, t.label());
                    }
                });
            order(ui, &mut s.big);
            ui.separator();
            ui.selectable_value(&mut s.swap, false, "Lat, Lon");
            ui.selectable_value(&mut s.swap, true, "Lon, Lat");
        });
        if s.encoding != before.encoding {
            s.index = 0;
        }
        if let Ok(total) = s.pairs(range)
            && total > 1
        {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(s.index > 0, Button::new("◀")).clicked() {
                    s.index -= 1;
                }
                ui.label(tr("Point"));
                let mut n = s.index + 1;
                ui.add(DragValue::new(&mut n).range(1..=total));
                s.index = n - 1;
                ui.label(format!("/ {total}"));
                if ui.add_enabled(n < total, Button::new("▶")).clicked() {
                    s.index += 1;
                }
            });
        }
        if *s != before {
            self.search.pending = None;
            self.search.status.clear();
        }
        let (point, span) = match s.read(source, range) {
            Ok(data) => data,
            Err(e) => {
                self.search.pending = None;
                ui.colored_label(colors().warning, e.to_string());
                return None;
            }
        };
        point.show(ui);
        let mut select = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                format!(
                    "0x{:X} – 0x{:X}",
                    base.display(span.start),
                    base.display(span.end - 1)
                ),
                colors().accent,
            ));
            select = ui.small_button(tr("Sélectionner la paire")).clicked();
            if ui.small_button(tr("Copier les coordonnées")).clicked() {
                ui.ctx().copy_text(point.decimal());
            }
        });
        self.search.show(ui, point, online);
        select.then_some(span)
    }
}

#[cfg(test)]
mod tests;
