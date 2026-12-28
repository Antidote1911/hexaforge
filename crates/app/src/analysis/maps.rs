use super::*;
use crate::interface::{say, tr};
use hexaforge_core::{
    Snapshot,
    statistics::relations::{Cell, Relations},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(super) struct Options {
    pub active: bool,
    budget: u64,
    brightness: u8,
    linear: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            active: false,
            budget: 65536,
            brightness: 60,
            linear: false,
        }
    }
}

#[derive(Default)]
pub(super) struct Maps {
    pub options: Options,
    pub job: Option<Job<Relations>>,
    data: Option<Relations>,
    textures: Option<[TextureHandle; 2]>,
    failure: Option<String>,
    draft: Option<u64>,
    picked: Option<(bool, usize)>,
}

impl Maps {
    pub fn clear(&mut self) {
        *self = Self {
            options: self.options,
            ..Default::default()
        };
    }
    pub fn restore(&mut self, options: Options) {
        self.options = options;
        self.options.brightness = self.options.brightness.min(100);
        self.clear();
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: Range<u64>,
        base: Base,
    ) -> Option<Range<u64>> {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(data) => self.data = Some(data),
                Err(e) => self.failure = Some(e.to_string()),
            }
        }
        if let Some(e) = &self.failure {
            ui.colored_label(colors().warning, e);
            if ui.button(tr("Réessayer")).clicked() {
                self.clear();
            }
            return None;
        }
        let Some(data) = &self.data else {
            let job = self.job.get_or_insert_with(|| {
                let snapshot = source.clone();
                let limit = self.options.budget;
                Job::named(tr("Cartes des octets"), move |progress| {
                    Relations::read(&snapshot, range, limit, progress)
                })
            });
            ui.horizontal(|ui| crate::widgets::progress(ui, tr("Cartes des octets"), job));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(40));
            return None;
        };
        let opts = self.options;
        let textures = self.textures.get_or_insert_with(|| {
            let filter = if opts.linear {
                TextureOptions::LINEAR
            } else {
                TextureOptions::NEAREST
            };
            let load = |name, cells: &[Cell]| {
                ui.ctx()
                    .load_texture(name, render(cells, opts.brightness), filter)
            };
            [
                load(tr("paires"), &data.pairs),
                load("distribution", &data.layers),
            ]
        });
        let mut target = None;
        let available_width = ui.available_width();
        let wide = available_width >= 850.;
        let space = if wide {
            available_width - 316.
        } else {
            available_width - 18.
        };
        let stacked = space < 524.;
        let side = if stacked { space } else { (space - 12.) * 0.5 };
        let side = side
            .min((ui.available_height() - 22.).clamp(256., 640.))
            .max(64.)
            .floor();
        let picked = self.picked;
        let mut controls = |ui: &mut Ui| {
            let draft = self.draft.get_or_insert(opts.budget);
            settings(ui, &mut self.options, draft, data);
            if let Some((pairs, index)) = picked {
                let cell = if pairs {
                    data.pairs[index]
                } else {
                    data.layers[index]
                };
                let at = base.display(cell.first);
                let name = describe(pairs, index);
                ui.separator();
                ui.label(mono(name, colors().accent));
                ui.label(small(say!(
                    "Occurrences   {}    ·    Première à 0x{at:08X}" => "Occurrences   {}    ·    First at 0x{at:08X}",
                    cell.count
                )));
            }
        };
        let mut diagrams = |ui: &mut Ui| {
            for (i, cells) in [&data.pairs, &data.layers].into_iter().enumerate() {
                ui.vertical(|ui| {
                    ui.set_width(side);
                    let pairs = i == 0;
                    ui.strong(if pairs {
                        tr("Paires d’octets")
                    } else {
                        tr("Distribution superposée")
                    });
                    let chart = Chart {
                        cells,
                        texture: &textures[i],
                        side,
                        base,
                        pairs,
                    };
                    if let Some(r) = chart.draw(ui, &mut self.picked) {
                        target = Some(r);
                    }
                });
            }
        };
        ScrollArea::vertical().id_salt("relations").show(ui, |ui| {
            if wide {
                ui.horizontal_top(|ui| {
                    diagrams(ui);
                    ui.separator();
                    ui.vertical(|ui| {
                        ui.set_max_width(ui.available_width());
                        controls(ui);
                    });
                });
            } else {
                if stacked {
                    ui.vertical(&mut diagrams);
                } else {
                    ui.horizontal_top(&mut diagrams);
                }
                ui.separator();
                controls(ui);
            }
        });
        if opts.budget != self.options.budget {
            self.clear();
        } else if opts != self.options {
            self.textures = None;
        }
        target
    }
}

fn settings(ui: &mut Ui, options: &mut Options, draft: &mut u64, data: &Relations) {
    ui.strong(tr("Échantillonnage"));
    let status = if data.total == data.sampled {
        say!("Tous les octets   ·   {} paires" => "All bytes   ·   {} pairs", data.pair_count)
    } else {
        say!(
            "{} sur {} octets   ·   {} paires" => "{} of {} bytes   ·   {} pairs",
            data.sampled, data.total, data.pair_count
        )
    };
    ui.label(mono(status, colors().value));
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Limite"));
        ui.add(
            DragValue::new(draft)
                .speed(256.)
                .range(0..=u64::MAX)
                .suffix(tr(" o")),
        );
        if ui.button(tr("Tout")).clicked() {
            *draft = 0;
        }
        if ui
            .add_enabled(*draft != options.budget, Button::new(tr("Appliquer")))
            .clicked()
        {
            options.budget = *draft;
        }
    });
    ui.label(small(tr(
        "Zéro analyse toute la plage. Seuls les octets voisins forment une paire.",
    )));
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Filtre"));
        ui.selectable_value(&mut options.linear, false, tr("Plus proche"));
        ui.selectable_value(&mut options.linear, true, tr("Linéaire"));
    });
    ui.add(slider(
        Slider::new(&mut options.brightness, 0..=100).text(tr("Luminosité")),
    ));
    ui.separator();
    ui.label(small(tr("De gauche à droite, la valeur va de 00 à FF. De haut en bas, on lit l’octet suivant ou la position dans les données.")));
    ui.label(small(tr(
        "Cliquez sur un point pour rejoindre son premier exemple dans l’échantillon.",
    )));
}

