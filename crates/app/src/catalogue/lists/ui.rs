use super::*;
use crate::{Tab, interface::tr, locations, theme::*};
use eframe::egui::*;

impl Exchange {
    pub(in crate::catalogue) fn poll(&mut self, ctx: &Context) -> bool {
        let mut changed = false;
        if let Some(result) = Job::poll(&mut self.applying) {
            match result {
                Ok(summary) => {
                    self.result = summary;
                    changed = self.importing;
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.preparing) {
            match result {
                Ok(preview) => self.preview = Some(preview),
                Err(e) => self.error = e.to_string(),
            }
        }
        if self.preparing.is_some() || self.applying.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(55));
        }
        changed
    }
    pub(in crate::catalogue) fn close(&mut self) {
        self.open = false;
        self.preparing = None;
        self.preview = None;
    }
    pub(in crate::catalogue) fn busy(&self) -> bool {
        self.applying.is_some()
    }

    fn paths(&mut self, ui: &mut Ui) {
        ui.label(tr(if self.importing {
            "Liste à importer"
        } else {
            "Nouvelle liste .hflist"
        }));
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.file)
                    .hint_text("mesures.hflist")
                    .desired_width((ui.available_width() - 110.).max(100.)),
            );
            if ui.button(tr("Parcourir…")).clicked() {
                let dialog = if self.importing {
                    locations::ReadList
                } else {
                    locations::WriteList
                }
                .dialog()
                .add_filter("HexaForge", &["hflist"]);
                let path = if self.importing {
                    dialog.pick_file()
                } else {
                    dialog.set_file_name("modeles.hflist").save_file()
                };
                if let Some(p) = path {
                    self.file = p.to_string_lossy().into_owned();
                }
            }
        });
        if self.importing {
            ui.label(tr("Dossier de destination"));
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.folder)
                        .desired_width((ui.available_width() - 110.).max(100.)),
                );
                if ui.button(tr("Parcourir…")).clicked()
                    && let Some(path) = locations::ListFolder.dialog().pick_folder()
                {
                    self.folder = path.to_string_lossy().into_owned();
                }
            });
            ui.add_space(6.);
            ui.checkbox(
                &mut self.policy.discard_files,
                tr("Importer uniquement les fiches"),
            );
            Grid::new("duplicates").spacing([18., 6.]).show(ui, |ui| {
                let no_files = self.policy.discard_files;
                for (title, value, enabled) in [
                    (
                        tr("Fiches en double"),
                        &mut self.policy.replace_records,
                        true,
                    ),
                    (
                        tr("Fichiers déjà présents"),
                        &mut self.policy.replace_files,
                        !no_files,
                    ),
                ] {
                    ui.label(tr(title));
                    ui.add_enabled_ui(enabled, |ui| {
                        ui.horizontal(|ui| {
                            ui.radio_value(value, false, tr("Conserver"));
                            ui.radio_value(value, true, tr("Remplacer"));
                        });
                    });
                    ui.end_row();
                }
            });
            ui.label(small(tr("Les fiches rejoignent hexaforge.hflist dans ce dossier. Les fichiers remplacés sont sauvegardés avant l’import.")));
        } else {
            ui.checkbox(&mut self.attach, tr("Joindre les fichiers aux fiches"));
            ui.label(small(tr("La liste reprend les modèles et les scripts qui correspondent aux filtres actifs. Les autres catégories sont exclues.")));
            if self.attach {
                ui.colored_label(colors().warning,tr("L’export inclut les modifications enregistrées sur disque. À défaut de fichier local, il exige une version complète du catalogue."));
            }
        }
    }

    fn form(&mut self, ui: &mut Ui, data: &Arc<Contents>, filters: &Filters) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Retour au catalogue")).clicked() {
                self.close();
            }
            ui.selectable_value(&mut self.importing, false, tr("Exporter une liste"));
            ui.selectable_value(&mut self.importing, true, tr("Importer une liste"));
        });
        ui.separator();
        self.paths(ui);
        ui.separator();
        let ids = filters.apply(&data.rows);
        let count = ids
            .iter()
            .filter(|&&id| matches!(data.rows[id].entry.key.kind, Kind::Model | Kind::Script))
            .count();
        ui.horizontal_wrapped(|ui| {
            let valid = !self.file.trim().is_empty()
                && if self.importing {
                    !self.folder.trim().is_empty()
                } else {
                    count > 0
                };
            if ui
                .add_enabled(valid, Button::new(tr("Préparer l’aperçu")))
                .clicked()
            {
                self.result.clear();
                self.error.clear();
                let path = PathBuf::from(self.file.trim());
                let folder = PathBuf::from(self.folder.trim());
                let data = data.clone();
                let (importing, attach, policy) = (self.importing, self.attach, self.policy);
                self.preparing = Some(Job::named("Aperçu de la liste", move |progress| {
                    if importing {
                        Preview::import(&path, &folder, policy, progress)
                    } else {
                        Preview::export(&data, &ids, attach, &path, progress)
                    }
                }));
            }
            if !self.importing {
                ui.label(format!("{} · {count}", tr("Fiches à exporter")));
            }
        });
        if !self.result.is_empty() {
            ui.colored_label(colors().value, &self.result);
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
    }

    pub(in crate::catalogue) fn show(
        &mut self,
        ui: &mut Ui,
        data: &Arc<Contents>,
        filters: &Filters,
        tabs: &[Tab],
    ) {
        if self.applying.is_some() {
            ui.spinner();
            ui.label(tr("Écriture de la liste"));
            return;
        }
        if let Some(job) = &self.preparing {
            ui.add(ProgressBar::new(job.percent() as f32 / 100.).show_percentage());
            if ui.button(tr("Annuler")).clicked() {
                job.cancel();
            }
            return;
        }
        let Some(preview) = &self.preview else {
            ScrollArea::vertical().show(ui, |ui| self.form(ui, data, filters));
            return;
        };
        ui.heading(tr(if preview.importing {
            "Aperçu de l’import"
        } else {
            "Aperçu de l’export"
        }));
        let path = if preview.importing {
            &preview.root
        } else {
            &preview.writes[0].path
        };
        ui.label(mono(path.display().to_string(), colors().accent));
        ui.label(format!(
            "{} · {}     {} · {}",
            tr("Fiches"),
            preview.details.len(),
            tr("Fichiers à écrire"),
            preview.writes.len()
        ));
        ui.separator();
        ScrollArea::vertical()
            .id_salt("list-review")
            .max_height((ui.available_height() - 58.).max(72.))
            .show_rows(
                ui,
                ui.text_style_height(&TextStyle::Body),
                preview.details.len(),
                |ui, range| {
                    for line in &preview.details[range] {
                        ui.add(Label::new(line).truncate()).on_hover_text(line);
                    }
                },
            );
        ui.separator();
        let enabled = !preview.writes.is_empty();
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Retour")).clicked() {
                self.preview = None;
            }
            if ui
                .add_enabled(enabled, Button::new(tr("Confirmer")))
                .clicked()
                && let Some(preview) = self.preview.take()
            {
                let open = tabs
                    .iter()
                    .filter_map(|t| t.source_path())
                    .map(|p| p.canonicalize().unwrap_or_else(|_| p.to_owned()))
                    .collect();
                self.applying = Some(Job::finishing("Écriture de la liste", move |_| {
                    preview.apply(&open)
                }));
            }
            if !enabled {
                ui.label(tr("Aucune modification à appliquer"));
            }
        });
    }
}
