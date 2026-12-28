use super::*;
use crate::interface::tr;
use crate::{
    App, secondary,
    tab::hex_string,
    theme::{colors, mono, small},
    transfer::format::Format,
};
use eframe::egui::*;

impl App {
    pub(crate) fn show_serial(&mut self, ctx: &Context, enabled: bool) {
        let tool = &mut self.serial_port;
        tool.poll();
        if tool.session.is_some() || tool.scan.is_some() {
            ctx.request_repaint_after(Duration::from_millis(55));
        }
        if !tool.open {
            return;
        }
        let mut open = true;
        let mut tab = None;
        secondary::tool(
            ctx,
            Id::unique("serial-console"),
            "Console série",
            &mut open,
            enabled,
            |window| window.default_size([870., 514.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(592.));
                ui.set_min_height(ui.available_height().min(384.));
                tool.settings(ui);
                ui.separator();
                if let Some(result) = tool.transcript(ui) {
                    tab = Some(result);
                }
                ui.separator();
                tool.sender(ui);
                if !tool.status.is_empty() {
                    ui.label(small(&tool.status));
                }
            },
        );
        if !open {
            tool.toggle();
        }
        if let Some(tab) = tab {
            self.comparison.close();
            self.add_tab(tab);
            self.message = tr("Réception ouverte en lecture seule").into();
        }
    }
}

pub(super) fn display(data: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut rendered = String::new();
    for chunk in data.utf8_chunks() {
        for c in chunk.valid().chars() {
            let symbol = match c {
                '\x03' => "⟨ETX⟩",
                '\x04' => "⟨EOT⟩",
                '\x1A' => "⟨SUB⟩",
                '\r' => "⟨CR⟩",
                '\n' => "⟨LF⟩",
                c if c.is_control() => {
                    rendered.extend(c.escape_debug());
                    continue;
                }
                c => {
                    rendered.push(c);
                    continue;
                }
            };
            rendered.push_str(symbol);
        }
        for b in chunk.invalid() {
            let _ = write!(rendered, "⟨{b:02X}⟩");
        }
    }
    rendered
}

fn combo<T: Copy + PartialEq>(
    ui: &mut Ui,
    title: &'static str,
    current: &mut T,
    choices: &[(T, &'static str)],
) {
    ui.label(tr(title));
    let selected = choices
        .iter()
        .find(|(value, _)| value == current)
        .map_or("—", |(_, s)| tr(s));
    ComboBox::from_id_salt(title)
        .width(62.)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            for &(value, label) in choices {
                ui.selectable_value(current, value, tr(label));
            }
        });
}