fn describe(pairs: bool, index: usize) -> String {
    let x = index % 256;
    let y = index / 256;
    if pairs {
        say!("Paire {x:02X} {y:02X}" => "Pair {x:02X} {y:02X}")
    } else {
        say!("Octet {x:02X}    ·    tranche {} / 256" => "Byte {x:02X}    ·    slice {} / 256", y + 1)
    }
}

fn render(cells: &[Cell], brightness: u8) -> ColorImage {
    let background = Color32::from_rgb(8, 14, 24);
    let mut image = ColorImage::filled([256, 256], background);
    let peak = cells.iter().map(|c| c.count).max().unwrap_or(0).max(1);
    let scale = (peak as f64).ln_1p();
    let gamma = 2f64.powf((40. - brightness as f64) / 30.);
    for (pixel, cell) in image.pixels_mut().iter_mut().zip(cells) {
        if cell.count == 0 {
            continue;
        }
        let d = ((cell.count as f64).ln_1p() / scale).powf(gamma);
        let (lo, hi, t) = if d < 0.6 {
            ([28., 77., 157.], [67., 228., 230.], d / 0.6)
        } else {
            ([67., 228., 230.], [255., 217., 117.], (d - 0.6) / 0.4)
        };
        let channel = |i: usize| (lo[i] + (hi[i] - lo[i]) * t).round() as u8;
        *pixel = Color32::from_rgb(channel(0), channel(1), channel(2));
    }
    image
}

struct Chart<'a> {
    cells: &'a [Cell],
    texture: &'a TextureHandle,
    side: f32,
    base: Base,
    pairs: bool,
}
impl Chart<'_> {
    fn draw(&self, ui: &mut Ui, picked: &mut Option<(bool, usize)>) -> Option<Range<u64>> {
        let (r, response) = ui.allocate_exact_size(Vec2::splat(self.side), Sense::click());
        let p = ui.painter_at(r);
        p.image(
            self.texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let hover = response.hover_pos().map(|pt| {
            let bin = |d: f32| ((d * 256. / self.side) as usize).min(255);
            bin(pt.x - r.left()) + bin(pt.y - r.top()) * 256
        });
        let selected = picked
            .filter(|(pairs, _)| *pairs == self.pairs)
            .map(|(_, i)| i);
        let index = hover.or(selected)?;
        let x = index % 256;
        let y = index / 256;
        let cell = self.cells[index];
        let pos = r.min + vec2(x as f32 + 0.5, y as f32 + 0.5) * (self.side / 256.);
        let stroke = (1., Color32::from_white_alpha(100));
        p.hline(r.x_range(), pos.y, stroke);
        p.vline(pos.x, r.y_range(), stroke);
        p.circle_stroke(pos, 4., (1., Color32::WHITE));
        hover?;
        let description = describe(self.pairs, index);
        let count = cell.count;
        if count == 0 {
            response.on_hover_text(say!("{description}\nAucune occurrence observée" => "{description}\nNo occurrence observed"));
            return None;
        }
        let at = self.base.display(cell.first);
        let response = response
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(say!(
                "{description}\nOccurrences   {count}    ·    Première à 0x{at:08X}" => "{description}\nOccurrences   {count}    ·    First at 0x{at:08X}"
            ));
        if response.clicked() {
            *picked = Some((self.pairs, index));
            return Some(cell.first..cell.first + if self.pairs { 2 } else { 1 });
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brightness_keeps_empty_cells_dark_and_preserves_coordinates() {
        let mut cells = vec![Cell::default(); 65536];
        cells[0x0102].count = 1;
        cells[65535].count = 1000;
        let dark = render(&cells, 0);
        let light = render(&cells, 100);
        assert_eq!(light.pixels()[0], dark.pixels()[0]);
        assert_eq!(light.pixels()[65535], dark.pixels()[65535]);
        assert!(light.pixels()[0x0102].g() > dark.pixels()[0x0102].g());
        assert_eq!(describe(true, 0x0102), "Paire 02 01");
        assert!(describe(false, 0xff23).contains("256 / 256"));
    }
    #[test]
    fn project_restores_map_preferences_but_no_stale_pixels_or_picks() -> io::Result<()> {
        let mut tab = Tab::default();
        tab.doc.replace(0..0, vec![42, 255], "Exemple")?;
        let source = tab.doc.snapshot();
        let a = &mut tab.analysis;
        a.visible = true;
        a.maps.options = Options {
            active: true,
            budget: 512,
            brightness: 27,
            linear: true,
        };
        let saved = serde_json::to_string(&a.state().unwrap())?;
        a.maps.data = Some(Relations::read(source, 0..2, 0, |_, _| true)?);
        a.maps.picked = Some((true, 0xff2a));
        a.restore(&serde_json::from_str(&saved)?, &tab.doc);
        assert!(a.maps.options.active && a.maps.options.linear);
        assert_eq!(a.maps.options.budget, 512);
        assert!(a.maps.data.is_none() && a.maps.picked.is_none());
        Ok(())
    }
}
