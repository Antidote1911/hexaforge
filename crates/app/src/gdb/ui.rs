use super::*;
use crate::{
    App, secondary,
    services::Settings,
    theme::{colors, mono, small},
};
use eframe::egui::*;

impl App {
    pub(crate) fn show_gdb(&mut self, ctx: &Context, enabled: bool) {
        let tool = &mut self.gdb;
        if !tool.open {
            return;
        }
        let online = self.services != Settings::Offline;
        tool.poll(online);
        let mut open = true;
        let mut settings = false;
        let mut tab = None;
        secondary::tool(
            ctx,
            Id::unique("gdb-server"),
            tr("GDB Server"),
            &mut open,
            enabled,
            |w| w.default_size([805., 495.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(545.));
                ui.set_min_height(ui.available_height().min(355.));
                ui.horizontal_wrapped(|ui| {
                    ui.heading(tr("Registres de la cible"));
                    if !online {
                        ui.colored_label(colors().warning, tr("Hors ligne"));
                        settings = ui.button(tr("Réglages des services…")).clicked();
                    } else if tool.link.is_some() {
                        ui.colored_label(colors().accent, tr("En direct · lecture seule"));
                    } else if tool.pending.is_some() {
                        ui.spinner();
                        ui.label(tr("Lecture en cours…"));
                    } else {
                        ui.label(small(tr("Déconnecté")));
                    }
                });
                ui.label(tr("Utilisez une cible de développement autorisée, déjà arrêtée sur un serveur GDB local."));
                ui.label(small(tr("Seuls le motif d’arrêt et les registres sont lus. À la déconnexion, le serveur peut arrêter la cible.")));
                ui.add_space(5.);
                tool.controls(ui, online);
                if !tool.error.is_empty() {
                    ui.colored_label(colors().warning, &tool.error);
                }
                ui.separator();
                if let Some(sample) = &tool.last {
                    if tool.view(ui, sample) {
                        match sample.freeze() {
                            Ok(t) => tab = Some(t),
                            Err(e) => tool.error = e.to_string(),
                        }
                    }
                } else {
                    ui.add_space(12.);
                    ui.label(tr(
                        "La lecture conserve l’ordre des octets transmis par la cible.",
                    ));
                    ui.label(tr("Pour essayer la station locale, lancez depuis le dépôt"));
                    ui.monospace("python3 examples/sources/registres.py");
                }
            },
        );
        if !open {
            tool.toggle();
        } else if tool.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        } else if tool.link.is_some()
            && let Some(next) = tool.next
        {
            ctx.request_repaint_after(next.saturating_duration_since(Instant::now()));
        }
        if settings {
            self.settings_manager = Some(crate::preferences::Manager::services(self));
        }
        if let Some(tab) = tab {
            self.comparison.close();
            self.add_tab(tab);
            self.message = tr("Copie ouverte en lecture seule").into();
        }
    }
}

impl Tool {
    fn controls(&mut self, ui: &mut Ui, online: bool) {
        ui.horizontal_wrapped(|ui| {
            ui.label(mono("127.0.0.1", colors().text));
            let active = self.active();
            let field = ui.add_enabled(
                !active,
                TextEdit::singleline(&mut self.port)
                    .desired_width(80.)
                    .hint_text(tr("Port"))
                    .char_limit(6),
            );
            if field.changed() {
                self.error.clear();
            }
            let read = if active {
                ui.add_enabled(self.link.is_some(), Button::new(tr("Relire les registres")))
                    .clicked()
            } else {
                ui.add_enabled(online, Button::new(tr("Connecter")))
                    .clicked()
                    || online && field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
            };
            if read && let Err(e) = self.read(online) {
                self.error = e.to_string();
            }
            if active {
                ui.checkbox(&mut self.auto, tr("Chaque seconde"));
                if ui.button(tr("Déconnecter")).clicked() {
                    self.stop();
                }
            }
        });
    }

    fn view(&self, ui: &mut Ui, sample: &Sample) -> bool {
        let mut copy = false;
        let missing = sample.bytes.iter().filter(|v| v.is_none()).count();
        ui.horizontal_wrapped(|ui| {
            let when = sample.at.format("%H:%M:%S");
            ui.strong(format!("{} #{} · {when}", tr("Lecture"), self.count));
            ui.label(mono(
                format!("{} {:02X}", tr("Signal"), sample.signal),
                colors().value,
            ));
            ui.label(format!("{} {}", sample.bytes.len(), tr("octets")));
            ui.separator();
            copy = ui.button(tr("Figer dans un onglet")).clicked();
        });
        if !self.active() {
            ui.colored_label(
                colors().warning,
                tr("Dernière lecture conservée · connexion fermée"),
            );
        }
        if missing == 0 {
            ui.label(small(tr("Seule la copie figée peut être enregistrée dans un fichier. Elle reste indépendante de la cible.")));
        } else {
            ui.colored_label(
                colors().warning,
                tr("Les octets indisponibles restent marqués ?? et empêchent l’export brut."),
            );
        }
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.label(mono(
                "         00 01 02 03 04 05 06 07  08 09 0A 0B 0C 0D 0E 0F",
                colors().muted,
            ));
            if !self.previous.is_empty() {
                ui.colored_label(colors().accent, tr("Modifié"));
            }
        });
        let height = ui
            .text_style_height(&TextStyle::Monospace)
            .max(crate::theme::ui_size() + 3.);
        ScrollArea::both().auto_shrink([false, false]).show_rows(
            ui,
            height,
            sample.bytes.len().div_ceil(16),
            |ui, rows| {
                for row in rows {
                    let start = row * 16;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        ui.label(mono(format!("{start:06X}   "), colors().muted));
                        for (i, b) in sample.bytes[start..].iter().take(16).enumerate() {
                            let color = if self.previous.get(start + i).is_some_and(|old| old != b)
                            {
                                colors().accent
                            } else if b.is_none() {
                                colors().warning
                            } else {
                                colors().text
                            };
                            let mut text = b.map_or_else(|| "?? ".into(), |v| format!("{v:02X} "));
                            if i == 7 {
                                text.push(' ');
                            }
                            ui.label(mono(text, color));
                        }
                    });
                }
            },
        );
        copy
    }
}
