use super::*;
use crate::{App, job::Job, theme::*, widgets};
use eframe::egui::*;
use std::time::Duration;

#[derive(Default)]
pub(in crate::projects) struct Migration {
    archive: PathBuf,
    scan: Option<Job<Plan>>,
    copy: Option<Job<Report>>,
    plan: Option<Plan>,
    report: Option<Report>,
    error: String,
}

impl Migration {
    pub(in crate::projects) fn read(archive: PathBuf) -> Self {
        let path = archive.clone();
        let scan = Job::named("Lecture du projet ImHex", move |progress| {
            Plan::read(&path, progress)
        });
        Self {
            archive,
            scan: Some(scan),
            ..Default::default()
        }
    }

    fn poll(&mut self) {
        if let Some(result) = Job::poll(&mut self.scan) {
            match result {
                Ok(plan) => self.plan = Some(plan),
                Err(e) => self.error = format!("Lecture impossible — {e}"),
            }
        }
        if let Some(result) = Job::poll(&mut self.copy) {
            match result {
                Ok(report) => {
                    self.plan = None;
                    self.report = Some(report);
                }
                Err(e) => self.error = e.to_string(),
            }
        }
    }

    fn start(&mut self) {
        if let Some(plan) = self.plan.clone()
            && let Some(dest) = crate::locations::Migration
                .dialog()
                .set_title("Choisir un dossier vide pour le projet migré")
                .pick_folder()
        {
            self.error.clear();
            self.copy = Some(Job::blocking(
                "Migration du projet ImHex",
                move |progress| plan.write(&dest, progress),
            ));
        }
    }
}

fn table(ui: &mut Ui, id: &str, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(colors().background)
        .inner_margin(10.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let height = (ui.ctx().content_rect().height() - 355.).clamp(85., 375.);
            ScrollArea::vertical()
                .id_salt(id)
                .max_height(height)
                .show(ui, body);
        });
}

fn preview(ui: &mut Ui, plan: &mut Plan) {
    ui.label("Cochez les fichiers à copier depuis le disque. Vérifiez les chemins indiqués dans l’archive.");
    table(ui, "legacy-sources", |ui| {
        for (i, source) in plan.sources.iter_mut().enumerate() {
            if i != 0 {
                ui.separator();
            }
            ui.push_id(source.id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let title = format!("Source {}", source.id);
                    if source.issue.is_none() {
                        ui.add_enabled(
                            source.path.is_some(),
                            Checkbox::new(&mut source.selected, title),
                        );
                        ui.label(mono(format!("0x{:08X}", source.base), colors().value))
                            .on_hover_text("Adresse de base");
                    } else {
                        ui.strong(title);
                    }
                    ui.label(small(format!("Annexes  {}", source.assets.len())));
                    if source.assets.contains_key("patches.json") {
                        ui.label(small("Correctifs inclus"));
                    }
                    if source.issue.is_none()
                        && ui.small_button("Relocaliser…").clicked()
                        && let Some(path) = crate::locations::Locate.dialog().pick_file()
                    {
                        source.path = Some(path);
                        source.selected = true;
                    }
                });
                if let Some(path) = &source.path {
                    ui.add(Label::new(mono(path.display().to_string(), colors().accent)).wrap());
                } else {
                    ui.colored_label(
                        colors().warning,
                        source
                            .issue
                            .as_deref()
                            .unwrap_or("Indiquez le fichier à utiliser."),
                    );
                }
            });
        }
    });
    let selected = plan.sources.iter().filter(|s| s.selected).count();
    ui.horizontal_wrapped(|ui| {
        ui.strong(format!(
            "Fichiers à copier   {selected} / {}",
            plan.sources.len()
        ));
        ui.label(small("Les correctifs s’appliquent aux copies uniquement."));
    });
    ui.label(small(
        "Le dossier vide recevra le projet, les annexes d’origine et le rapport migration.txt.",
    ));
}

fn summary(ui: &mut Ui, report: &Report) {
    ui.add(Label::new(mono(report.project.display().to_string(), colors().accent)).wrap());
    let warnings = report.lines.iter().filter(|(warn, _)| *warn).count();
    ui.strong(format!(
        "Fichiers copiés   {} / {}      ·      Sources à vérifier   {warnings}",
        report.copied,
        report.lines.len()
    ));
    table(ui, "legacy-report", |ui| {
        for (i, (warning, line)) in report.lines.iter().enumerate() {
            if i != 0 {
                ui.separator();
            }
            if *warning {
                ui.colored_label(colors().warning, line);
            } else {
                ui.label(line);
            }
        }
    });
    ui.label(small("Le rapport migration.txt est disponible dans le projet. Les annexes restent dans leur format d’origine."));
}

impl App {
    pub fn project_migration_modal(&mut self, ctx: &Context) {
        let Some(mut m) = self.projects.migration.take() else {
            return;
        };
        m.poll();
        let mut open = false;
        let mut choose = false;
        let mut close = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("legacy-migration"),
            "Migration du projet",
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(280., 700.));
                ui.heading(if m.report.is_some() {
                    "Migration terminée"
                } else {
                    "Migrer un projet ImHex"
                });
                let path = m.archive.display().to_string();
                ui.add(Label::new(small(&path)).truncate())
                    .on_hover_text(path);
                ui.separator();
                if let Some(job) = &m.scan {
                    ui.horizontal(|ui| widgets::progress(ui, "Lecture de l’archive", job));
                } else if let Some(job) = &m.copy {
                    ui.horizontal(|ui| widgets::progress(ui, "Copie et correctifs", job));
                } else if let Some(plan) = &mut m.plan {
                    preview(ui, plan);
                } else if let Some(report) = &m.report {
                    summary(ui, report);
                }
                if !m.error.is_empty() {
                    ui.colored_label(colors().warning, &m.error);
                }
                if m.scan.is_some() || m.copy.is_some() {
                    ctx.request_repaint_after(Duration::from_millis(40));
                } else {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        close = ui.button("Fermer").clicked();
                        if m.plan.is_some() {
                            choose = ui.button("Choisir un dossier vide…").clicked();
                        } else if m.report.is_some() {
                            open = ui.button("Ouvrir le projet migré").clicked();
                        }
                    });
                }
            },
        );
        if close || modal.should_close() {
            if let Some(job) = &m.copy {
                job.cancel();
            } else {
                return;
            }
        }
        if open && let Some(report) = &m.report {
            match self.projects.open(report.project.clone()) {
                Ok(()) => return,
                Err(e) => m.error = e.to_string(),
            }
        }
        if choose {
            m.start();
        }
        self.projects.migration = Some(m);
    }
}
