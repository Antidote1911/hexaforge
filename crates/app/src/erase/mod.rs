mod file;
#[cfg(test)]
mod tests;

use crate::{Tab, interface::tr, job::Job, locations, secondary, theme::colors};
use eframe::egui::*;
use file::Plan;
use std::{
    io,
    path::{Path, PathBuf},
    time::Duration,
};

const TITLE: &str = "Effacer un fichier par réécriture";

#[derive(Default)]
pub(crate) struct Tool {
    pub open: bool,
    path: String,
    quick: bool,
    review: Option<Job<Plan>>,
    plan: Option<Plan>,
    typed: String,
    focus: bool,
    task: Option<Job<()>>,
    error: String,
}

fn sources(tabs: &[Tab]) -> Vec<PathBuf> {
    tabs.iter()
        .filter_map(Tab::source_path)
        .map(Path::to_owned)
        .collect()
}

fn ensure_closed(path: &Path, sources: &[PathBuf]) -> io::Result<()> {
    for source in sources {
        let source = source.canonicalize().unwrap_or_else(|_| source.clone());
        if source == path
            || cfg!(windows)
                && source
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&path.to_string_lossy())
        {
            return Err(io::Error::other(tr(
                "Fermez d’abord tous les onglets qui utilisent ce fichier.",
            )));
        }
    }
    Ok(())
}

impl Tool {
    fn review(&mut self, tabs: &[Tab]) {
        self.error.clear();
        self.typed.clear();
        let path = PathBuf::from(&self.path);
        let quick = self.quick;
        let sources = sources(tabs);
        self.review = Some(Job::spawn(move |_| {
            let path = file::resolve(&path)?;
            ensure_closed(&path, &sources)?;
            Plan::inspect(&path, quick)
        }));
    }

    fn confirm(&mut self, tabs: &[Tab]) {
        let Some(plan) = self.plan.take() else { return };
        let typed = std::mem::take(&mut self.typed);
        let sources = sources(tabs);
        self.task = Some(Job::finishing(tr(TITLE), move |progress| {
            ensure_closed(&plan.path, &sources)?;
            plan.confirm(&typed, progress)
        }));
    }

    pub fn show(&mut self, ctx: &Context, tabs: &[Tab], message: &mut String) {
        if let Some(result) = Job::poll(&mut self.task) {
            match result {
                Ok(()) => {
                    *message = tr("Fichier réécrit et supprimé.").to_owned();
                    *self = Self::default();
                }
                Err(error) => self.error = error.to_string(),
            }
        }
        if !self.open {
            return;
        }
        if let Some(result) = Job::poll(&mut self.review) {
            match result {
                Ok(plan) => {
                    self.plan = Some(plan);
                    self.focus = true;
                }
                Err(error) => self.error = error.to_string(),
            }
        }
        let mut close = false;
        let response = secondary::modal(ctx, Id::unique("file-erase"), TITLE, |ui| {
            ui.set_width(562.);
            ui.set_min_height(272.);
            ui.heading(tr(TITLE));
            ui.colored_label(
                colors().warning,
                tr("Opération irréversible, sans passage par la corbeille."),
            );
            ui.label(tr("Sur SSD ou avec des instantanés, des copies peuvent subsister. Les sauvegardes restent intactes."));
            ui.separator();
            if let Some(task) = &self.task {
                ui.label(tr(
                    "Réécriture et suppression en cours. Attendez la fin de l’opération.",
                ));
                ui.add(ProgressBar::new(task.percent() as f32 / 100.).show_percentage());
                return;
            }
            if self.review.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr("Vérification du fichier…"));
                });
            } else if let Some(plan) = &self.plan {
                ui.label(
                    RichText::new(plan.path.display().to_string())
                        .monospace()
                        .strong(),
                );
                ui.label(format!(
                    "{} {}   ·   {}",
                    plan.size,
                    tr("octets"),
                    description(plan.quick)
                ));
                ui.add_space(6.);
                ui.label(tr(
                    "Recopiez le nom du fichier, extension comprise, pour confirmer.",
                ));
                let name = plan.path.file_name().unwrap_or_default().to_string_lossy();
                ui.monospace(name.as_ref());
                let edit = ui.add(
                    TextEdit::singleline(&mut self.typed)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .id_salt("confirm-name"),
                );
                if std::mem::take(&mut self.focus) {
                    edit.request_focus();
                }
                let matches = self.typed == name;
                ui.add_space(5.);
                ui.horizontal(|ui| {
                    if ui.button(tr("Retour")).clicked() {
                        self.plan = None;
                        self.typed.clear();
                    }
                    close = ui.button(tr("Annuler")).clicked();
                    let erase = Button::new(
                        RichText::new(tr("Effacer définitivement"))
                            .strong()
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(156, 40, 44));
                    if ui.add_enabled(matches, erase).clicked() {
                        self.confirm(tabs);
                    }
                });
                return;
            } else {
                ui.label(tr("Chemin absolu du fichier à effacer"));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            TextEdit::singleline(&mut self.path)
                                .desired_width(432.)
                                .id_salt("erase-path"),
                        )
                        .changed()
                    {
                        self.error.clear();
                    }
                    if ui.button(tr("Parcourir…")).clicked()
                        && let Some(path) = locations::EraseFile
                            .dialog()
                            .set_title(tr("Choisir un fichier à effacer"))
                            .pick_file()
                    {
                        self.error.clear();
                        self.path.clear();
                        if let Some(s) = path.to_str() {
                            self.path = s.to_owned();
                        } else {
                            self.error = file::invalid().to_string();
                        }
                    }
                });
                ui.checkbox(&mut self.quick, tr("Mode rapide, sans relecture"));
                ui.label(description(self.quick));
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
            }
            ui.add_space(8.);
            ui.horizontal(|ui| {
                close = ui.button(tr("Annuler")).clicked();
                if self.review.is_none()
                    && ui
                        .add_enabled(
                            !self.path.is_empty(),
                            Button::new(tr("Vérifier le fichier…")),
                        )
                        .clicked()
                {
                    self.review(tabs);
                }
            });
        });
        if self.review.is_some() || self.task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(70));
        }
        if (close || response.should_close()) && self.task.is_none() {
            *self = Self::default();
        }
    }
}

fn description(quick: bool) -> &'static str {
    if quick {
        tr("Écriture de zéros, synchronisation puis suppression.")
    } else {
        tr("Écriture de zéros, synchronisation, relecture puis suppression.")
    }
}
