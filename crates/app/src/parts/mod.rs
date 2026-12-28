mod files;

use crate::{Tab, interface::tr, job::Job, locations, secondary, theme::*, widgets};
use eframe::egui::*;
use files::{Input, ResultFiles};
use hexaforge_core::Snapshot;
use hexaforge_editor::calculator;
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const TITLE: &str = "Découper et recombiner";
const PRESETS: &[&str] = &[
    "1200 KiB",
    "1440 KiB",
    "100 MiB",
    "200 MiB",
    "650 MiB",
    "700 MiB",
    "4 GiB - 1",
    "4 GiB",
];

#[derive(Default)]
pub(crate) struct Tool {
    pub open: bool,
    join: bool,
    source: Option<Input>,
    directory: PathBuf,
    step: String,
    inputs: Vec<Input>,
    selected: usize,
    output: PathBuf,
    task: Option<Job<ResultFiles>>,
    result: Option<ResultFiles>,
    error: String,
}

fn step(text: &str) -> io::Result<u64> {
    let n = calculator::evaluate(text, Default::default())?;
    u64::try_from(n)
        .ok()
        .filter(|n| *n != 0)
        .ok_or_else(|| io::Error::other(tr("Taille de partie strictement positive attendue")))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

fn path_edit(ui: &mut Ui, path: &mut PathBuf, folder: bool) {
    ui.horizontal(|ui| {
        let mut text = path.to_string_lossy().into_owned();
        if ui
            .add(
                TextEdit::singleline(&mut text)
                    .desired_width((ui.available_width() - 115.).max(96.)),
            )
            .changed()
        {
            *path = text.into();
        }
        if ui.button(tr("Parcourir…")).clicked() {
            let mut dialog = locations::Copy.dialog();
            if let Some(parent) = path.parent() {
                dialog = dialog.set_directory(parent);
            }
            if folder {
                if let Some(dir) = dialog
                    .set_title(tr("Dossier parent des parties"))
                    .pick_folder()
                {
                    let name = path
                        .file_name()
                        .unwrap_or_else(|| "document.parts".as_ref());
                    *path = dir.join(name);
                }
            } else {
                if let Some(name) = path.file_name() {
                    dialog = dialog.set_file_name(name.to_string_lossy());
                }
                if let Some(file) = dialog.save_file() {
                    *path = file;
                }
            }
        }
    });
}

impl Tool {
    pub fn toggle(&mut self, tab: &Tab) {
        self.open = !self.open;
        if self.step.is_empty() {
            self.step = "100 MiB".to_owned();
            self.use_active(tab);
        }
    }
    fn use_active(&mut self, tab: &Tab) {
        self.source = None;
        self.directory = tab
            .source_path()
            .map(|p| with_suffix(p, ".parts"))
            .unwrap_or_default();
        self.error.clear();
    }
    pub fn show(&mut self, ctx: &Context, tab: &Tab, enabled: bool, message: &mut String) {
        let done = Job::poll(&mut self.task);
        let finished = done.is_some();
        if let Some(done) = done {
            match done {
                Ok(result) => {
                    self.error.clear();
                    *message = format!(
                        "{} · {} {}",
                        result.path.display(),
                        result.size,
                        tr("octets")
                    );
                    self.result = Some(result);
                }
                Err(e) => {
                    self.error = e.to_string();
                    *message = self.error.clone();
                }
            }
        }
        if self.task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
        let mut open = self.open;
        secondary::tool(
            ctx,
            Id::unique("file-parts"),
            TITLE,
            &mut open,
            enabled,
            |window| window.default_size([600., 430.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(380.));
                ui.set_min_height(ui.available_height().min(360.));
                ScrollArea::vertical()
                    .id_salt("parts-content")
                    .show(ui, |ui| {
                        ui.add_enabled_ui(self.task.is_none(), |ui| {
                            ui.horizontal(|ui| {
                                ui.selectable_value(&mut self.join, false, tr("Découper"));
                                ui.selectable_value(&mut self.join, true, tr("Recombiner"));
                            });
                            ui.separator();
                            ui.add_space(6.);
                            if self.join {
                                self.join_ui(ui);
                            } else {
                                self.split_ui(ui, tab);
                            }
                        });
                        ui.add_space(10.);
                        if let Some(job) = &self.task {
                            ui.horizontal_wrapped(|ui| {
                                widgets::progress(ui, tr("Écriture en cours…"), job)
                            });
                        } else if let Some(result) = &self.result {
                            ui.separator();
                            ui.label(mono(
                                format!("{} · {} {}", tr("Terminé"), result.size, tr("octets")),
                                colors().value,
                            ));
                            ui.label(result.path.to_string_lossy());
                            if !result.parts.is_empty()
                                && ui
                                    .button(tr("Charger ces parties pour les recombiner"))
                                    .clicked()
                            {
                                self.inputs = result.parts.clone();
                                self.output = with_suffix(&result.path, ".bin");
                                self.selected = 0;
                                self.join = true;
                                self.result = None;
                                self.error.clear();
                            }
                        }
                        if !self.error.is_empty() {
                            ui.colored_label(colors().warning, &self.error);
                        }
                        if finished {
                            ui.scroll_to_cursor(Some(Align::Max));
                        }
                    });
            },
        );
        self.open = open;
    }

    fn split_ui(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("SOURCE")));
            if ui
                .selectable_label(self.source.is_none(), tr("Onglet actif"))
                .clicked()
            {
                self.use_active(tab);
            }
            if ui.button(tr("Choisir un fichier…")).clicked()
                && let Some(path) = locations::OpenRaw.dialog().pick_file()
            {
                match Input::open(path) {
                    Ok(source) => {
                        self.directory = with_suffix(&source.path, ".parts");
                        self.source = Some(source);
                        self.error.clear();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
        });
        let (name, size) = self.source.as_ref().map_or_else(
            || (tab.title(), tab.doc.len()),
            |source| (source.path.to_string_lossy().into_owned(), source.size),
        );
        ui.label(mono(
            format!("{name}  ·  {size} {}", tr("octets")),
            colors().value,
        ));
        if self.source.is_none() && tab.doc.dirty() {
            ui.label(small(tr(
                "Les modifications non enregistrées sont incluses.",
            )));
        }
        ui.add_space(10.);
        ui.label(tr("Taille maximale par partie"));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.step)
                    .desired_width(175.)
                    .char_limit(128),
            );
            ComboBox::from_id_salt("parts-presets")
                .selected_text(tr("Préréglages"))
                .show_ui(ui, |ui| {
                    for &value in PRESETS {
                        let label = if value == "4 GiB - 1" {
                            "FAT32  ·  4 GiB − 1"
                        } else {
                            value
                        };
                        if ui.selectable_label(self.step == value, label).clicked() {
                            self.step = value.to_owned();
                        }
                    }
                });
        });
        let plan = step(&self.step).and_then(|step| Ok((step, files::count(size, step)?)));
        match &plan {
            Ok((step, n)) => {
                let last = size - (*n as u64 - 1) * step;
                ui.label(small(format!(
                    "{} {}   ·   {}  {} {}",
                    n,
                    tr(if *n == 1 { "partie" } else { "parties" }),
                    tr("Dernière partie"),
                    last,
                    tr("octets")
                )));
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
        }
        ui.add_space(10.);
        ui.label(tr("Nouveau dossier des parties"));
        path_edit(ui, &mut self.directory, true);
        ui.label(small(tr(
            "Les parties sont numérotées à partir de part.001. Le dossier doit être nouveau.",
        )));
        ui.add_space(8.);
        let valid = plan.is_ok() && !self.directory.as_os_str().is_empty();
        if ui
            .add_enabled(valid, Button::new(tr("Découper")).fill(colors().selection))
            .clicked()
            && let Ok((step, _)) = plan
        {
            let path = self.directory.clone();
            let input = self.source.clone();
            let snapshot = tab.doc.snapshot().clone();
            self.start(tr("Découpage"), move |progress| {
                let source = if let Some(input) = input {
                    input.check()?;
                    Snapshot::open_read_only(input.path)?
                } else {
                    snapshot
                };
                files::split(source, path, step, progress)
            });
        }
    }

    fn start(
        &mut self,
        label: &'static str,
        run: impl FnOnce(&mut files::Progress<'_>) -> io::Result<ResultFiles> + Send + 'static,
    ) {
        self.error.clear();
        self.result = None;
        self.task = Some(Job::blocking(tr(label), run));
    }

    fn add(&mut self, paths: Vec<PathBuf>) -> io::Result<()> {
        if self.inputs.len() + paths.len() > files::MAX_PARTS {
            return Err(io::Error::other(tr("Limite de 10 000 fichiers par liste")));
        }
        let new = paths
            .into_iter()
            .map(Input::open)
            .collect::<io::Result<Vec<_>>>()?;
        self.inputs.extend(new);
        self.error.clear();
        Ok(())
    }

    fn join_ui(&mut self, ui: &mut Ui) {
        let previous = self.selected;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Ajouter…")).clicked()
                && let Some(paths) = locations::OpenRaw.dialog().pick_files()
                && let Err(e) = self.add(paths)
            {
                self.error = e.to_string();
            }
            if ui
                .add_enabled(self.selected > 0, Button::new(tr("Monter")))
                .clicked()
            {
                self.inputs.swap(self.selected, self.selected - 1);
                self.selected -= 1;
            }
            if ui
                .add_enabled(
                    self.selected + 1 < self.inputs.len(),
                    Button::new(tr("Descendre")),
                )
                .clicked()
            {
                self.inputs.swap(self.selected, self.selected + 1);
                self.selected += 1;
            }
            if ui
                .add_enabled(!self.inputs.is_empty(), Button::new(tr("Retirer")))
                .clicked()
            {
                self.inputs.remove(self.selected);
                self.selected = self.selected.min(self.inputs.len().saturating_sub(1));
            }
            if ui
                .add_enabled(!self.inputs.is_empty(), Button::new(tr("Vider")))
                .clicked()
            {
                self.inputs.clear();
                self.selected = 0;
            }
        });
        ui.add_space(4.);
        Frame::new()
            .fill(colors().background)
            .inner_margin(6)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let h = ui.spacing().interact_size.y;
                let gap = ui.spacing().item_spacing.y;
                let pitch = h + gap;
                let status = self.result.is_some() || !self.error.is_empty() || self.task.is_some();
                let footer = pitch * if status { 7. } else { 5. };
                let space = ui.clip_rect().bottom() - ui.cursor().top() - footer;
                let rows = (space / pitch).floor().clamp(1., 12.);
                let mut list = ScrollArea::vertical()
                    .id_salt("parts-list")
                    .min_scrolled_height(h)
                    .max_height(rows * pitch - gap)
                    .auto_shrink([false, false]);
                if self.selected != previous {
                    let first = (self.selected as f32 - (rows / 2.).floor()).max(0.);
                    list = list.vertical_scroll_offset(first * pitch);
                }
                list.show_rows(ui, h, self.inputs.len(), |ui, range| {
                    for i in range {
                        let part = &self.inputs[i];
                        let name = part.path.file_name().unwrap_or_default().to_string_lossy();
                        let label = format!(
                            "{:>3}   ·   {} {}    {name}",
                            i + 1,
                            part.size,
                            tr("octets")
                        );
                        if ui
                            .add_sized(
                                [ui.available_width(), h],
                                Button::selectable(self.selected == i, label).truncate(),
                            )
                            .on_hover_text(part.path.to_string_lossy())
                            .clicked()
                        {
                            self.selected = i;
                        }
                    }
                });
            });
        let total = files::total(&self.inputs);
        if let Ok(total) = &total {
            ui.label(small(format!(
                "{} {}   ·   {} {}",
                self.inputs.len(),
                tr(if self.inputs.len() == 1 {
                    "partie"
                } else {
                    "parties"
                }),
                total,
                tr("octets")
            )));
        } else if self.inputs.is_empty() {
            ui.label(small(tr("Ajoutez les fichiers dans l’ordre souhaité.")));
        } else if let Err(e) = &total {
            ui.colored_label(colors().warning, e.to_string());
        }
        ui.add_space(8.);
        ui.label(tr("Nouveau fichier de destination"));
        path_edit(ui, &mut self.output, false);
        ui.label(small(tr("Les fichiers existants sont conservés.")));
        ui.add_space(8.);
        if ui
            .add_enabled(
                total.is_ok() && !self.output.as_os_str().is_empty(),
                Button::new(tr("Recombiner")).fill(colors().selection),
            )
            .clicked()
        {
            let inputs = self.inputs.clone();
            let output = self.output.clone();
            self.start(tr("Recombinaison"), move |progress| {
                files::combine(&inputs, output, progress)
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn presets_and_custom_expressions_use_binary_units() -> io::Result<()> {
        for preset in PRESETS {
            assert!(step(preset)? > 0);
        }
        assert_eq!(step("4 GiB - 1")?, u32::MAX as u64);
        assert_eq!(step("1,5 Kio")?, 1536);
        for invalid in ["0", "-1", "1 / 0", "1 << 64"] {
            assert!(step(invalid).is_err());
        }
        Ok(())
    }
}
