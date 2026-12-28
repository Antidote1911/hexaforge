use super::*;
use crate::{
    cli::Startup,
    config,
    interface::{Language, tr},
    locations,
    services::Settings,
    theme::{self, colors, logo, mono, small},
};
use eframe::egui::*;
use std::time::Duration;
mod form;

#[derive(Clone, Copy)]
enum Action {
    Open,
    Apply,
    Undo,
    Redo,
    Save,
    SaveAs,
    Close,
}

struct Editor {
    language: Language,
    loading: Option<Job<Model>>,
    model: Option<Model>,
    file: Option<PathBuf>,
    session: Option<Box<Session>>,
    task: Option<Job<Done>>,
    form: form::Form,
    confirm: Option<Action>,
    message: String,
    failed: bool,
    exit: bool,
    saving: bool,
}

pub(crate) fn run(startup: Startup, launch: Launch) -> eframe::Result {
    let options = eframe::NativeOptions {
        #[cfg(target_os = "linux")]
        event_loop_builder: startup.display_hook(),
        viewport: ViewportBuilder::default()
            .with_title(tr("Éditeur de sauvegardes — HexaForge"))
            .with_inner_size([942., 596.])
            .with_min_inner_size([640., 410.]),
        ..Default::default()
    };
    eframe::run_native(
        "HexaForge",
        options,
        Box::new(move |cc| {
            theme::setup(&cc.egui_ctx);
            let zoom = startup.scaling.unwrap_or_else(|| {
                config::path("appearance.json")
                    .and_then(|path| config::load::<theme::Preferences>(&path))
                    .map(|s| s.zoom_factor())
                    .unwrap_or(1.)
            });
            cc.egui_ctx.set_zoom_factor(zoom);
            let language = startup.language.unwrap_or_else(|| {
                let mut views = crate::views::Views::default();
                let _ = views.load();
                views.language()
            });
            let _ = locations::load();
            let settings = match &launch.source {
                Source::Gist(_) => Settings::load(),
                Source::File(_) => Ok(Settings::Offline),
            };
            Ok(Box::new(Editor {
                language,
                loading: Some(Job::spawn(move |_| launch.source.load(settings))),
                model: None,
                file: launch.file,
                session: None,
                task: None,
                form: Default::default(),
                confirm: None,
                message: String::new(),
                failed: false,
                exit: false,
                saving: false,
            }))
        }),
    )
}

