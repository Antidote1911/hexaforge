use super::*;
use crate::{interface::tr, locations, theme::*};
use eframe::egui::*;

impl Monitor {
    pub(in crate::catalogue) fn enter(&mut self, current: &str) {
        if self.input.is_empty() {
            self.input = current.trim().to_owned();
        }
        self.open = true;
    }

    pub(in crate::catalogue) fn show(
        &mut self,
        ui: &mut Ui,
        settings: &Settings,
    ) -> Option<Source> {
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Retour au catalogue")).clicked() {
                self.open = false;
            }
            ui.heading(tr("Suivi des mises à jour"));
        });
        ui.separator();
        ScrollArea::vertical().id_salt("watch").show(ui, |ui| {
            ui.label(small(tr("RESSOURCES LOCALES")));
            if ui.button(tr("Reconstruire le catalogue local")).clicked() {
                next = Some(Source::Inventory);
            }
            ui.label(small(tr("Relire les fichiers du profil, les dossiers de ressources et les sauvegardes des installations.")));
            ui.separator();
            ui.label(small(tr("SOURCE À VÉRIFIER")));
            ui.add_enabled_ui(self.pending.is_none(), |ui| {
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.input)
                        .desired_width((ui.available_width()-110.).max(60.)).char_limit(4096)
                        .hint_text(tr("Fichier local ou URL HTTPS · .hfpkg, .hflist, .xml")));
                    if ui.button(tr("Parcourir…")).clicked()
                        && let Some(path) = locations::CatalogueFile.dialog()
                            .add_filter(tr("Catalogue"), &["hfpkg", "xml", "hflist"]).pick_file() {
                        self.input = path.to_string_lossy().into_owned();
                    }
                });
                let offline = *settings == Settings::Offline && self.input.contains("://");
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(!self.input.trim().is_empty() && !offline, Button::new(tr("Vérifier et conserver une copie"))).clicked() {
                        match Origin::parse(&self.input) {
                            Ok(origin) => self.start(settings, origin),
                            Err(e) => self.error = e.to_string(),
                        }
                    }
                    if offline {
                        ui.colored_label(colors().warning,tr("Hors ligne · Outils → Paramètres généraux → Dossiers et services"));
                    }
                });
                ui.label(small(tr("Une vérification réussie remplace la copie précédente. Aucune installation automatique.")));
            });
            if let Some(job) = &self.pending {
                ui.add(ProgressBar::new(job.percent() as f32/100.).show_percentage().text(tr("Vérification du catalogue")));
                if ui.button(tr("Annuler")).clicked(){ job.cancel(); }
            }
            if !self.error.is_empty() {
                ui.colored_label(colors().warning, &self.error);
            }
            if let Some(saved) = &self.last {
                ui.separator();
                ui.label(small(tr("COPIE HORS LIGNE")));
                let label = saved.origin.label();
                ui.add(Label::new(mono(&label, colors().value)).truncate()).on_hover_text(&label);
                let date = chrono::DateTime::from_timestamp(saved.checked as i64,0)
                    .map(|t|t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
                ui.label(format!("{} · {date}     {} · {}     {} · {}",tr("Dernière vérification"),tr("Fiches"),saved.count,tr("Mises à jour"),saved.updates));
                ui.add(Label::new(small(format!("SHA-256 · {}",saved.sha256))).truncate()).on_hover_text(&saved.sha256);
                let origin = saved.origin.clone();
                let mut daily = self.automatic.as_ref() == Some(&origin);
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Consulter la copie")).clicked() {
                        next = Some(Source::Saved);
                    }
                    if ui.add_enabled(self.pending.is_none(),Checkbox::new(&mut daily,tr("Vérifier cette source chaque jour"))).changed()
                        && let Err(e) = config::path("").and_then(|path|self.set_daily(&path,daily.then_some(origin.clone()))) {
                        self.error=e.to_string();
                    }
                });
                if daily && *settings == Settings::Offline && matches!(origin,Origin::Https(_)) {
                    ui.label(small(tr("Suivi en pause pendant le mode hors ligne.")));
                }
            }
        });
        if next.is_some() {
            self.open = false;
        }
        next
    }
}
