use super::*;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;

fn date(timestamp: u64) -> String {
    i64::try_from(timestamp)
        .ok()
        .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%Y-%m-%d · %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

impl Updates {
    fn controls(&mut self, ui: &mut Ui, settings: &Settings) {
        let online = *settings != Settings::Offline;
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("HexaForge {}", installed()));
            ui.separator();
            if ui
                .add_enabled(
                    online && self.working.is_none(),
                    Button::new(tr("Vérifier maintenant")),
                )
                .clicked()
            {
                self.start(settings);
            }
            if self.working.is_some() {
                ui.spinner();
            }
            if self.feed.checked != 0 {
                ui.label(small(format!(
                    "{} · {}",
                    tr("Dernière vérification"),
                    date(self.feed.checked)
                )));
            }
        });
        let mut next = self.prefs;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Canal"));
            ui.selectable_value(&mut next.development, false, tr("Stable"));
            ui.selectable_value(&mut next.development, true, tr("Développement"));
            ui.separator();
            ui.add_enabled_ui(online || next.daily, |ui| {
                ui.checkbox(&mut next.daily, tr("Vérifier chaque jour"));
            });
            if self.prefs.development && ui.button(tr("Revenir au canal stable")).clicked() {
                next.development = false;
            }
        });
        if next != self.prefs {
            if let Err(e) = self.store(next) {
                self.error = e.to_string();
            }
            ui.ctx().request_repaint();
        }
        if self.prefs.development {
            ui.colored_label(
                colors().warning,
                tr("Ce canal inclut les préversions. Elles peuvent être instables."),
            );
        }
        ui.label(small(tr("La vérification consulte les 100 dernières publications du projet sur api.github.com. Aucune installation automatique.")));
        if !online {
            ui.label(small(tr("Hors ligne. La vérification est suspendue. Consultez les services en ligne dans les préférences.")));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
    }
    fn notes(&mut self, ui: &mut Ui, online: bool) {
        if self.feed.checked == 0 {
            ui.label(tr("Aucune vérification effectuée. Les notes intégrées restent disponibles dans Notes de version."));
            return;
        }
        let dev = self.prefs.development;
        let Some(status) = self.feed.status(&installed(), dev) else {
            ui.label(tr("Aucune publication disponible sur ce canal."));
            return;
        };
        let items: Vec<_> = self.feed.visible(dev).collect();
        let notice = match status {
            Status::Newer => tr("Mise à jour disponible"),
            Status::StableReturn => tr("Retour à la version stable disponible"),
            Status::Same => tr("Vous disposez de la dernière version de ce canal"),
            Status::Older => {
                tr("La version installée est plus récente que la dernière publication de ce canal")
            }
        };
        ui.label(mono(
            format!("{} · {}", items[0].tag_name, notice),
            colors().value,
        ));
        self.selected = self.selected.min(items.len() - 1);
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Notes de version"));
            ComboBox::from_id_salt("release-tags")
                .selected_text(&items[self.selected].tag_name)
                .show_ui(ui, |ui| {
                    for (index, r) in items.iter().enumerate() {
                        if ui
                            .selectable_value(&mut self.selected, index, &r.tag_name)
                            .changed()
                        {
                            self.page = 0;
                        }
                    }
                });
            let item = items[self.selected];
            ui.label(tr(if item.stable() {
                "Stable"
            } else {
                "Préversion"
            }));
            if let Some(dt) = item
                .published_at
                .as_ref()
                .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
            {
                ui.label(small(dt.format("%Y-%m-%d").to_string()));
            }
        });
        let item = items[self.selected];
        if let Some(url) = item.url() {
            ui.horizontal_wrapped(|ui| {
                let action = match (self.selected, status) {
                    (0, Status::Newer) => tr("Voir la mise à jour sur GitHub"),
                    (0, Status::StableReturn) => tr("Voir la version stable sur GitHub"),
                    _ => tr("Voir cette version sur GitHub"),
                };
                if ui
                    .add_enabled(online && self.browser.is_none(), Button::new(tr(action)))
                    .on_hover_text(&url)
                    .clicked()
                {
                    let target = url.clone();
                    self.browser = Some(Job::spawn(move |_| {
                        crate::documents::open_with_system(target.as_ref())
                    }));
                    ui.ctx().request_repaint();
                }
                if ui.button(tr("Copier le lien")).clicked() {
                    ui.ctx().copy_text(url);
                }
            });
        }
        ui.separator();
        // Keep remote Markdown inert. In particular, never load images or follow links.
        let notes = item
            .body
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| tr("Aucune note pour cette version."));
        const PAGE: usize = 16 << 10;
        if notes.len() > PAGE {
            let pages = notes.len().div_ceil(PAGE);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.page > 0, Button::new(tr("Précédente")))
                    .clicked()
                {
                    self.page -= 1;
                }
                ui.label(format!("{} / {pages}", self.page + 1));
                if ui
                    .add_enabled(self.page + 1 < pages, Button::new(tr("Suivante")))
                    .clicked()
                {
                    self.page += 1;
                }
            });
        }
        let text = &notes[notes.ceil_char_boundary(self.page * PAGE)
            ..notes.ceil_char_boundary((self.page + 1) * PAGE)];
        ui.add(Label::new(text).wrap().selectable(true));
    }
    pub(in crate::home) fn show(&mut self, ui: &mut Ui, height: f32, settings: &Settings) {
        ScrollArea::vertical()
            .id_salt("updates")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.controls(ui, settings);
                self.notes(ui, *settings != Settings::Offline);
            });
    }
}
