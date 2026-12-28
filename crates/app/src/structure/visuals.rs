//! Renderings are scoped to one report and never modify model data.
mod media;
mod mesh;
mod series;
use super::{Field, Range, sections};
use crate::interface::say;
use crate::theme::*;
use crate::{App, addressing::Base, interface::tr, job::Job};
use eframe::egui::*;
use hexaforge_core::{Snapshot, statistics::Statistics};
use std::{collections::BTreeMap, io, time::Duration};

const PAGE: u64 = 256;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mode {
    Grid,
    Entropy,
    Series,
    Media,
    Mesh,
}
impl Mode {
    const ALL: [Self; 5] = [
        Self::Grid,
        Self::Entropy,
        Self::Series,
        Self::Media,
        Self::Mesh,
    ];
    fn title(self) -> &'static str {
        tr(match self {
            Self::Grid => "Grille hexadécimale",
            Self::Entropy => "Entropie par blocs",
            Self::Series => "Séries numériques",
            Self::Media => "Image, audio, date et GPS",
            Self::Mesh => "Maillage 3D",
        })
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Inline {
    Gauge(f64),
    Color([u8; 4]),
    Button(Mode),
}

fn percentage(field: &Field) -> Option<f64> {
    field
        .integer
        .map(|v| v as f64)
        .or_else(|| field.value.parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

fn rgba(field: &Field, source: &Snapshot) -> Option<[u8; 4]> {
    if let Some(hexaforge_models::Control::Color { rgba, .. }) = &field.control {
        return Some(*rgba);
    }
    let n = field.range.end.checked_sub(field.range.start)?;
    if field.scattered || !matches!(n, 3 | 4) {
        return None;
    }
    let mut rgba = [255; 4];
    source
        .read(field.range.start, &mut rgba[..n as usize])
        .ok()?;
    Some(rgba)
}

#[derive(Default)]
pub(super) struct Views {
    inline: BTreeMap<String, Inline>,
    viewer: Option<Box<Viewer>>,
}
impl Views {
    pub fn menu(&mut self, ui: &mut Ui, field: &Field, source: &Snapshot) {
        let span = !field.scattered && !field.range.is_empty() && field.range.end <= source.len();
        ui.label(small(tr("OUVRIR LE CHAMP")));
        for mode in Mode::ALL {
            if ui
                .add_enabled(span, Button::new(mode.title()))
                .on_disabled_hover_text(tr("Une plage contiguë non vide est nécessaire."))
                .clicked()
            {
                self.viewer = Some(Box::new(Viewer::new(field, mode, source)));
                ui.close();
            }
        }
        ui.separator();
        ui.label(small(tr("SOUS LA VALEUR")));
        let here = self.inline.get(&field.path).copied();
        let mut choice = here;
        for (name, value, hint) in [
            (
                tr("Couleur RVB ou RVBA"),
                rgba(field, source).map(Inline::Color),
                tr(
                    "Trois ou quatre octets dans l’ordre du fichier, ou une couleur définie par le modèle.",
                ),
            ),
            (
                tr("Jauge en pourcentage"),
                percentage(field).map(Inline::Gauge),
                tr("Valeur numérique attendue. La barre est limitée à 0–100 %."),
            ),
            (
                tr("Bouton vers la grille"),
                span.then_some(Inline::Button(Mode::Grid)),
                tr("Ouvrir les octets du champ sans les modifier."),
            ),
            (
                tr("Bouton vers l’entropie"),
                span.then_some(Inline::Button(Mode::Entropy)),
                tr("Calculer l’entropie de la plage de ce champ."),
            ),
        ] {
            if ui
                .add_enabled(
                    value.is_some(),
                    Button::selectable(value.is_some() && here == value, tr(name)),
                )
                .on_hover_text(tr(hint))
                .on_disabled_hover_text(tr(hint))
                .clicked()
            {
                choice = value;
                ui.close();
            }
        }
        if ui
            .add_enabled(here.is_some(), Button::new(tr("Retirer le rendu")))
            .clicked()
        {
            choice = None;
            ui.close();
        }
        if choice != here {
            if let Some(mode) = choice {
                self.inline.insert(field.path.clone(), mode);
            } else {
                self.inline.remove(&field.path);
            }
        }
    }

    pub fn inline(&mut self, ui: &mut Ui, field: &Field, source: &Snapshot) {
        let Some(mode) = self.inline.get(&field.path).copied() else {
            return;
        };
        ui.push_id(("field-visual", &field.path), |ui| match mode {
            Inline::Gauge(v) => {
                ui.add(
                    ProgressBar::new((v / 100.).clamp(0., 1.) as f32)
                        .desired_width(ui.available_width())
                        .text(format!("{v:.2} %")),
                );
            }
            Inline::Color([r, g, b, a]) => {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(68., 18.), Sense::hover());
                    let p = ui.painter();
                    for i in 0..10 {
                        p.rect_filled(
                            Rect::from_min_size(
                                rect.min + vec2(i as f32 * 6.8, 0.),
                                vec2(6.8, 18.),
                            ),
                            0.,
                            Color32::from_gray(if i % 2 == 0 { 170 } else { 235 }),
                        );
                    }
                    p.rect_filled(rect, 1., Color32::from_rgba_unmultiplied(r, g, b, a));
                    ui.label(mono(
                        format!("#{r:02X}{g:02X}{b:02X}{a:02X}"),
                        colors().text,
                    ));
                });
            }
            Inline::Button(mode) => {
                if ui
                    .add(
                        Button::new(format!("▶  {}  ·  {}", mode.title(), field.label()))
                            .small()
                            .truncate(),
                    )
                    .clicked()
                {
                    self.viewer = Some(Box::new(Viewer::new(field, mode, source)));
                }
            }
        });
    }
}

