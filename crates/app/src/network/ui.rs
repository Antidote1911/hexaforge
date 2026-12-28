use super::*;
use crate::interface::tr;
use crate::{
    App, secondary,
    tab::hex_string,
    theme::{colors, mono, small},
};
use eframe::egui::*;
use std::time::Duration;

impl App {
    pub(crate) fn show_network(&mut self, ctx: &Context, enabled: bool) {
        let tool = &mut self.network;
        if !tool.open {
            return;
        }
        let online = self.services != Settings::Offline;
        tool.poll(online);
        let mut open = true;
        let mut configure = false;
        let mut tab = None;
        secondary::tool(
            ctx,
            Id::unique("http-tcp"),
            "Requêtes HTTP et TCP",
            &mut open,
            enabled,
            |w| w.default_size([820., 550.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(560.));
                ui.set_min_height(ui.available_height().min(414.));
                ui.horizontal_wrapped(|ui| {
                    for (page, name, active) in [
                        (Page::Http, "HTTP", tool.http.busy()),
                        (Page::Client, tr("Client TCP"), tool.client.active()),
                        (Page::Server, tr("Serveur TCP"), tool.server.active()),
                    ] {
                        let label = if active {
                            format!("● {}", tr(name))
                        } else {
                            tr(name).to_owned()
                        };
                        ui.selectable_value(&mut tool.page, page, label);
                    }
                    if !online {
                        ui.colored_label(colors().warning, tr("Hors ligne"));
                        configure |= ui.button(tr("Réglages des services…")).clicked();
                    }
                });
                ui.separator();
                ui.push_id(tool.page as u8, |ui| {
                    tab = match tool.page {
                        Page::Http => tool.http.show(ui, &self.services, &self.tabs),
                        Page::Client => {
                            if let tcp::State::Listening(listener) = &tool.server.state
                                && let Ok(local) = listener.local_addr()
                                && !tool.client.active()
                                && ui
                                    .button(format!(
                                        "{} · {local}",
                                        tr("Utiliser le serveur local")
                                    ))
                                    .clicked()
                            {
                                tool.client.address = local.ip().to_string();
                                tool.client.port = local.port().to_string();
                                tool.client.error.clear();
                            }
                            tool.client.show(ui, false, online, &self.tabs)
                        }
                        Page::Server => tool.server.show(ui, true, online, &self.tabs),
                    };
                });
            },
        );
        if !open {
            tool.toggle();
        } else if tool.http.busy() || tool.client.active() || tool.server.active() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        if configure {
            self.settings_manager = Some(crate::preferences::Manager::services(self));
        }
        if let Some(tab) = tab {
            self.comparison.close();
            self.add_tab(tab);
            self.message = tr("Copie ouverte en lecture seule").into();
        }
    }
}

fn input(ui: &mut Ui, id: &str, text: &mut String, hint: &str, limit: usize) {
    ScrollArea::vertical()
        .id_salt(id)
        .max_height(72.)
        .show(ui, |ui| {
            ui.add(
                TextEdit::multiline(text)
                    .font(TextStyle::Monospace)
                    .desired_rows(3)
                    .desired_width(f32::INFINITY)
                    // Keep the first excess character so validation rejects a
                    // long paste instead of transmitting a truncated message.
                    .char_limit(limit + 1)
                    .hint_text(hint),
            );
        });
}

impl Payload {
    fn show(&mut self, ui: &mut Ui, tabs: &[Tab], error: &mut String) {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("SOURCE")));
            for (hex, label) in [(false, tr("Texte UTF-8")), (true, tr("Hexadécimal"))] {
                if ui
                    .selectable_label(self.copy.is_none() && self.hex == hex, tr(label))
                    .clicked()
                {
                    self.copy = None;
                    self.hex = hex;
                    error.clear();
                }
            }
            ui.menu_button(tr("Copier depuis un onglet"), |ui| {
                ScrollArea::vertical().max_height(264.).show(ui, |ui| {
                    for tab in tabs {
                        ui.horizontal(|ui| {
                            let len = tab.doc.len();
                            let selection =
                                tab.cursor.selection(len).map_or(0, |r| r.end - r.start);
                            for (selected, label, size) in
                                [(true, tr("Sélection"), selection), (false, "Document", len)]
                            {
                                if ui
                                    .add_enabled(
                                        !tab.loading && (1..=MAX_SEND as u64).contains(&size),
                                        Button::new(tr(label)),
                                    )
                                    .on_hover_text(format!("{size} {}", tr("octets")))
                                    .clicked()
                                {
                                    error.clear();
                                    if let Err(e) = self.capture(tab, selected) {
                                        *error = e.to_string();
                                    }
                                    ui.close();
                                }
                            }
                            ui.label(tab.title());
                        });
                    }
                });
                ui.label(small(tr("Choisissez entre 1 octet et 1 Mio.")));
            });
            if let Some(copy) = &self.copy {
                ui.colored_label(colors().accent, &copy.label);
            }
        });
        if let Some(copy) = &self.copy {
            ui.label(mono(preview(&copy.bytes, true, 24), colors().value));
        } else {
            let hint = if self.hex {
                "48 46 00 FF"
            } else {
                tr("Message UTF-8")
            };
            input(ui, "payload", &mut self.text, hint, MAX_INPUT);
        }
    }
}