impl Editor {
    fn error(&mut self, e: io::Error) {
        self.message = e.to_string();
        self.failed = true;
    }
    fn open(&mut self, path: PathBuf) {
        let model = self.model.clone().unwrap();
        self.task = Some(Job::spawn(move |progress| {
            model.open(&path, progress).map(|s| Done::Open(Box::new(s)))
        }));
    }
    fn poll(&mut self) -> io::Result<()> {
        if let Some(result) = Job::poll(&mut self.loading) {
            let model = result?;
            let local = model.remote.is_none();
            self.model = Some(model);
            if local && let Some(path) = self.file.take() {
                self.open(path);
            }
        }
        if let Some(result) = Job::poll(&mut self.task) {
            self.saving = false;
            let done = result?;
            let notice = match done {
                Done::Open(session) => {
                    self.session = Some(session);
                    self.form = Default::default();
                    tr("Sauvegarde ouverte")
                }
                other => {
                    let saved = matches!(other, Done::Save(..));
                    self.session.as_mut().unwrap().commit(other)?;
                    if saved {
                        tr("Sauvegarde enregistrée")
                    } else {
                        tr("Modification validée en mémoire")
                    }
                }
            };
            self.form.refresh(self.session.as_ref().unwrap());
            self.failed = false;
            self.message = tr(notice).into();
        }
        Ok(())
    }
    fn changed(&self) -> bool {
        self.form.changed() || self.session.as_ref().is_some_and(|s| s.doc.dirty())
    }
    fn perform(&mut self, action: Action, confirmed: bool, ctx: &Context) -> io::Result<()> {
        if self.task.is_some() || self.loading.is_some() {
            return Ok(());
        }
        if !confirmed
            && (matches!(action, Action::Close | Action::Open) && self.changed()
                || matches!(action, Action::Save) && !self.form.changed())
        {
            self.confirm = Some(action);
            return Ok(());
        }
        self.message.clear();
        self.failed = false;
        if matches!(action, Action::Close) {
            self.exit = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return Ok(());
        }
        if matches!(action, Action::Open) {
            if let Some(path) = self
                .file
                .take()
                .or_else(|| locations::OpenRaw.dialog().pick_file())
            {
                self.open(path);
            }
            return Ok(());
        }
        let Some(s) = self.session.as_ref() else {
            return Ok(());
        };
        let model = self.model.clone().unwrap();
        if self.form.changed() && !matches!(action, Action::Apply) {
            return Err(io::Error::other(tr(
                "Appliquez ou abandonnez la saisie en cours.",
            )));
        }
        self.task = Some(match action {
            Action::Apply => {
                s.validate(model, s.proposal(self.form.selected, &self.form.input)?)?
            }
            Action::Undo | Action::Redo => {
                let index = s.doc.history_index();
                let target = if matches!(action, Action::Undo) {
                    index.saturating_sub(1)
                } else {
                    index + 1
                };
                if index == target || target >= s.doc.history_len() {
                    return Ok(());
                }
                s.validate(model, Update::Restore(target))?
            }
            Action::Save | Action::SaveAs => {
                let path = if matches!(action, Action::SaveAs) {
                    let mut dialog = locations::Save.dialog();
                    if let Some(folder) = s.doc.path().and_then(Path::parent) {
                        dialog = dialog.set_directory(folder);
                    }
                    let Some(path) = dialog.save_file() else {
                        return Ok(());
                    };
                    Some(path)
                } else {
                    None
                };
                let task = s.save(model, path)?;
                self.saving = true;
                task
            }
            _ => unreachable!(),
        });
        Ok(())
    }
    fn preview(&self, ui: &mut Ui) -> Option<Action> {
        let model = self.model.as_ref()?;
        let mut action = None;
        ui.heading(model.path.file_name().unwrap_or_default().to_string_lossy());
        if let Some(id) = &model.remote {
            ui.label(mono(format!("Gist · {id}"), colors().accent));
            ui.label(tr(
                "Vérifiez le modèle avant de l’appliquer. La sauvegarde reste sur cet ordinateur.",
            ));
        }
        if let Some(file) = &self.file {
            ui.label(small(file.to_string_lossy()));
        }
        ui.add_space(8.);
        let button = if self.file.is_some() {
            tr("Appliquer à cette sauvegarde")
        } else {
            tr("Choisir une sauvegarde…")
        };
        if ui.button(tr(button)).clicked() {
            action = Some(Action::Open);
        }
        ui.add_space(12.);
        ScrollArea::both().show(ui, |ui| {
            ui.add(
                Label::new(mono(&*model.code, colors().text))
                    .extend()
                    .selectable(true),
            );
        });
        action
    }
}

