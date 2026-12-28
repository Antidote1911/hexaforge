use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{App, job::Job, theme::*, widgets};
use eframe::egui::*;
use std::time::Duration;

#[derive(Default)]
pub(in crate::projects) struct Export {
    scan: Option<Job<Plan>>,
    copy: Option<Job<PathBuf>>,
    plan: Option<Plan>,
    error: String,
    filter: String,
    rows: Vec<usize>,
}
impl App {
    pub(in crate::projects) fn prepare_bundle(&mut self) -> io::Result<()> {
        self.observe_project();
        let s = self.projects.current_mut()?;
        let data = s.data.clone();
        let path = s.path.clone();
        let problems = blocked(&self.tabs);
        self.projects.export = Some(Export {
            scan: Some(Job::named(tr("Inventaire du projet"), move |progress| {
                Plan::prepare(data, &path, problems, progress)
            })),
            ..Default::default()
        });
        Ok(())
    }
    pub fn project_export_modal(&mut self, ctx: &Context) {
        let Some(mut export) = self.projects.export.take() else {
            return;
        };
        if let Some(result) = Job::poll(&mut export.scan) {
            match result {
                Ok(plan) => {
                    export.rows = (0..plan.files.len()).collect();
                    export.plan = Some(plan);
                }
                Err(e) => export.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut export.copy) {
            match result {
                Ok(path) => {
                    self.message = say!("Copie autonome créée · {}" => "Standalone copy created · {}", path.display());
                    return;
                }
                Err(e) => export.error = e.to_string(),
            }
        }
        let mut close = false;
        let mut choose = false;
        let mut retry = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("project-export"),
            tr("Copie autonome du projet"),
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(280., 710.));
                ui.heading(tr("Copie autonome du projet"));
                ui.separator();
                if let Some(job) = &export.scan {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Inventaire"), job));
                } else if let Some(job) = &export.copy {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Copie des sources"), job));
                } else if let Some(plan) = &export.plan {
                    preview(ui, plan, &mut export.filter, &mut export.rows);
                }
                if !export.error.is_empty() {
                    ui.colored_label(colors().warning, &export.error);
                }
                if export.copy.is_none() && export.scan.is_none() {
                    ui.separator();
                    ui.horizontal(|ui| {
                        close = ui.button(tr("Fermer")).clicked();
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if export.plan.is_some() {
                                choose = ui.button(tr("Choisir un dossier vide…")).clicked();
                            } else {
                                retry = ui.button(tr("Vérifier à nouveau")).clicked();
                            }
                        });
                    });
                } else {
                    ctx.request_repaint_after(Duration::from_millis(40));
                }
            },
        );
        if modal.should_close() || close {
            if let Some(job) = &export.copy {
                job.cancel();
            } else {
                return;
            }
        }
        if retry {
            if let Err(e) = self.prepare_bundle() {
                self.message = e.to_string();
            }
            return;
        }
        if choose
            && let Some(path) = crate::locations::Bundle
                .dialog()
                .set_title(tr("Dossier vide de la copie autonome"))
                .pick_folder()
            && let Some(plan) = export.plan.take()
        {
            let current = blocked(&self.tabs);
            export.copy = Some(Job::blocking(
                tr("Copie autonome du projet"),
                move |progress| {
                    for entry in &plan.files {
                        if let Some(reason) = current.get(&entry.source) {
                            return Err(problem(&entry.source, reason));
                        }
                    }
                    plan.write(&path, progress)
                },
            ));
        }
        self.projects.export = Some(export);
    }
}

fn preview(ui: &mut Ui, plan: &Plan, filter: &mut String, rows: &mut Vec<usize>) {
    let count = |n: u64, unit: &str| format!("{n} {unit}{}", if n > 1 { "s" } else { "" });
    ui.horizontal_wrapped(|ui| {
        let files = count(plan.files.len() as u64, "fichier");
        let bytes = count(plan.total, tr("octet"));
        ui.colored_label(colors().accent, format!("{files}   ·   {bytes}"));
        let members = count(plan.data.members.len() as u64, "source");
        let n = plan.directories.len();
        let kind = if n > 1 {
            tr("dossiers synchronisés")
        } else {
            tr("dossier synchronisé")
        };
        ui.label(small(format!("{members}   ·   {n} {kind}")));
    });
    ui.label(tr(
        "Vérifiez les fichiers inclus. Les chemins seront relatifs dans la copie.",
    ));
    let input = TextEdit::singleline(filter)
        .hint_text(tr("Filtrer les chemins à vérifier"))
        .desired_width(f32::INFINITY)
        .char_limit(180);
    if ui.add(input).changed() {
        let needle = filter.to_lowercase();
        rows.clear();
        rows.extend((0..plan.files.len()).filter(|&i| {
            needle.is_empty()
                || plan.files[i]
                    .source
                    .to_string_lossy()
                    .to_lowercase()
                    .contains(&needle)
        }));
    }
    let shown = count(rows.len() as u64, "fichier");
    ui.label(small(say!(
        "{shown} dans la liste    ·    le filtre ne change pas le contenu exporté" => "{shown} in the list    ·    the filter does not change the exported content"
    )));
    Frame::new()
        .fill(colors().background)
        .inner_margin(8.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let height = ui.spacing().interact_size.y;
            let max_height = (ui.ctx().content_rect().height() - 360.).clamp(80., 315.);
            ScrollArea::vertical().max_height(max_height).show_rows(
                ui,
                height,
                rows.len(),
                |ui, range| {
                    for &index in &rows[range] {
                        let entry = &plan.files[index];
                        ui.horizontal(|ui| {
                            ui.label(mono(format!("{:>10} o", entry.stamp.size), colors().muted));
                            ui.add(Label::new(entry.source.display().to_string()).truncate())
                                .on_hover_text(format!(
                                    "{}\n→ {}",
                                    entry.source.display(),
                                    entry.target.display()
                                ));
                        });
                    }
                },
            );
        });
    ui.label(small(tr("Choisissez un dossier vide pour hexaforge.hfproj et ses sources. Le projet en cours reste ouvert.")));
}
