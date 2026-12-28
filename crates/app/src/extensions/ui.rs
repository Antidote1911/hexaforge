use super::{Action, Execution, Job, Panel, Tab, Target, tr};
use crate::{secondary, theme::colors};
use eframe::egui::{self, *};
use hexaforge_extensions::v1::{API, Direction, Effect, Feature, MAX_ARGUMENT, Output};
use std::time::Duration;

fn kind(f: &Feature) -> &'static str {
    match f {
        Feature::Source(_) => "Source",
        Feature::Inspector(_) => tr("Inspecteur"),
        Feature::Command(_) => tr("Commande"),
        Feature::View(_) => tr("Vue"),
        Feature::Renderer(_) => tr("Rendu"),
        Feature::Calculation(_) => tr("Calcul"),
        Feature::Format(_) => "Format",
    }
}

impl Panel {
    pub(super) fn show(&mut self, ctx: &Context, enabled: bool, t: &Tab) -> Option<Action> {
        if !self.open {
            return None;
        }
        let mut open = self.open;
        let mut action = None;
        secondary::tool(
            ctx,
            Id::unique("rust-extensions"),
            "Extensions Rust",
            &mut open,
            enabled,
            |w| w.default_size([790., 500.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(470.));
                ui.set_min_height(ui.available_height().min(385.));
                ui.horizontal(|ui| {
                    ui.strong(tr("Modules intégrés"));
                    ui.weak(format!(
                        " · API {}.{} · {} {}",
                        API.major,
                        API.minor,
                        self.registry.entries().count(),
                        tr("outils")
                    ));
                    if ui.button(tr("Gérer les extensions…")).clicked() {
                        self.manage();
                    }
                });
                ui.separator();
                if self.registry.modules().is_empty() {
                    ui.label(tr("Aucun module Rust actif. Utilisez Gérer les extensions pour en activer un."));
                    return;
                }
                let available = ui.available_size();
                let left = (available.x * 0.34).clamp(170., 250.);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(left, available.y),
                        Layout::top_down(Align::Min),
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt("extensions-list")
                                .show(ui, |ui| {
                                    ui.set_width(left - 10.);
                                    for (i, e) in self.registry.entries().enumerate() {
                                        ui.label(
                                            RichText::new(tr(kind(&e.feature))).size(11.).weak(),
                                        );
                                        let button =
                                            Button::selectable(self.selected == i, tr(e.label))
                                                .wrap();
                                        if ui
                                            .add_sized([ui.available_width(), 25.], button)
                                            .on_hover_text(e.id)
                                            .clicked()
                                            && self.selected != i
                                        {
                                            self.selected = i;
                                            self.execution = Execution::default();
                                            self.direction = Direction::Encode;
                                            self.argument.clear();
                                        }
                                        ui.add_space(5.);
                                    }
                                });
                        },
                    );
                    ui.separator();
                    ui.vertical(|ui| {
                        if let Some(cmd) = self.details(ui, t) {
                            action = Some(cmd);
                        }
                    });
                });
            },
        );
        if !open {
            self.toggle();
        }
        action
    }

    fn details(&mut self, ui: &mut Ui, t: &Tab) -> Option<Action> {
        let entry = self.entry().clone();
        ui.heading(tr(entry.label));
        ui.label(tr(entry.description));
        ui.add_space(5.);
        let target = match Target::capture(t, &entry.feature) {
            Ok(t) => t,
            Err(e) => {
                self.execution = Execution::default();
                ui.colored_label(colors().warning, e.to_string());
                return None;
            }
        };
        if !self.execution.matches(target.as_ref()) {
            self.execution = Execution::default();
        }
        if let Some(source) = &target {
            ui.label(
                RichText::new(format!(
                    "{} · 0x{:X} · {} o",
                    t.title(),
                    source.range.start,
                    source.range.end - source.range.start
                ))
                .color(colors().value),
            );
        }
        if matches!(entry.feature, Feature::Format(_)) {
            ui.horizontal(|ui| {
                for (choice, label) in [
                    (Direction::Encode, tr("Encoder")),
                    (Direction::Decode, tr("Décoder")),
                ] {
                    if ui
                        .selectable_value(&mut self.direction, choice, tr(label))
                        .changed()
                    {
                        self.execution = Execution::default();
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if let Some(hint) = entry.argument
                && ui
                    .add(
                        TextEdit::singleline(&mut self.argument)
                            .hint_text(tr(hint))
                            .desired_width(188.)
                            .char_limit(MAX_ARGUMENT),
                    )
                    .changed()
            {
                self.execution = Execution::default();
            }
            if self.execution.job.is_some() {
                if ui.button(tr("Annuler")).clicked() {
                    self.execution = Execution::default();
                }
            } else if ui.button(tr("Exécuter")).clicked() {
                self.launch(target);
            }
        });
        ui.separator();
        let state = &mut self.execution;
        if let Some(result) = Job::poll(&mut state.job) {
            match result {
                Ok(data) => state.result = Some(data),
                Err(e) => state.error = tr(&e.to_string()).to_owned(),
            }
        }
        if let Some(job) = &state.job {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            ui.add(ProgressBar::new(job.percent() as f32 / 100.).show_percentage());
        }
        if !state.error.is_empty() {
            ui.colored_label(colors().warning, &state.error);
        }
        let result = state.result.as_ref()?;
        let offset = state.target.as_ref().map_or(0, |t| t.range.start);
        ScrollArea::both()
            .id_salt(entry.id)
            .show(ui, |ui| result_ui(ui, result, &mut state.texture, offset))
            .inner
    }
}

fn result_ui(
    ui: &mut Ui,
    result: &Output,
    texture: &mut Option<TextureHandle>,
    offset: u64,
) -> Option<Action> {
    let mut action = None;
    match result {
        Output::Readings(values) => {
            for v in values {
                ui.horizontal(|ui| {
                    ui.strong(&v.label);
                    ui.monospace(&v.value);
                    if ui.small_button(tr("Sélectionner")).clicked() {
                        action = Some(Action::Select(v.range.clone()));
                    }
                });
            }
        }
        Output::Effect(Effect::Message(text)) => {
            ui.label(text);
        }
        Output::Effect(Effect::Select(r)) => {
            ui.monospace(format!(
                "0x{:X} … 0x{:X} · {} o",
                offset + r.start as u64,
                offset + r.end as u64 - 1,
                r.len()
            ));
            if ui.button(tr("Sélectionner dans la grille")).clicked() {
                action = Some(Action::Select(r.clone()));
            }
        }
        Output::Image(img) => {
            let handle = texture.get_or_insert_with(|| {
                ui.ctx().load_texture(
                    "extension-image",
                    ColorImage::from_rgba_unmultiplied([img.width, img.height], &img.rgba),
                    TextureOptions::NEAREST,
                )
            });
            ui.weak(format!("{} × {} px", img.width, img.height));
            let size = handle.resolution_vec2();
            let zoom = (ui.available_width() / size.x).clamp(0.1, 16.);
            ui.add(egui::Image::new((handle.id(), size * zoom)));
        }
        Output::Measurement(v) => {
            ui.heading(format!("{} {}", v.value, v.unit));
        }
        Output::Table(table) => {
            Grid::new("module-table")
                .striped(true)
                .spacing([21., 5.])
                .show(ui, |ui| {
                    for label in &table.columns {
                        ui.strong(tr(label));
                    }
                    ui.end_row();
                    for row in &table.rows {
                        for s in row {
                            ui.monospace(s);
                        }
                        ui.end_row();
                    }
                });
        }
        Output::Text(_) | Output::Bytes(_) => {
            if ui.button(tr("Ouvrir dans un nouvel onglet")).clicked() {
                action = Some(Action::Open);
            }
            match result {
                Output::Text(text) => {
                    ui.weak(format!("{} o", text.len()));
                    ui.monospace(&text[..text.floor_char_boundary(2048.min(text.len()))]);
                    if text.len() > 2048 {
                        ui.weak(tr("Aperçu tronqué"));
                    }
                }
                Output::Bytes(bytes) => {
                    ui.weak(format!("{} o", bytes.len()));
                    for line in bytes.chunks(16).take(16) {
                        ui.monospace(crate::tab::hex_string(line));
                    }
                    if bytes.len() > 256 {
                        ui.weak(tr("Aperçu tronqué"));
                    }
                }
                _ => unreachable!(),
            }
        }
    }
    action
}