impl eframe::App for Editor {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let _language = self.language.enter();
        if let Err(e) = self.poll() {
            self.error(e);
        }
        let busy = self.task.is_some() || self.loading.is_some();
        let mut action = None;
        let mut confirmed = false;
        if ui.input(|i| i.viewport().close_requested())
            && !self.exit
            && (self.changed() || self.saving)
        {
            ui.ctx().send_viewport_cmd(ViewportCommand::CancelClose);
            if !busy {
                self.confirm = Some(Action::Close);
            }
        }
        if busy {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        let blocked = busy || self.confirm.is_some();
        if !blocked && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q)) {
            action = Some(Action::Close);
        }
        Panel::top("save-tools")
            .frame(theme::strip(colors().panel))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    logo(ui);
                    ui.strong(tr("Éditeur de sauvegardes"));
                    if let Some(s) = &self.session {
                        ui.separator();
                        ui.add_enabled_ui(!blocked, |ui| {
                            if ui.button(tr("Ouvrir…")).clicked() {
                                action = Some(Action::Open);
                            }
                            let shortcut =
                                |key| ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, key));
                            let undo = !blocked && !self.form.changed() && shortcut(Key::Z);
                            let redo = !blocked && !self.form.changed() && shortcut(Key::Y);
                            let save = !blocked && shortcut(Key::S);
                            if ui
                                .add_enabled(
                                    s.doc.undo_edit().is_some(),
                                    Button::new(tr("Annuler")),
                                )
                                .on_hover_text("Ctrl+Z")
                                .clicked()
                                || undo
                            {
                                action = Some(Action::Undo);
                            }
                            if ui
                                .add_enabled(
                                    s.doc.redo_edit().is_some(),
                                    Button::new(tr("Rétablir")),
                                )
                                .on_hover_text("Ctrl+Y")
                                .clicked()
                                || redo
                            {
                                action = Some(Action::Redo);
                            }
                            if ui.button(tr("Enregistrer sous…")).clicked() {
                                action = Some(Action::SaveAs);
                            }
                            if ui
                                .add_enabled(s.doc.dirty(), Button::new(tr("Enregistrer")))
                                .on_hover_text("Ctrl+S")
                                .clicked()
                                || s.doc.dirty() && save
                            {
                                action = Some(Action::Save);
                            }
                        });
                    }
                });
            });
        Panel::bottom("save-state")
            .frame(theme::strip(colors().panel))
            .show(ui, |ui| {
                if let Some(pending) = self.confirm {
                    let overwrite = matches!(pending, Action::Save);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            colors().warning,
                            tr(if overwrite {
                                "Remplacer la sauvegarde ouverte ?"
                            } else {
                                "Abandonner les modifications en cours ?"
                            }),
                        );
                        if ui
                            .button(tr(if overwrite { "Remplacer" } else { "Abandonner" }))
                            .clicked()
                        {
                            self.confirm = None;
                            action = Some(pending);
                            confirmed = true;
                        }
                        if ui.button(tr("Annuler")).clicked()
                            || ui.input(|i| i.key_pressed(Key::Escape))
                        {
                            self.confirm = None;
                        }
                    });
                } else if busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr(if self.saving {
                            "Enregistrement…"
                        } else {
                            "Lecture et validation…"
                        }));
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        if let Some(s) = &self.session {
                            if s.doc.dirty() {
                                ui.colored_label(colors().warning, tr("Non enregistré"));
                                ui.separator();
                            }
                            if !s.doc.capabilities().overwrite {
                                ui.label(tr("Lecture seule"));
                                ui.separator();
                            }
                        }
                        ui.add(
                            Label::new(RichText::new(&self.message).color(if self.failed {
                                colors().warning
                            } else {
                                colors().value
                            }))
                            .truncate(),
                        )
                        .on_hover_text(&self.message);
                    });
                }
            });
        CentralPanel::default()
            .frame(Frame::new().fill(colors().background).inner_margin(16))
            .show(ui, |ui| {
                ui.add_enabled_ui(!blocked, |ui| {
                    if let Some(s) = &self.session {
                        if self.form.show(ui, s, self.model.as_ref().unwrap()) {
                            action = Some(Action::Apply);
                        }
                    } else if let Some(a) = self.preview(ui) {
                        action = Some(a);
                    } else if self.failed {
                        ui.heading(tr("Impossible de charger le modèle"));
                        ui.label(&self.message);
                    }
                });
            });
        if let Some(a) = action
            && let Err(e) = self.perform(a, confirmed, ui.ctx())
        {
            self.error(e);
        }
    }
}
