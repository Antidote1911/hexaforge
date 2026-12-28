use super::*;
use crate::interface::tr;
use crate::{
    App, secondary,
    services::Settings,
    tab::hex_string,
    theme::{colors, mono, small},
};
use eframe::egui::*;

impl App {
    pub(crate) fn show_udp(&mut self, ctx: &Context, enabled: bool) {
        if !self.udp.open {
            return;
        }
        let online = self.services != Settings::Offline;
        self.udp.poll(online);
        let mut open = true;
        let mut settings = false;
        let mut tab = None;
        secondary::tool(
            ctx,
            Id::unique("udp-reception"),
            "Réception UDP",
            &mut open,
            enabled,
            |w| w.default_size([824., 509.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(548.));
                ui.set_min_height(ui.available_height().min(380.));
                settings |= self.udp.controls(ui, online);
                if let Some(message) = self.udp.messages(ui) {
                    tab = Some(message.tab());
                }
            },
        );
        if !open {
            self.udp.toggle();
        } else if self.udp.listener.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        if settings {
            self.settings_manager = Some(crate::preferences::Manager::services(self));
        }
        if let Some(tab) = tab {
            self.comparison.close();
            self.add_tab(tab);
            self.message = tr("Datagramme ouvert en lecture seule").into();
        }
    }
}

impl Tool {
    fn controls(&mut self, ui: &mut Ui, online: bool) -> bool {
        let mut settings = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Datagrammes UDP"));
            if let Some(listener) = &self.listener {
                ui.colored_label(
                    colors().accent,
                    format!("{} · {}", tr("En écoute"), listener.local),
                );
            } else if !online {
                ui.colored_label(colors().warning, tr("Hors ligne"));
                settings = ui.button(tr("Réglages des services…")).clicked();
            } else {
                ui.label(small(tr("Écoute arrêtée")));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.listener.is_none(), |ui| {
                ui.label(tr("Adresse locale"));
                let ip = ui.add(TextEdit::singleline(&mut self.address).desired_width(218.));
                ui.label(tr("Port"));
                let port = ui.add(TextEdit::singleline(&mut self.port).desired_width(74.));
                if ip.changed() || port.changed() {
                    self.allow_lan = false;
                    self.error.clear();
                }
            });
            if self.listener.is_some() {
                if ui.button(tr("Arrêter")).clicked() {
                    self.stop();
                }
            } else if ui
                .add_enabled(
                    online,
                    Button::new(crate::interface::say!("Écouter" => "Listen")),
                )
                .clicked()
                && let Err(e) = self.start(online)
            {
                self.error = e.to_string();
            }
        });
        if self.listener.is_none() {
            if self.target().is_ok_and(|s| !s.ip().is_loopback()) {
                if ui
                    .checkbox(
                        &mut self.allow_lan,
                        tr("Accepter les messages d’autres machines sur cette interface"),
                    )
                    .changed()
                {
                    self.error.clear();
                }
            } else {
                ui.label(small(tr("Port 0 pour un port automatique. L’adresse 127.0.0.1 limite la réception à cette machine.")));
            }
        } else {
            ui.label(small(tr(
                "Réception seule. La fermeture de cette fenêtre arrête l’écoute et vide la liste.",
            )));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        settings
    }

    fn messages(&mut self, ui: &mut Ui) -> Option<Arc<Message>> {
        let mut history = self.history();
        let mut activate = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !history.rows.is_empty(),
                    Button::new(tr("Effacer la liste")),
                )
                .clicked()
            {
                self.clear();
                history = History::default();
            }
            ui.checkbox(&mut self.follow, tr("Suivre les derniers messages"));
            ui.label(small(format!(
                "{} / {}  ·  {} {}",
                history.rows.len(),
                history.received,
                history.bytes,
                tr("octets")
            )))
            .on_hover_text(tr(
                "Historique limité aux 512 derniers messages et à 8 Mio.",
            ));
        });
        ui.label(mono(
            format!(
                "  {:<7} {:<25} {:>9}   {}",
                tr("N°"),
                tr("Réception UTC"),
                tr("Octets"),
                tr("Expéditeur")
            ),
            colors().muted,
        ));
        let height = (ui.available_height() - 94.).max(95.);
        ScrollArea::vertical()
            .id_salt("udp-list")
            .max_height(height)
            .auto_shrink([false, false])
            .stick_to_bottom(self.follow)
            .show_rows(ui, 24., history.rows.len(), |ui, range| {
                for i in range {
                    let msg = &history.rows[i];
                    let selected = self.selected.as_ref().is_some_and(|p| Arc::ptr_eq(p, msg));
                    let text = format!(
                        "  {:<7} {}   {:>9}   {}",
                        msg.number,
                        msg.time.format("%Y-%m-%d %H:%M:%S%.3f"),
                        msg.bytes.len(),
                        msg.peer
                    );
                    let row = ui
                        .add(
                            Button::selectable(selected, "")
                                .left_text(RichText::new(text).monospace())
                                .truncate()
                                .min_size(vec2(ui.available_width(), 24.)),
                        )
                        .on_hover_text(msg.peer.to_string());
                    if row.clicked() {
                        self.selected = Some(msg.clone());
                        activate = row.double_clicked();
                    }
                }
            });
        ui.separator();
        if let Some(msg) = &self.selected {
            ui.horizontal_wrapped(|ui| {
                activate |= ui.button(tr("Ouvrir en lecture seule")).clicked();
                ui.label(format!(
                    "#{}  ·  {}  ·  {} {}",
                    msg.number,
                    msg.peer,
                    msg.bytes.len(),
                    tr("octets")
                ));
            });
            let len = msg.bytes.len().min(18);
            let mut s = hex_string(&msg.bytes[..len]);
            if len < msg.bytes.len() {
                s.push_str(" …");
            }
            if len == 0 {
                s = tr("Datagramme vide").to_owned();
            }
            ui.label(mono(s, colors().accent));
        } else {
            ui.label(small(tr("Sélectionnez un datagramme pour voir ses premiers octets. Un double-clic ouvre une copie indépendante.")));
        }
        activate.then(|| self.selected.clone()).flatten()
    }
}