struct Viewer {
    path: String,
    range: Range<u64>,
    mode: Mode,
    page: u64,
    block: u64,
    job: Option<Job<Statistics>>,
    result: Option<Box<Statistics>>,
    current: Option<usize>,
    series: series::Series,
    media: media::Media,
    mesh: Option<Box<mesh::Panel>>,
    error: String,
}

impl Viewer {
    fn new(field: &Field, mode: Mode, source: &Snapshot) -> Self {
        let mut v = Self {
            path: field.path.clone(),
            range: field.range.clone(),
            mode,
            page: 1,
            block: 0,
            job: None,
            result: None,
            current: None,
            series: series::Series::new(field),
            media: media::Media::new(field),
            mesh: None,
            error: String::new(),
        };
        if mode == Mode::Entropy {
            v.start(source);
        }
        v
    }

    fn start(&mut self, source: &Snapshot) {
        let range = self.range.clone();
        let data = source.clone();
        let block = self.block;
        self.current = None;
        self.result = None;
        self.error.clear();
        self.job = Some(Job::named(tr("Entropie du champ"), move |progress| {
            Statistics::read(&data, range, block, 32768, progress)
        }));
    }

    fn bytes(&self, source: &Snapshot) -> io::Result<(Range<u64>, Vec<u8>)> {
        let start = self
            .page
            .checked_sub(1)
            .and_then(|i| i.checked_mul(PAGE))
            .and_then(|offset| self.range.start.checked_add(offset))
            .filter(|&p| p < self.range.end)
            .ok_or_else(|| io::Error::other(tr("Numéro de page hors limites.")))?;
        let range = start..start.saturating_add(PAGE).min(self.range.end);
        let bytes = source.slice(range.clone())?;
        Ok((range, bytes))
    }

