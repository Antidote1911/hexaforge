use super::{API, Panel, dotnet, tr};
use crate::{
    locations, secondary,
    theme::{colors, mono, small},
};
use eframe::egui::*;
use std::time::Duration;

impl Panel {
    pub(in crate::extensions) fn show_manager(&mut self, ctx: &Context, enabled: bool) {
        let m = &mut self.manager;
        m.loader.poll();
        if m.loader.inspection.is_some() || m.loader.task.is_some() {
            ctx.request_repaint_after(Duration::from_millis(if m.open { 80 } else { 340 }));
        }
        if !m.open {
            return;
        }
        let mut open = true;
        let mut apply = false;
        let mut tools = false;
        secondary::tool(
            ctx,
            Id::unique("manage-extensions"),
            "Gestion des extensions",
            &mut open,
            enabled,
            |w| w.default_size([805., 505.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(500.));
                ui.set_min_height(ui.available_height().min(350.));
                ui.horizontal_wrapped(|ui| {
                    ui.selectable_value(&mut m.scripts, false, tr("Modules au démarrage"));
                    ui.add_enabled_ui(m.active.dotnet, |ui| {
                        ui.selectable_value(&mut m.scripts, true, tr("Scripts .NET"));
                    });
                    if m.loader.task.is_some() {
                        ui.spinner();
                        if !m.scripts {
                            ui.label(small(&m.loader.notice));
                        }
                    }
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(("modules-page", m.scripts))
                    .show(ui, |ui| {
                        if m.scripts && m.active.dotnet {
                            m.loader.show(ui);
                        } else {
                            m.settings(ui, self.registry.entries().count(), &mut tools, &mut apply);
                        }
                    });
            },
        );
        if !open {
            m.close();
            return;
        }
        if tools {
            m.close();
            self.open = true;
        }
        if apply {
            self.manager.error = self
                .save_extensions()
                .err()
                .map(|e| e.to_string())
                .unwrap_or_default();
        }
    }
}

impl super::Manager {
    fn settings(&mut self, ui: &mut Ui, count: usize, tools: &mut bool, apply: &mut bool) {
        ui.heading(tr("Extensions de la session"));
        ui.label(small(tr(
            "Les changements s’appliquent à cette session et aux prochains démarrages du profil.",
        )));
        if self.safe {
            ui.colored_label(
                colors().warning,
                tr("Réglages indisponibles en mode de secours."),
            );
        }
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            ui.strong("hexaforge.atelier");
            ui.label(mono(
                format!(
                    "API {}.{} · {} {}",
                    API.major,
                    API.minor,
                    count,
                    tr("outils")
                ),
                colors().value,
            ));
            if ui
                .add_enabled(self.active.atelier, Button::new(tr("Ouvrir les outils")))
                .clicked()
            {
                *tools = true;
            }
        });
        ui.add_enabled_ui(!self.safe, |ui| {
            ui.checkbox(
                &mut self.draft.atelier,
                tr("Activer le module Rust intégré"),
            );
            ui.add_enabled_ui(self.draft.atelier, |ui| {
                ui.checkbox(
                    &mut self.draft.pairs,
                    tr("Fonction expérimentale · Paires d’octets fréquentes"),
                );
            });
        });
        ui.label(small(tr("Cette vue classe les 16 paires consécutives les plus fréquentes dans les données sélectionnées.")));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong("dotnet");
            ui.label(mono(
                tr(if self.active.dotnet {
                    "Chargeur actif"
                } else {
                    "Chargeur désactivé"
                }),
                colors().value,
            ));
        });
        ui.add_enabled_ui(!self.safe && self.loader.task.is_none(), |ui| {
            ui.checkbox(
                &mut self.draft.dotnet,
                tr("Activer le chargeur de scripts .NET"),
            );
        });
        ui.label(tr("Chaque lancement exige votre confirmation. Aucun script ne démarre à l’ouverture du profil."));
        ui.label(small(tr("Les programmes peuvent accéder aux fichiers et au réseau avec les droits de votre session.")));
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            *apply |= ui
                .add_enabled(
                    !self.safe && self.draft != self.active && self.loader.task.is_none(),
                    Button::new(tr("Appliquer")),
                )
                .clicked();
            if ui
                .add_enabled(self.draft != self.active, Button::new(tr("Rétablir")))
                .clicked()
            {
                self.draft = self.active;
            }
            if self.loader.task.is_some() {
                ui.label(small(tr(
                    "Arrêtez le script avant de modifier les modules.",
                )));
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
    }
}

