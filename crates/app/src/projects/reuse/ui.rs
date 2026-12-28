use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{theme::*, widgets};
use eframe::egui::*;

impl Transfer {
    fn choose(&mut self, path: PathBuf) {
        self.name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into();
        self.target = Some(path);
        self.error.clear();
    }
    fn form(&mut self, ui: &mut Ui, s: &Session) {
        if let Origin::Detached(i) = self.origin {
            let mut selected = i;
            ComboBox::from_id_salt("detached-analysis")
                .width(ui.available_width())
                .selected_text(format!("{}   ·   {}", i + 1, s.data.detached[i].name))
                .show_ui(ui, |ui| {
                    for (n, item) in s.data.detached.iter().enumerate() {
                        ui.selectable_value(
                            &mut selected,
                            n,
                            format!("{}   ·   {}", n + 1, item.name),
                        );
                    }
                });
            if selected != i {
                self.origin = Origin::Detached(selected);
                self.error.clear();
            }
        }
        let Ok(a) = s.data.analysis(self.origin) else {
            return;
        };
        if let Origin::Member(i) = self.origin {
            ui.label(small(tr("Source du projet")));
            let path = s.data.members[i].path.display().to_string();
            ui.add(Label::new(mono(&path, colors().accent)).truncate())
                .on_hover_text(path);
        }
        if let Some(view) = &a.view {
            let (offset, anchor, locked) = view.position();
            ui.horizontal_wrapped(|ui| {
                ui.label(small("Position"));
                ui.label(mono(format!("0x{offset:08X}"), colors().value));
                if let Some(at) = anchor {
                    let len = at.abs_diff(offset).saturating_add(1);
                    ui.label(small(if len == 1 {
                        tr("Sélection de 1 octet").into()
                    } else {
                        say!("Sélection de {len} octets" => "{len} bytes selected")
                    }));
                }
                if locked {
                    ui.label(small(tr("Lecture seule")));
                }
                if !a.group.is_empty() {
                    ui.label(small(say!("Groupe   {}" => "Group   {}", a.group)));
                }
            });
        }
        if let Some((i, model)) = a.peer {
            let kind = if model {
                tr("Cible associée")
            } else {
                tr("Modèle associé")
            };
            let path = s.data.members[i].path.display();
            ui.label(small(format!("{kind}   {path}")));
            ui.label(small(tr(
                "Le modèle attendra une exécution explicite par F5.",
            )));
        }
        ui.separator();
        let same = self.original;
        if !same {
            ui.strong(tr("Fichier cible"));
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Choisir un fichier…")).clicked()
                    && let Some(path) = crate::locations::Target.dialog().pick_file()
                {
                    self.choose(path);
                }
                ui.menu_button(tr("Sources du projet"), |ui| {
                    ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                        let mut any = false;
                        for (i, m) in s.data.members.iter().enumerate() {
                            if self.origin == Origin::Member(i)
                                || a.peer.is_some_and(|(j, _)| i == j)
                                || m.mapped != a.mapped
                            {
                                continue;
                            }
                            any = true;
                            let name = m.path.file_name().unwrap_or_default().to_string_lossy();
                            if ui
                                .button(name.as_ref())
                                .on_hover_text(m.path.display().to_string())
                                .clicked()
                            {
                                self.choose(m.path.clone());
                                ui.close();
                            }
                        }
                        if !any {
                            ui.label(small(tr("Aucune autre source compatible")));
                        }
                    });
                });
            });
            if let Some(path) = &self.target {
                let name = path.display().to_string();
                ui.add(Label::new(mono(&name, colors().accent)).truncate())
                    .on_hover_text(name);
            }
            ui.checkbox(
                &mut self.copy,
                tr("Copier d’abord le fichier cible dans le dossier du projet"),
            );
        }
        if self.copy {
            let folder = s.path.parent().unwrap_or(Path::new(""));
            ui.label(small(
                say!("Nom de la copie dans {}" => "Name of the copy in {}", folder.display()),
            ));
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .char_limit(255)
                    .desired_width(f32::INFINITY)
                    .hint_text(tr("Nom de fichier libre")),
            );
            ui.label(small(tr(
                "La copie sera ajoutée au projet. Le fichier original restera à son emplacement.",
            )));
        } else if let Some(path) = &self.target
            && s.data.find(path, a.mapped).is_some()
        {
            ui.colored_label(
                colors().warning,
                tr("La vue actuelle de cette source sera remplacée. Ses octets resteront intacts."),
            );
        }
        if matches!(self.origin, Origin::Detached(_)) {
            ui.separator();
            ui.checkbox(
                &mut self.keep,
                tr("Conserver aussi l’analyse détachée pour la réutiliser"),
            );
        }
    }
    fn submit(&self, ui: &mut Ui) -> bool {
        ui.separator();
        let label = if self.original {
            tr("Copier et ouvrir")
        } else if matches!(self.origin, Origin::Detached(_)) && !self.keep {
            tr("Réassocier l’analyse")
        } else {
            tr("Appliquer l’analyse")
        };
        let ready = self.target.is_some() && (!self.copy || !self.name.trim().is_empty());
        ui.add_enabled(ready, Button::new(label)).clicked()
    }
}

impl App {
    pub fn project_reuse_modal(&mut self, ctx: &Context) {
        let Some(mut transfer) = self.projects.reuse.take() else {
            return;
        };
        if let Some(result) = Job::poll(&mut transfer.job) {
            match result.and_then(|loaded| self.accept_view(loaded)) {
                Ok(()) => return,
                Err(e) => transfer.error = e.to_string(),
            }
        }
        let Some(s) = self.projects.current.as_ref() else {
            return;
        };
        let mut start = false;
        let mut close = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("project-reuse"),
            tr("Réutiliser une analyse"),
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(340., 575.));
                ui.set_max_height((ctx.content_rect().height() - 60.).max(250.));
                ui.horizontal(|ui| {
                    ui.heading(match transfer.origin {
                        Origin::Detached(_) => tr("Analyses détachées"),
                        Origin::Member(_) if transfer.original => {
                            tr("Copier le fichier dans le projet")
                        }
                        Origin::Member(_) => tr("Appliquer l’analyse à un autre fichier"),
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(transfer.job.is_none(), Button::new(tr("Fermer")))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.separator();
                if let Some(job) = &transfer.job {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Préparation de la cible"), job));
                    ctx.request_repaint_after(Duration::from_millis(40));
                } else {
                    ScrollArea::vertical()
                        .max_height((ctx.content_rect().height() - 138.).max(120.))
                        .show(ui, |ui| {
                            transfer.form(ui, s);
                        });
                    if !transfer.error.is_empty() {
                        ui.colored_label(colors().warning, &transfer.error);
                    }
                    start = transfer.submit(ui);
                }
            },
        );
        if close || modal.should_close() {
            if let Some(job) = &transfer.job {
                job.cancel();
            } else {
                return;
            }
        } else if start {
            match self.reuse_plan(&transfer) {
                Ok(plan) => {
                    transfer.error.clear();
                    transfer.job = Some(Job::blocking(
                        tr("Réutilisation de l’analyse"),
                        move |progress| plan.read(progress),
                    ));
                }
                Err(e) => transfer.error = e.to_string(),
            }
        }
        self.projects.reuse = Some(transfer);
    }
}
