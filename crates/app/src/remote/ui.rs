use super::*;
use crate::interface::tr;
use crate::{
    secondary,
    theme::{colors, mono, small},
};
use eframe::egui::*;

impl Tool {
    pub(super) fn show(&mut self, ctx: &Context, enabled: bool, online: bool) -> bool {
        let mut open = self.open;
        let mut settings = false;
        secondary::tool(
            ctx,
            Id::unique("remote-file"),
            "Fichier distant SSH / SFTP",
            &mut open,
            enabled,
            |w| w.default_size([805., 535.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(560.));
                ui.set_min_height(ui.available_height().min(350.));
                ui.horizontal_wrapped(|ui| {
                    ui.heading(tr("Fichier distant"));
                    ui.label(small(tr("Lecture seule · 512 Mio maximum")));
                    if !online {
                        ui.colored_label(colors().warning, tr("Hors ligne"));
                        settings |= ui.button(tr("Réglages des services…")).clicked();
                    }
                });
                ui.label(small(tr("OpenSSH utilise les hôtes déjà vérifiés et votre authentification habituelle sans invite de mot de passe.")));
                ui.label(small(tr("La connexion suit la configuration SSH de votre système. Le proxy HTTP de l’application ne s’applique pas.")));
                ui.separator();
                let busy = self.job.is_some();
                let mut action = None;
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let changing = ui
                            .selectable_value(&mut self.mode, Mode::Browse, tr("Parcourir en SFTP"))
                            .changed();
                        if ui
                            .selectable_value(
                                &mut self.mode,
                                Mode::Direct,
                                tr("Lecture SSH directe"),
                            )
                            .changed()
                            || changing
                        {
                            self.clear();
                            self.path.clear();
                        }
                    });
                    ui.add_space(5.);
                    let mut changed = false;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Hôte"));
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut self.endpoint.host)
                                    .hint_text(tr("Serveur ou alias"))
                                    .desired_width(214.),
                            )
                            .changed();
                        ui.label(tr("Utilisateur"));
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut self.endpoint.user)
                                    .hint_text(tr("Par défaut"))
                                    .desired_width(134.),
                            )
                            .changed();
                        ui.label(tr("Port"));
                        changed |= ui
                            .add(
                                TextEdit::singleline(&mut self.endpoint.port)
                                    .hint_text(tr("Auto"))
                                    .desired_width(62.),
                            )
                            .changed();
                    });
                    if changed {
                        self.clear();
                    }
                    let browse = self.mode == Mode::Browse;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr(if browse { "Dossier" } else { "Fichier" }));
                        let w = (ui.available_width() - 156.).max(200.);
                        let input = ui.add(
                            TextEdit::singleline(&mut self.path)
                                .desired_width(w)
                                .hint_text(if browse {
                                    "."
                                } else {
                                    tr("/dossier/mesures.bin")
                                }),
                        );
                        if input.changed() {
                            self.clear();
                        }
                        let ready = online
                            && !self.endpoint.host.trim().is_empty()
                            && (browse || !self.path.is_empty());
                        let label = if !browse {
                            tr("Ouvrir")
                        } else if self.folder.is_some() {
                            tr("Actualiser")
                        } else {
                            tr("Parcourir")
                        };
                        let click = ui.add_enabled(ready, Button::new(tr(label))).clicked();
                        if click
                            || (ready
                                && input.lost_focus()
                                && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            action = Some(if browse {
                                Action::List(if self.path.is_empty() {
                                    ".".into()
                                } else {
                                    self.path.clone()
                                })
                            } else {
                                Action::Open(self.path.clone(), Mode::Direct)
                            });
                        }
                    });
                });
                if let Some(percent) = self.job.as_ref().map(Job::percent) {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        if self.mode == Mode::Browse && self.selected.is_none() {
                            ui.label(tr("Lecture du dossier…"));
                        } else {
                            ui.label(format!("{} · {} %", tr("Lecture distante"), percent));
                        }
                        if ui
                            .add_enabled(!self.canceled, Button::new(tr("Annuler")))
                            .clicked()
                        {
                            self.cancel();
                        }
                    });
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                ui.separator();
                if self.mode == Mode::Direct {
                    ui.label(tr("Indiquez le chemin exact sur un serveur POSIX. Seul le fichier choisi sera lu. Les liens symboliques sont refusés."));
                } else if self.folder.is_some() {
                    ui.add_enabled_ui(!busy && online, |ui| self.browser(ui, &mut action));
                } else {
                    ui.label(small(tr(
                        "Laissez le dossier vide pour commencer dans votre répertoire distant.",
                    )));
                }
                if let Some(action) = action {
                    self.start(action, online);
                }
            },
        );
        self.open = open;
        if !open {
            self.close();
        }
        settings
    }

    fn browser(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let Some(folder) = self.folder.as_deref() else {
            return;
        };
        let mut activate = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(folder != "/", Button::new(tr("Dossier parent")))
                .clicked()
            {
                *action = Some(Action::List(parent(folder)));
            }
            if ui
                .add(
                    TextEdit::singleline(&mut self.filter)
                        .hint_text(tr("Filtrer les noms"))
                        .desired_width(231.),
                )
                .changed()
            {
                self.selected = None;
            }
            let selected = self.selected.and_then(|i| self.entries.get(i));
            let directory = selected.is_some_and(|e| e.kind == FileKind::Directory);
            activate = ui
                .add_enabled(
                    selected.is_some(),
                    Button::new(tr(if directory {
                        "Ouvrir le dossier"
                    } else {
                        "Ouvrir la copie"
                    })),
                )
                .clicked();
        });
        let filter = self.filter.to_lowercase();
        let indices: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| filter.is_empty() || e.name.to_lowercase().contains(&filter))
            .map(|(i, _)| i)
            .collect();
        ui.label(small(format!(
            "{} / {}  ·  {}",
            indices.len(),
            self.entries.len(),
            tr("Dossiers et fichiers")
        )));
        let height = ui.available_height().max(100.);
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .show_rows(ui, 24., indices.len(), |ui, range| {
                for &i in &indices[range] {
                    let item = &self.entries[i];
                    let kind = match item.kind {
                        FileKind::Directory => tr("Dossier"),
                        FileKind::Regular => tr("Fichier"),
                        FileKind::Link => tr("Lien"),
                        FileKind::Other => tr("Autre"),
                    };
                    let allowed = item.kind == FileKind::Directory
                        || item.kind == FileKind::Regular
                            && item.size.is_some_and(|n| n <= MAX_SIZE);
                    ui.horizontal(|ui| {
                        ui.add_sized([83., 24.], Label::new(small(tr(kind))));
                        let width = (ui.available_width() - 156.).max(85.);
                        let row = ui
                            .add_enabled(
                                allowed,
                                Button::selectable(self.selected == Some(i), &item.name)
                                    .min_size(vec2(width, 24.))
                                    .truncate(),
                            )
                            .on_hover_text(&item.name);
                        if row.clicked() {
                            self.selected = Some(i);
                        }
                        if row.double_clicked() {
                            self.selected = Some(i);
                            activate = true;
                        }
                        if let Some(size) = item.size
                            && item.kind == FileKind::Regular
                        {
                            ui.label(mono(
                                format!("{size} o"),
                                if allowed {
                                    colors().muted
                                } else {
                                    colors().warning
                                },
                            ));
                        }
                    });
                }
            });
        if activate && let Some(entry) = self.selected.and_then(|i| self.entries.get(i)) {
            let path = join(folder, &entry.name);
            *action = Some(if entry.kind == FileKind::Directory {
                Action::List(path)
            } else {
                Action::Open(path, Mode::Browse)
            });
        }
    }
}