impl Tool {
    fn settings(&mut self, ui: &mut Ui) {
        let busy = self.session.is_some();
        let connected = self.session.as_ref().is_some_and(Session::connected);
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Console série"));
            if busy {
                let (color, state) = if connected {
                    (colors().value, tr("Connecté"))
                } else if self
                    .session
                    .as_ref()
                    .is_some_and(|s| s.job.cancel_requested())
                {
                    (colors().muted, tr("Fermeture…"))
                } else {
                    (colors().accent, tr("Ouverture…"))
                };
                ui.colored_label(color, tr(state));
            }
            if self.config.port == LOOP {
                ui.label(small(tr("Boucle locale · aucun périphérique ouvert")));
            } else {
                ui.label(small(tr(
                    "L’ouverture du port peut réinitialiser l’appareil.",
                )));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!busy, |ui| {
                ui.label(tr("Port"));
                ui.add(
                    TextEdit::singleline(&mut self.config.port)
                        .char_limit(96)
                        .desired_width(171.)
                        .font(TextStyle::Monospace),
                );
                ComboBox::from_id_salt("serial-port")
                    .width(104.)
                    .selected_text(tr("Choisir…"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.config.port,
                            LOOP.to_owned(),
                            tr("Boucle locale"),
                        );
                        for name in &self.ports {
                            ui.selectable_value(&mut self.config.port, name.clone(), name);
                        }
                    });
                if ui
                    .add_enabled(self.scan.is_none(), Button::new(tr("Détecter les ports")))
                    .clicked()
                {
                    self.scan = Some(Job::spawn(|_| platform::ports()));
                }
            });
            if busy {
                if ui.button(tr("Déconnecter")).clicked() {
                    self.stop();
                }
            } else if ui.button(tr("Connecter")).clicked() {
                self.start();
            }
        });
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Débit"));
                ComboBox::from_id_salt("serial-rate")
                    .width(88.)
                    .selected_text(self.config.rate.to_string())
                    .show_ui(ui, |ui| {
                        for &n in RATES {
                            ui.selectable_value(&mut self.config.rate, n, n.to_string());
                        }
                    });
                combo(
                    ui,
                    "Bits",
                    &mut self.config.bits,
                    &[(5, "5"), (6, "6"), (7, "7"), (8, "8")],
                );
                combo(
                    ui,
                    tr("Parité"),
                    &mut self.config.parity,
                    &[
                        (Parity::None, tr("Aucune")),
                        (Parity::Even, tr("Paire")),
                        (Parity::Odd, tr("Impaire")),
                        (Parity::Mark, tr("Marque")),
                        (Parity::Space, tr("Espace")),
                    ],
                );
                combo(
                    ui,
                    tr("Arrêt"),
                    &mut self.config.stop,
                    &[(Stop::One, "1"), (Stop::OneHalf, "1,5"), (Stop::Two, "2")],
                );
                ui.checkbox(&mut self.config.cts, "RTS/CTS");
            });
        });
    }

    fn transcript(&mut self, ui: &mut Ui) -> Option<Tab> {
        let mut tab = None;
        let mut h = self.history.lock().unwrap_or_else(|e| e.into_inner());
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                format!("RX {} o   TX {} o", h.received, h.sent),
                colors().value,
            ));
            ui.checkbox(&mut self.follow, tr("Défilement auto"));
            ui.checkbox(&mut self.hex, tr("Hexadécimal"));
            if ui.button(tr("Effacer")).clicked() {
                *h = History::default();
            }
            if ui
                .add_enabled(
                    h.rows.iter().any(|r| !r.output),
                    Button::new(tr("Ouvrir la réception")),
                )
                .clicked()
            {
                tab = h.tab();
            }
        });
        if h.dropped > 0 {
            ui.label(small(format!(
                "{} · {} o",
                tr("Début de l’historique retiré"),
                h.dropped
            )));
        }
        let height = (ui.available_height() - 115.).max(95.);
        Frame::new()
            .fill(colors().surface)
            .inner_margin(6.)
            .show(ui, |ui| {
                ScrollArea::both()
                    .id_salt("serial-rows")
                    .auto_shrink(false)
                    .max_height(height)
                    .stick_to_bottom(self.follow)
                    .show_rows(
                        ui,
                        ui.text_style_height(&TextStyle::Monospace),
                        h.rows.len().max(1),
                        |ui, range| {
                            if h.rows.is_empty() {
                                ui.label(small(tr(
                                    "Les octets reçus (RX) et envoyés (TX) apparaissent ici.",
                                )));
                            } else {
                                for index in range {
                                    let row = &h.rows[index];
                                    let text = if self.hex {
                                        hex_string(&row.data)
                                    } else {
                                        display(&row.data)
                                    };
                                    let (tag, color) = if row.output {
                                        ("TX", colors().accent)
                                    } else {
                                        ("RX", colors().value)
                                    };
                                    ui.add(
                                        Label::new(mono(format!("{tag}   {text}"), color))
                                            .extend()
                                            .selectable(true),
                                    );
                                }
                            }
                        },
                    );
            });
        tab
    }

    pub(super) fn message_bytes(&self) -> io::Result<Vec<u8>> {
        let mut bytes = if self.binary_input {
            Format::Hex.decode(&self.message)?
        } else {
            self.message.as_bytes().to_vec()
        };
        bytes.extend_from_slice(self.ending.as_bytes());
        if bytes.is_empty() || bytes.len() > MAX_SEND {
            return Err(io::Error::other(tr(
                "Message attendu entre 1 et 4 096 octets",
            )));
        }
        Ok(bytes)
    }

    fn sender(&mut self, ui: &mut Ui) {
        let Some(session) = self.session.as_ref().filter(|s| s.connected()) else {
            ui.label(small(tr(
                "Connectez un port ou choisissez la boucle locale pour essayer la console.",
            )));
            return;
        };
        let mut send = false;
        let mut control = None;
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.binary_input, tr("Saisie hex"));
            combo(
                ui,
                tr("Fin de ligne"),
                &mut self.ending,
                &[
                    ("", tr("Aucune")),
                    ("\n", "LF"),
                    ("\r", "CR"),
                    ("\r\n", "CRLF"),
                ],
            );
            for (name, byte) in [("EOT", 4), ("ETX", 3), ("SUB", 26)] {
                if ui.button(format!("{name} · {byte:02X}")).clicked() {
                    control = Some(byte);
                }
            }
        });
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(&mut self.message)
                    .desired_width((ui.available_width() - 111.).max(154.))
                    .char_limit(MAX_SEND * 3)
                    .font(TextStyle::Monospace)
                    .hint_text(if self.binary_input {
                        "48 46 01 D7 00"
                    } else {
                        tr("Message UTF-8")
                    }),
            );
            send = ui.button(tr("Envoyer")).clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if send {
                input.request_focus();
            }
        });
        if send || control.is_some() {
            let bytes = control.map_or_else(|| self.message_bytes(), |byte| Ok(vec![byte]));
            match bytes.and_then(|data| session.send(data)) {
                Ok(()) => {
                    if control.is_none() {
                        self.message.clear();
                    }
                    self.status.clear();
                }
                Err(e) => self.status = e.to_string(),
            }
        }
    }
}
