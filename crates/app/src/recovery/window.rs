use super::*;
use chrono::{DateTime, Utc};

impl App {
    pub fn recovery_window(&mut self, ctx: &Context) {
        if let Some(job) = self.recovery.keeping.as_ref() {
            crate::secondary::modal(ctx, Id::unique("keep"), "Garder pour plus tard", |ui| {
                ui.heading("Garder pour plus tard");
                ui.horizontal(|ui| widgets::progress(ui, "Écriture", job));
            });
            return;
        }
        if let Some(job) = self.recovery.loading.as_ref() {
            crate::secondary::modal(
                ctx,
                Id::unique("recover"),
                "Restauration des modifications",
                |ui| {
                    ui.heading("Restauration des modifications");
                    ui.horizontal(|ui| widgets::progress(ui, "Lecture", job));
                },
            );
            return;
        }
        let Some(mut list) = self.recovery.window.take() else {
            return;
        };
        let mut close = false;
        let mut originals = Vec::new();
        let mut remove = false;
        let mut restore = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("journal-list"),
            "Récupération des documents",
            |ui| {
                ui.set_width(660.);
                ui.heading("Récupération des documents");
                ui.add_space(6.);
                let mut height = ctx.content_rect().height() - 250.;
                if let Some(incident) = &list.incident
                    && let Some(root) = &self.recovery.root
                {
                    let top = ui.cursor().top();
                    incident.show(ui, root);
                    height -= ui.cursor().top() - top;
                }
                if let Some(error) = &list.incident_error {
                    ui.colored_label(colors().warning, error);
                }
                if list.entries.is_empty() {
                    ui.label("Aucune récupération en attente.");
                } else {
                    ui.label(small("Restaurer rouvre le document avec ses modifications et son historique. L’original reste intact."));
                    ui.horizontal(|ui| {
                        let mut all = list.entries.iter().all(|e| e.selected);
                        if ui.checkbox(&mut all, "Tout sélectionner").changed() {
                            for e in &mut list.entries {
                                e.selected = all;
                            }
                            list.confirm = false;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(small(format!("{} document(s)", list.entries.len())));
                        });
                    });
                    ui.separator();
                    ScrollArea::vertical().max_height(height.clamp(80.,380.)).show(ui,|ui|{
                    for entry in &mut list.entries{
                        ui.push_id(&entry.path,|ui|{
                            let title=entry.info.as_ref().map_or("Journal illisible",|i|i.title.as_str());
                            let modified:DateTime<Utc>=entry.modified.into();
                            ui.horizontal(|ui|{
                                if ui.checkbox(&mut entry.selected,RichText::new(title).strong()).changed(){list.confirm=false;}
                                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                                    ui.label(small(format!("{}   ·   {} o",modified.format("%d/%m/%Y %H:%M UTC"),entry.size)));
                                    ui.colored_label(if entry.category==Category::Kept{colors().value}else{colors().warning},entry.category.label());
                                });
                            });
                            ui.indent("detail",|ui|{
                                match &entry.info{
                                    Ok(info)=>{
                                        let src=info.path().map_or_else(||"Sans fichier sur disque".into(),|p|p.display().to_string());
                                        ui.add(Label::new(small(&src)).truncate()).on_hover_text(src);
                                        if entry.conflict {
                                            ui.colored_label(colors().warning,"L’original a changé ou est introuvable. Restauration bloquée.");
                                        }
                                    }
                                    Err(e)=>{ui.colored_label(colors().warning,e.to_string());}
                                }
                            });
                            ui.separator();
                        });
                    }
                });
                }
                ui.add_space(9.);
                let count = list.entries.iter().filter(|e| e.selected).count();
                if list.confirm {
                    ui.colored_label(
                        colors().warning,
                        format!("Supprimer définitivement les {count} journaux sélectionnés ?"),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Annuler").clicked() {
                            list.confirm = false;
                        }
                        remove = ui.button("Confirmer la suppression").clicked();
                    });
                } else {
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(count > 0, Button::new("Supprimer…"))
                            .clicked()
                        {
                            list.confirm = true;
                        }
                        let paths: Vec<_> = list
                            .entries
                            .iter()
                            .filter(|e| e.selected)
                            .filter_map(|e| e.info.as_ref().ok()?.path().map(Path::to_owned))
                            .collect();
                        if ui
                            .add_enabled(!paths.is_empty(), Button::new("Ouvrir les originaux"))
                            .clicked()
                        {
                            originals = paths;
                            close = true;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let valid = count > 0
                                && list
                                    .entries
                                    .iter()
                                    .filter(|e| e.selected)
                                    .all(|e| e.info.is_ok() && !e.conflict);
                            restore = ui
                                .add_enabled(
                                    valid,
                                    Button::new(format!("Restaurer ({count})"))
                                        .fill(colors().selection),
                                )
                                .clicked();
                            close = ui.button("Fermer").clicked() || close;
                        });
                    });
                }
            },
        );
        if remove {
            list.entries.retain(|e| {
                if !e.selected {
                    return true;
                }
                if let Err(error) = store::delete(&e.path) {
                    self.message = error.to_string();
                    return true;
                }
                false
            });
            list.confirm = false;
            close = list.entries.is_empty();
        }
        if restore {
            self.recovery.queue = list
                .entries
                .iter()
                .rev()
                .filter(|e| e.selected)
                .map(|e| e.path.clone())
                .collect();
            close = true;
        }
        if !close && !modal.should_close() {
            self.recovery.window = Some(list);
        } else {
            if let Some(report) = list.incident
                && let Some(root) = &self.recovery.root
                && let Err(e) = report.acknowledge(root)
            {
                self.message = format!("Impossible de marquer le diagnostic comme lu · {e}");
            }
            for path in originals {
                self.open(path);
            }
            ctx.request_repaint();
        }
    }
}
