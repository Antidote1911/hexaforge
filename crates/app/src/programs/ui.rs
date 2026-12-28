use super::*;
use crate::{interface::tr, locations, secondary, theme::*};
use eframe::egui::*;

fn path_field(ui: &mut Ui, current: &mut PathBuf, folder: bool) {
    ui.horizontal(|ui| {
        let mut text = current.to_string_lossy().into_owned();
        if ui
            .add(
                TextEdit::singleline(&mut text)
                    .desired_width((ui.available_width() - 112.).max(100.)),
            )
            .changed()
        {
            *current = text.into();
        }
        if ui.button(tr("Parcourir…")).clicked() {
            let choice = if folder {
                locations::ProgramDirectory.dialog().pick_folder()
            } else {
                locations::ProgramFile.dialog().pick_file()
            };
            if let Some(path) = choice {
                *current = path;
            }
        }
    });
}

impl Program {
    fn edit(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(tr("Nom"));
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .char_limit(80)
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(4.);
        ui.label(tr("Exécutable"));
        path_field(ui, &mut self.executable, false);
        ui.label(tr("Dossier de travail facultatif"));
        let mut folder = self.directory.take().unwrap_or_default();
        path_field(ui, &mut folder, true);
        self.directory = (!folder.as_os_str().is_empty()).then_some(folder);
        ui.add_space(5.);
        ui.label(tr(
            "Arguments · une ligne par argument, sans guillemets ajoutés",
        ));
        ScrollArea::vertical()
            .id_salt("program-args")
            .max_height(102.)
            .show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut self.arguments)
                        .code_editor()
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .char_limit(32 << 10),
                );
            });
        ui.horizontal_wrapped(|ui| {
            for (code, label) in [
                ("%f", tr("Fichier")),
                ("%c", tr("Curseur")),
                ("%s", tr("Début")),
                ("%z", tr("Longueur")),
                ("%%", "%"),
            ] {
                if ui.small_button(format!("{code}  {}", tr(label))).clicked() {
                    if !self.arguments.is_empty() && !self.arguments.ends_with('\n') {
                        self.arguments.push('\n');
                    }
                    self.arguments.push_str(code);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.hex, tr("Valeurs hexadécimales"));
            ui.checkbox(&mut self.displayed, tr("Ajouter la base aux positions"));
        });
    }

    fn preview(&self, ui: &mut Ui, tab: &Tab) -> bool {
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("ARGUMENTS TRANSMIS")));
            ui.strong(tab.title());
        });
        if tab.doc.dirty() && tab.source_path().is_some() {
            ui.colored_label(
                colors().warning,
                tr("L’application externe lit la version sur disque."),
            );
        }
        match self.expand(tab) {
            Ok(args) => {
                if args.is_empty() {
                    ui.label(small(tr("Aucun argument")));
                }
                let line = ui.text_style_height(&TextStyle::Monospace);
                ScrollArea::both()
                    .id_salt("program-preview")
                    .max_height(5. * line + 8.)
                    .show(ui, |ui| {
                        ui.spacing_mut().interact_size.y = line;
                        ui.spacing_mut().item_spacing.y = 2.;
                        for (i, arg) in args.iter().enumerate() {
                            ui.horizontal(|ui| {
                                ui.label(mono(format!("{:>2}", i + 1), colors().muted));
                                if arg.is_empty() {
                                    ui.label(small(tr("Argument vide")));
                                } else {
                                    ui.add(
                                        Label::new(mono(arg.to_string_lossy(), colors().value))
                                            .extend()
                                            .selectable(true),
                                    );
                                }
                            });
                        }
                    });
                true
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                false
            }
        }
    }
}

impl Programs {
    fn list(&mut self, ui: &mut Ui) {
        let items = &mut self.draft.0;
        ui.horizontal_wrapped(|ui| {
            if let Some(p) = items.get(self.selected) {
                ComboBox::from_id_salt("program-list")
                    .width(208.)
                    .selected_text(&p.name)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (i, item) in items.iter().enumerate() {
                            ui.selectable_value(&mut self.selected, i, &item.name);
                        }
                    });
            }
            if ui
                .add_enabled(items.len() < MAX_PROGRAMS, Button::new(tr("Nouveau")))
                .clicked()
            {
                let name = (1..)
                    .map(|i| format!("{} {i}", tr("Programme")))
                    .find(|name| !items.iter().any(|p| p.name == *name))
                    .unwrap();
                self.selected = items.len();
                items.push(Program {
                    name,
                    arguments: "%f".into(),
                    ..Default::default()
                });
                self.error.clear();
            }
            if ui
                .add_enabled(self.selected > 0, Button::new(tr("Monter")))
                .clicked()
            {
                items.swap(self.selected, self.selected - 1);
                self.selected -= 1;
            }
            if ui
                .add_enabled(
                    self.selected + 1 < items.len(),
                    Button::new(tr("Descendre")),
                )
                .clicked()
            {
                items.swap(self.selected, self.selected + 1);
                self.selected += 1;
            }
            if ui
                .add_enabled(!items.is_empty(), Button::new(tr("Retirer")))
                .clicked()
            {
                items.remove(self.selected);
                self.selected = self.selected.min(items.len().saturating_sub(1));
                self.error.clear();
            }
        });
    }

    fn body(&mut self, ui: &mut Ui, tab: &Tab) {
        self.list(ui);
        ui.separator();
        let mut valid = false;
        if let Some(p) = self.draft.0.get_mut(self.selected) {
            ui.push_id(self.selected, |ui| {
                p.edit(ui);
                valid = p.preview(ui, tab) && !p.executable.as_os_str().is_empty();
            });
        } else {
            ui.label(tr("Ajoutez un programme pour lui transmettre le fichier et les positions de l’onglet actif."));
        }
        ui.add_space(5.);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let changed = self.saved != self.draft;
            if ui
                .add_enabled(changed, Button::new(tr("Enregistrer")))
                .clicked()
            {
                match self.save() {
                    Ok(()) => {
                        self.error.clear();
                        self.notice = tr("Programmes enregistrés").into();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
            if ui
                .add_enabled(changed, Button::new(tr("Rétablir la liste")))
                .clicked()
            {
                self.revert();
            }
            if ui
                .add_enabled(valid, Button::new(tr("Lancer")).fill(colors().selection))
                .clicked()
            {
                self.error.clear();
                if let Err(e) = self.launch(tab) {
                    self.error = e.to_string();
                }
            }
        });
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        } else if !self.notice.is_empty() {
            ui.label(mono(&self.notice, colors().value));
        }
    }

    pub fn show(&mut self, ctx: &Context, tab: &Tab, enabled: bool, message: &mut String) {
        self.poll(ctx, message);
        let mut open = self.open;
        secondary::tool(
            ctx,
            Id::unique("external-programs"),
            "Programmes externes",
            &mut open,
            enabled,
            |window| window.default_size([600., 610.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(404.));
                ui.set_min_height(ui.available_height().min(370.));
                ScrollArea::vertical()
                    .id_salt("program-body")
                    .show(ui, |ui| self.body(ui, tab));
            },
        );
        self.open = open;
    }
}