fn preview(data: &[u8], hex: bool, max: usize) -> String {
    let part = &data[..data.len().min(max)];
    let mut output = if hex {
        hex_string(part)
    } else {
        String::from_utf8_lossy(part).into_owned()
    };
    if data.len() > max {
        output.push_str(" …");
    }
    output
}

impl http::Client {
    pub(super) fn show(&mut self, ui: &mut Ui, settings: &Settings, tabs: &[Tab]) -> Option<Tab> {
        let mut send = false;
        ui.add_enabled_ui(!self.busy(), |ui| {
            ui.horizontal(|ui| {
                ComboBox::from_id_salt("method")
                    .width(94.)
                    .selected_text(self.method)
                    .show_ui(ui, |ui| {
                        for &method in http::METHODS {
                            ui.selectable_value(&mut self.method, method, method);
                        }
                    });
                ui.add(
                    TextEdit::singleline(&mut self.url)
                        .desired_width((ui.available_width() - 110.).max(125.))
                        .char_limit(http::MAX_URL + 1)
                        .hint_text("https://…"),
                );
                send = ui
                    .add_enabled(
                        *settings != Settings::Offline && !self.url.trim().is_empty(),
                        Button::new(tr("Envoyer")),
                    )
                    .clicked();
            });
            ui.label(small(tr("EN-TÊTES · UN PAR LIGNE")));
            input(
                ui,
                "headers",
                &mut self.headers,
                "Accept: application/json",
                http::MAX_HEADERS,
            );
            if self.has_body() {
                self.payload.show(ui, tabs, &mut self.error);
            }
        });
        if send && let Err(e) = self.start(settings) {
            self.error = e.to_string();
        }
        if self.busy() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Requête en cours…"));
                if ui.button(tr("Annuler")).clicked() {
                    self.cancel();
                }
            });
        } else if self.url.trim().to_ascii_lowercase().starts_with("http:") {
            ui.colored_label(
                colors().warning,
                tr("HTTP transmet les en-têtes et le corps en clair."),
            );
        } else {
            ui.label(small(tr(
                "Les redirections ne sont pas suivies. Réponse limitée à 8 Mio.",
            )));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        let Some(reply) = &self.reply else {
            ui.label(small(tr("RÉPONSE")));
            return None;
        };
        let mut open = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(&reply.status, colors().accent));
            ui.label(format!("{} {}", reply.bytes.len(), tr("octets")));
            ui.checkbox(&mut self.hex, tr("Hexadécimal"));
            open = ui
                .add_enabled(
                    !reply.bytes.is_empty(),
                    Button::new(tr("Ouvrir en lecture seule")),
                )
                .clicked();
        });
        ScrollArea::vertical()
            .id_salt("response")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(mono(reply.headers.trim_end(), colors().muted));
                ui.separator();
                ui.label(mono(preview(&reply.bytes, self.hex, 4096), colors().value));
                if reply.bytes.len() > 4096 {
                    ui.label(small(tr("Aperçu limité aux 4 096 premiers octets.")));
                }
            });
        open.then(|| read_only(reply.status.clone(), &reply.bytes))
    }
}