    fn grid(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        base: Base,
        selected: Option<&Range<u64>>,
    ) -> Option<Range<u64>> {
        let total = (self.range.end - self.range.start).div_ceil(PAGE);
        let mut show = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.page > 1, Button::new("◀")).clicked() {
                self.page -= 1;
            }
            ui.label(tr("Page"));
            ui.add(DragValue::new(&mut self.page).range(1..=total));
            ui.label(format!("/ {total}"));
            if ui
                .add_enabled(self.page < total, Button::new("▶"))
                .clicked()
            {
                self.page += 1;
            }
            show = ui.button(tr("Sélectionner cette page")).clicked();
        });
        match self.bytes(source) {
            Ok((range, bytes)) => {
                ScrollArea::both().id_salt("field-bytes").show(ui, |ui| {
                    sections::preview::raw(ui, &bytes, range.start, base, selected);
                });
                show.then_some(range)
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                None
            }
        }
    }

    fn entropy(&mut self, ui: &mut Ui, source: &Snapshot, base: Base) -> Option<Range<u64>> {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(stats) => self.result = Some(Box::new(stats)),
                Err(e) => self.error = e.to_string(),
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Octets par bloc"));
            ui.add(DragValue::new(&mut self.block).range(0..=self.range.end - self.range.start))
                .on_hover_text(tr("Zéro choisit la taille automatiquement."));
            if ui.button(tr("Calculer")).clicked() {
                self.start(source);
            }
        });
        if let Some(job) = &self.job {
            ui.horizontal_wrapped(|ui| crate::widgets::progress(ui, tr("Entropie du champ"), job));
            ui.ctx().request_repaint_after(Duration::from_millis(60));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        let stats = self.result.as_ref()?;
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                say!("{:.4} bits/octet" => "{:.4} bits/byte", stats.entropy),
                colors().value,
            ));
            ui.label(small(format!(
                "{} {} · {} {}/{}",
                stats.blocks.len(),
                tr("blocs"),
                stats.block_size,
                tr("octets"),
                tr("bloc")
            )));
        });
        let height = (ui.available_height() - 44.).clamp(135., 520.);
        let target = crate::analysis::curve(ui, stats, height, base, &mut self.current, true);
        if let Some(sample) = self.current.and_then(|i| stats.blocks.get(i)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(mono(
                    say!(
                        "0x{:X} – 0x{:X} · {:.4} bits/octet" => "0x{:X} – 0x{:X} · {:.4} bits/byte",
                        base.display(sample.range.start),
                        base.display(sample.range.end - 1),
                        sample.entropy
                    ),
                    colors().accent,
                ));
                if ui.button(tr("Voir dans la grille")).clicked() {
                    self.mode = Mode::Grid;
                    self.page = 1 + (sample.range.start - self.range.start) / PAGE;
                }
            });
        } else {
            ui.label(small(tr(tr(
                "Cliquez sur un bloc pour le sélectionner dans l’éditeur.",
            ))));
        }
        target
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        base: Base,
        selected: Option<&Range<u64>>,
        report: &hexaforge_models::Report,
        online: bool,
    ) -> Option<Range<u64>> {
        let mut select = false;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                Label::new(RichText::new(&self.path).strong().color(colors().accent)).truncate(),
            )
            .on_hover_text(&self.path);
            ui.label(small(format!(
                "0x{:X} – 0x{:X} · {} {}",
                base.display(self.range.start),
                base.display(self.range.end - 1),
                self.range.end - self.range.start,
                tr("octets")
            )));
            select = ui.small_button(tr("Sélectionner le champ")).clicked();
        });
        ui.horizontal_wrapped(|ui| {
            for mode in Mode::ALL {
                if ui
                    .selectable_value(&mut self.mode, mode, mode.title())
                    .changed()
                    && mode == Mode::Entropy
                    && self.job.is_none()
                    && self.result.is_none()
                {
                    self.start(source);
                }
            }
        });
        ui.separator();
        if self.mode != Mode::Media {
            self.media.stop();
        }
        let target = match self.mode {
            Mode::Grid => self.grid(ui, source, base, selected),
            Mode::Entropy => self.entropy(ui, source, base),
            Mode::Series => self.series.draw(ui, source, &self.range, base, selected),
            Mode::Media => self.media.draw(ui, source, &self.range, base, online),
            Mode::Mesh => self
                .mesh
                .get_or_insert_with(|| {
                    Box::new(mesh::Panel::new(
                        &report.root,
                        &self.path,
                        self.range.clone(),
                    ))
                })
                .draw(ui, source, base),
        };
        target.or_else(|| select.then(|| self.range.clone()))
    }
}

impl App {
    pub(crate) fn field_visuals(&mut self, ctx: &Context, enabled: bool) {
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            if index != self.active
                && let Some(viewer) = &mut tab.structure.visuals.viewer
            {
                viewer.media.stop();
            }
        }
        let online = !matches!(self.services, crate::services::Settings::Offline);
        let t = &mut self.tabs[self.active];
        t.structure.invalidate(t.doc.revision());
        let Some(report) = t.structure.snapshot(t.doc.revision()) else {
            return;
        };
        let Some(viewer) = &mut t.structure.visuals.viewer else {
            return;
        };
        let selected = t.cursor.selection(t.doc.len());
        let mut target = None;
        let mut open = true;
        crate::secondary::tool(
            ctx,
            Id::unique("field-visuals"),
            "Visualisation du champ",
            &mut open,
            enabled,
            |window| window.default_size([740., 495.]).resizable(true),
            |ui| {
                // Reserve the preview before the first image or audio result arrives.
                if ui.ctx().viewport_id() == ViewportId::ROOT {
                    ui.set_min_height(438_f32.min(ui.available_height()));
                }
                target = viewer.draw(
                    ui,
                    t.doc.snapshot(),
                    t.base,
                    selected.as_ref(),
                    &report,
                    online,
                );
            },
        );
        if !open {
            t.structure.visuals.viewer = None;
        }
        if let Some(range) = target {
            t.clear_columns();
            t.cursor.select(range);
            t.reason = Some("Visualisation du champ");
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests;
