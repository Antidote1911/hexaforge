use super::*;
use crate::{
    App, secondary,
    services::Settings,
    theme::{colors, mono, small},
};
use eframe::egui::*;

impl App {
    pub(crate) fn show_local_api(&mut self, ctx: &Context, enabled: bool) {
        let online = self.services != Settings::Offline;
        self.local_api.poll(online);
        if !self.local_api.open {
            return;
        }
        let mut open = true;
        let mut settings = false;
        let mut accepted = None;
        secondary::tool(
            ctx,
            Id::unique("local-pattern-inbox"),
            "Interface locale",
            &mut open,
            enabled,
            |window| window.default_size([754., 480.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(500.));
                ui.set_min_height(ui.available_height().min(339.));
                settings |= self.local_api.controls(ui, online);
                if let Some(code) = self.local_api.preview(ui) {
                    accepted = Some(code);
                }
            },
        );
        if !open {
            self.local_api.toggle();
            return;
        }
        if self.local_api.service.is_some() {
            ctx.request_repaint_after(Duration::from_millis(115));
        }
        if settings {
            self.settings_manager = Some(crate::preferences::Manager::services(self));
        }
        if let Some(code) = accepted {
            self.local_api.status = match self.receive_pattern(&code) {
                Ok(()) => tr("Modèle ouvert sans exécution. Vérifiez le texte avant F5.").into(),
                Err(e) => e.to_string(),
            };
            ctx.request_repaint();
        }
    }
}

impl Tool {
    fn controls(&mut self, ui: &mut Ui, online: bool) -> bool {
        let mut settings = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Réception de modèles"));
            if let Some(s) = &self.service {
                ui.label(mono(format!("127.0.0.1:{}", s.port), colors().value));
                if ui.button(tr("Copier la connexion")).clicked() {
                    ui.ctx().copy_text(s.connection());
                    self.status = tr(
                        "Port et jeton copiés. Transmettez-les uniquement au client local choisi.",
                    )
                    .into();
                }
                if ui.button(tr("Arrêter")).clicked() {
                    self.stop();
                }
            } else if online {
                ui.label(small(tr("Désactivée")));
                if ui.button(tr("Activer pour cette session")).clicked() {
                    self.start(online);
                }
            } else {
                ui.colored_label(colors().warning, tr("Hors ligne"));
                settings = ui.button(tr("Réglages des services…")).clicked();
            }
        });
        ui.label(tr("Cette interface reçoit du texte sur cet ordinateur. Elle ne donne accès à aucun onglet et ne lance aucun modèle."));
        ui.label(small(tr("Fermer cette fenêtre coupe l’écoute, invalide le jeton et supprime la proposition en attente.")));
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(COMMANDS[0], colors().accent));
            ui.label(tr("Découvrir les commandes"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(COMMANDS[1], colors().accent));
            ui.label(tr("Proposer un modèle Pattern"));
        });
        if self
            .service
            .as_ref()
            .is_some_and(|s| s.inbox().pending.is_some())
        {
            ui.label(small(tr(
                "La proposition reste en mémoire jusqu’à votre décision.",
            )));
        } else if !self.status.is_empty() {
            ui.label(small(&self.status));
        }
        settings
    }

    fn preview(&mut self, ui: &mut Ui) -> Option<Arc<str>> {
        let service = self.service.as_ref()?;
        let (count, proposals, code) = {
            let inbox = service.inbox();
            (inbox.requests, inbox.proposals, inbox.pending.clone())
        };
        ui.separator();
        ui.label(small(format!(
            "{} · {count}     {} · {proposals}",
            tr("Requêtes de la session"),
            tr("Propositions reçues")
        )));
        let Some(code) = code else {
            ui.label(tr("En attente d’un modèle…"));
            return None;
        };
        let mut decision = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Texte à vérifier"));
            ui.label(format!("{} o", code.len()));
            if ui.button(tr("Refuser")).clicked() {
                decision = Some(false);
            }
            if ui.button(tr("Ouvrir sans exécuter")).clicked() {
                decision = Some(true);
            }
        });
        let pages = pages(&code);
        self.page = self.page.min(pages.len() - 1);
        if pages.len() > 1 {
            ui.horizontal(|ui| {
                if ui.add_enabled(self.page > 0, Button::new("◀")).clicked() {
                    self.page -= 1;
                }
                ui.label(format!("{} / {}", self.page + 1, pages.len()));
                if ui
                    .add_enabled(self.page + 1 < pages.len(), Button::new("▶"))
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }
        ScrollArea::both()
            .id_salt(("pending-model", proposals, self.page))
            .max_height(ui.available_height().clamp(115., 320.))
            .show(ui, |ui| {
                ui.add(
                    Label::new(mono(pages[self.page], colors().text))
                        .extend()
                        .selectable(true),
                );
            });
        if let Some(accept) = decision {
            service.inbox().pending.take();
            self.page = 0;
            if accept {
                return Some(code);
            }
            self.status = tr("Proposition refusée").into();
        }
        None
    }
}

pub(super) fn pages(mut code: &str) -> Vec<&str> {
    let mut result = vec![];
    while code.len() > 8192 {
        let limit = code.floor_char_boundary(8192);
        let end = code[..limit]
            .rfind('\n')
            .map_or(limit, |i| i + 1)
            .max(code.floor_char_boundary(4096));
        let (page, rest) = code.split_at(end);
        result.push(page);
        code = rest;
    }
    result.push(code);
    result
}