impl dotnet::Loader {
    fn show(&mut self, ui: &mut Ui) {
        ui.heading(tr("Programme console .NET"));
        let running = self.task.is_some();
        let pending = self.inspection.is_some();
        if pending {
            ui.spinner();
        } else if let Some(review) = &self.review {
            ui.label(mono(review.dll.display().to_string(), colors().text));
            ui.label(small(format!("SHA-256 · {}", review.digest)));
            ui.label(mono(
                format!(
                    "{} exec … {}",
                    review.runtime.display(),
                    if review.background {
                        "--background"
                    } else {
                        ""
                    }
                ),
                colors().value,
            ));
            ui.colored_label(colors().warning,tr("Exécutez uniquement du code de confiance. Le script et ses dépendances ont les droits de votre session."));
            ui.label(small(tr("Le script s’exécute dans son propre dossier. HexaForge ne lui transmet aucun document.")));
            let mut launch = false;
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Retour")).clicked() {
                    self.review = None;
                }
                launch = ui.button(tr("Confirmer le lancement")).clicked();
            });
            if launch {
                self.launch();
            }
        } else if !running {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    TextEdit::singleline(&mut self.path)
                        .desired_width((ui.available_width() - 124.).max(200.))
                        .hint_text(tr("Chemin de la DLL de l’application")),
                );
                if ui.button(tr("Parcourir…")).clicked()
                    && let Some(path) = locations::DotnetScript
                        .dialog()
                        .add_filter(".NET", &["dll"])
                        .pick_file()
                {
                    self.path = path.to_string_lossy().into_owned();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.background, false, tr("Interactif"));
                ui.selectable_value(&mut self.background, true, tr("Arrière-plan"));
                if ui
                    .add_enabled(
                        !self.path.trim().is_empty(),
                        Button::new(tr("Vérifier le programme…")),
                    )
                    .clicked()
                {
                    self.inspect();
                }
            });
        } else {
            ui.label(mono(&self.path, colors().text));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Arrêter")).clicked() {
                    self.stop();
                }
                if self.sender.is_some() && ui.button(tr("Fermer l’entrée")).clicked() {
                    self.sender = None;
                }
            });
        }
        ui.label(small(tr(if self.background{
            "Le programme reçoit --background, sans entrée standard. Il continue si vous fermez cette fenêtre."
        }else{
            "Envoyez une ligne à la fois. Fermer cette fenêtre arrête la session interactive."
        })));
        if !self.notice.is_empty() {
            ui.colored_label(colors().value, &self.notice);
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if self.sender.is_some() {
            ui.horizontal(|ui| {
                let field = ui.add(
                    TextEdit::singleline(&mut self.input)
                        .desired_width((ui.available_width() - 106.).max(120.))
                        .hint_text(tr("Texte à envoyer")),
                );
                if (field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                    || ui.button(tr("Envoyer")).clicked()
                {
                    if let Err(e) = self.send() {
                        self.error = e.to_string();
                    }
                    field.request_focus();
                }
            });
        }
        let output = self.output.lock().unwrap_or_else(|e| e.into_inner()).text();
        let errors = self.errors.lock().unwrap_or_else(|e| e.into_inner()).text();
        if !output.is_empty() || !errors.is_empty() {
            ui.separator();
            ui.label(small(tr("Sortie · 64 Kio par flux")));
            ScrollArea::both()
                .id_salt("dotnet-log")
                .max_height(240.)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if !output.is_empty() {
                        ui.add(
                            Label::new(mono(output, colors().text))
                                .extend()
                                .selectable(true),
                        );
                    }
                    if !errors.is_empty() {
                        ui.add(
                            Label::new(mono(errors, colors().warning))
                                .extend()
                                .selectable(true),
                        );
                    }
                });
        }
    }
}