impl tcp::Endpoint {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        server: bool,
        online: bool,
        tabs: &[Tab],
    ) -> Option<Tab> {
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!self.active(), |ui| {
                ui.label(tr(if server {
                    "Adresse locale"
                } else {
                    "Adresse distante"
                }));
                ui.add(
                    TextEdit::singleline(&mut self.address)
                        .desired_width(180.)
                        .char_limit(64),
                );
                ui.label(tr("Port"));
                ui.add(
                    TextEdit::singleline(&mut self.port)
                        .desired_width(67.)
                        .char_limit(16),
                );
            });
            if self.active() {
                if ui.button(tr("Arrêter")).clicked() {
                    self.stop();
                }
            } else {
                let action = if server {
                    tr("Démarrer le serveur")
                } else {
                    tr("Connecter")
                };
                if ui.add_enabled(online, Button::new(tr(action))).clicked()
                    && let Err(e) = self.start(server, online)
                {
                    self.error = e.to_string();
                }
            }
        });
        ui.horizontal_wrapped(|ui| match &self.state {
            tcp::State::Idle => {
                ui.label(small(tr(if server {
                    "Boucle locale uniquement. Le port 0 attribue un port libre pour une connexion."
                } else {
                    "Connexion directe à une adresse IP. Les données TCP circulent en clair."
                })));
            }
            tcp::State::Listening(listener) => {
                if let Ok(local) = listener.local_addr() {
                    ui.colored_label(colors().accent, format!("{} · {local}", tr("En écoute")));
                }
            }
            tcp::State::Connecting(_) => {
                ui.spinner();
                ui.label(tr("Connexion en cours…"));
            }
            tcp::State::Connected(c) => {
                ui.colored_label(colors().accent, format!("{} · {}", tr("Connecté"), c.peer));
                if !self.ready() {
                    ui.spinner();
                    ui.label(tr("Envoi en cours…"));
                }
            }
        });
        self.payload.show(ui, tabs, &mut self.error);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(online && self.ready(), Button::new(tr("Envoyer")))
                .clicked()
                && let Err(e) = self.send()
            {
                self.error = e.to_string();
            }
            if !self.error.is_empty() {
                ui.colored_label(colors().warning, &self.error);
            }
        });
        ui.separator();
        let history = &mut self.history;
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("HISTORIQUE TCP")));
            ui.label(small(format!(
                "{} / {} · {} {}",
                history.rows.len(),
                history.count,
                history.size,
                tr("octets")
            )))
            .on_hover_text(tr(
                "Historique limité aux 512 derniers messages et à 8 Mio.",
            ));
            ui.checkbox(&mut self.hex, tr("Hexadécimal"));
            ui.checkbox(&mut self.follow, tr("Suivre les derniers messages"));
            if ui
                .add_enabled(
                    !history.rows.is_empty(),
                    Button::new(tr("Effacer la liste")),
                )
                .clicked()
            {
                *history = Default::default();
            }
        });
        ui.label(small(tr(
            "Heure UTC · sens · octets · aperçu par bloc lu ou envoyé",
        )));
        let mut open = false;
        ScrollArea::vertical()
            .id_salt("tcp-history")
            .max_height((ui.available_height() - 65.).max(80.))
            .auto_shrink([false, false])
            .stick_to_bottom(self.follow)
            .show_rows(ui, 24., history.rows.len(), |ui, range| {
                for index in range {
                    let msg = &history.rows[index];
                    let direction = tr(if msg.outgoing { "Envoi" } else { "Reçu" });
                    let text = format!(
                        "{}   {direction:<9} {:>7}   {}",
                        msg.time.format("%H:%M:%S%.3f"),
                        msg.data.len(),
                        preview(&msg.data, self.hex, 80).replace(['\n', '\r', '\t'], " ")
                    );
                    let row = ui
                        .add(
                            Button::selectable(history.selected == Some(msg.number), "")
                                .left_text(RichText::new(text).monospace())
                                .truncate()
                                .min_size(vec2(ui.available_width(), 24.)),
                        )
                        .on_hover_text(msg.peer.to_string());
                    if row.clicked() {
                        history.selected = Some(msg.number);
                        open = row.double_clicked();
                    }
                }
            });
        ui.separator();
        let Some(msg) = history
            .rows
            .iter()
            .find(|msg| Some(msg.number) == history.selected)
        else {
            ui.label(small(tr(
                "Un double-clic ouvre une copie indépendante du bloc.",
            )));
            return None;
        };
        let alias = format!("TCP #{} · {}", msg.number, msg.peer);
        ui.horizontal_wrapped(|ui| {
            open |= ui.button(tr("Ouvrir en lecture seule")).clicked();
            ui.label(&alias);
        });
        open.then(|| read_only(alias, &msg.data))
    }
}
