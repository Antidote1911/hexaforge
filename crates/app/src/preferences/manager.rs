use super::{
    Files, Options,
    exchange::{Archive, Group, Selection, Values},
};
use crate::interface::say;
use crate::interface::tr;
use crate::{App, config, locations, theme::*};
use eframe::egui::*;
use std::{io, path::PathBuf};

enum Request {
    Apply,
    Export,
    Import,
    Reset,
    Confirm,
}

enum Pending {
    Import(PathBuf, Archive),
    Reset,
}

pub(crate) struct Manager {
    page: u8,
    paths: locations::Settings,
    network: crate::services::Editor,
    dialogs: locations::Dialogs,
    files: Options,
    selected: Selection,
    pending: Option<Pending>,
    /// Waiting for the confirmation of a full reset.
    full: bool,
    notice: String,
    error: String,
}

impl Manager {
    pub(crate) fn services(app: &App) -> Self {
        Self {
            page: 3,
            ..Self::new(&app.files, &app.services)
        }
    }

    pub fn new(files: &Files, services: &crate::services::Settings) -> Self {
        Self {
            page: 0,
            paths: locations::settings(),
            dialogs: Default::default(),
            files: files.options().clone(),
            network: crate::services::Editor::new(services),
            selected: Group::ALL.iter().copied().collect(),
            pending: None,
            full: false,
            notice: String::new(),
            error: String::new(),
        }
    }

    fn folders(&mut self, ui: &mut Ui) {
        ui.label(small(tr("EMPLACEMENTS LOCAUX")));
        locations::folder(
            ui,
            tr("Copies de sécurité"),
            &mut self.files.directory,
            tr("À côté du fichier"),
        );
        ui.checkbox(
            &mut self.files.backup,
            tr("Créer une copie de sécurité avant le remplacement"),
        );
        locations::folder(
            ui,
            tr("Cache temporaire"),
            &mut self.files.cache.directory,
            tr("Dossier temporaire du système"),
        );
        self.paths.paths(ui);
    }

    fn transfer(&mut self, ui: &mut Ui) {
        let available: Selection = match &self.pending {
            Some(Pending::Import(path, archive)) => {
                ui.add(Label::new(mono(path.display().to_string(), colors().accent)).truncate())
                    .on_hover_text(path.display().to_string());
                ui.label(tr("Choisissez les groupes du fichier à appliquer. Les options locales des groupes cochés seront remplacées."));
                archive.groups.keys().copied().collect()
            }
            Some(Pending::Reset) => {
                ui.colored_label(
                    colors().warning,
                    tr("Rétablir les valeurs par défaut des groupes cochés ?"),
                );
                self.selected.clone()
            }
            None => {
                ui.label(tr(
                    "Échangez les préférences appliquées ou rétablissez leurs valeurs par défaut.",
                ));
                Group::ALL.iter().copied().collect()
            }
        };
        if !matches!(self.pending, Some(Pending::Reset)) {
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(tr("Tout cocher")).clicked() {
                    self.selected.clone_from(&available);
                }
                if ui.small_button(tr("Tout décocher")).clicked() {
                    self.selected.clear();
                }
                ui.label(small(say!(
                    "{} / {} groupes" => "{} / {} groups",
                    self.selected.len(),
                    available.len()
                )));
            });
        }
        let columns = if ui.available_width() < 520. { 1 } else { 2 };
        ui.columns(columns, |parts| {
            let count = available.len().div_ceil(columns).max(1);
            for (i, group) in available.into_iter().enumerate() {
                let col = &mut parts[i / count];
                let mut checked = self.selected.contains(&group);
                if col
                    .add_enabled(
                        !matches!(self.pending, Some(Pending::Reset)),
                        Checkbox::new(&mut checked, group.label()),
                    )
                    .changed()
                {
                    if checked {
                        self.selected.insert(group);
                    } else {
                        self.selected.remove(&group);
                    }
                }
            }
        });
        ui.separator();
        ui.label(small(tr("Le JSON peut contenir des chemins locaux et une adresse de proxy. Les historiques, documents, signets, favoris de fichiers et journaux de récupération restent locaux.")));
        ui.label(small(tr("Les profils de fichier s’appliquent aux prochaines ouvertures. Importez uniquement un fichier de confiance.")));
        if self.pending.is_none() {
            self.full_reset(ui);
        }
    }

    fn full_reset(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(small(tr("TOUT REMETTRE À NEUF")));
        if !config::reset::available() {
            ui.label(tr("Indisponible en mode de secours."));
            return;
        }
        let dir = match config::path("") {
            Ok(dir) => dir,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return;
            }
        };
        let mut change = None;
        if config::reset::planned(&dir) {
            ui.colored_label(
                colors().warning,
                tr("Réinitialisation prévue. Fermez toutes les fenêtres d’HexaForge, puis relancez-le."),
            );
            if ui.button(tr("Annuler la réinitialisation")).clicked() {
                change = Some(false);
            }
        } else if self.full {
            ui.colored_label(
                colors().warning,
                tr("Au prochain démarrage, réglages, signets, points d’arrêt, favoris, autorisations, extensions, thèmes et modèles installés seront mis de côté dans un dossier d’archive. Vos documents et les journaux de récupération ne changent pas."),
            );
            ui.horizontal(|ui| {
                if ui.button(tr("Retour")).clicked() {
                    self.full = false;
                }
                if ui
                    .add(Button::new(tr("Confirmer")).fill(colors().selection))
                    .clicked()
                {
                    change = Some(true);
                }
            });
        } else {
            ui.label(tr("Retrouvez HexaForge comme à la première installation. L’ancien profil est archivé, pas effacé."));
            if ui.button(tr("Tout réinitialiser…")).clicked() {
                self.full = true;
            }
        }
        if let Some(enabled) = change {
            self.full = false;
            self.error = config::reset::plan(&dir, enabled)
                .err()
                .map_or_else(String::new, |e| e.to_string());
        }
    }

    fn controls(
        &mut self,
        ui: &mut Ui,
        modified: bool,
        request: &mut Option<Request>,
        close: &mut bool,
    ) {
        if self.page != 2 {
            let mut apply = false;
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    crate::settings::buttons(ui, modified, &mut apply, close);
                });
            });
            if apply {
                *request = Some(Request::Apply);
            }
            return;
        }
        let any = !self.selected.is_empty();
        ui.horizontal_wrapped(|ui| {
            if let Some(pending) = &self.pending {
                let reset = matches!(pending, Pending::Reset);
                if ui.button(tr("Retour")).clicked() {
                    self.pending = None;
                    self.error.clear();
                }
                let button = if reset {
                    tr("Confirmer la réinitialisation")
                } else {
                    tr("Appliquer l’import")
                };
                if ui
                    .add_enabled(any, Button::new(button).fill(colors().selection))
                    .clicked()
                {
                    *request = Some(Request::Confirm);
                }
            } else {
                if ui.add_enabled(any, Button::new(tr("Exporter…"))).clicked() {
                    *request = Some(Request::Export);
                }
                if ui.button(tr("Importer…")).clicked() {
                    *request = Some(Request::Import);
                }
                if ui
                    .add_enabled(any, Button::new(tr("Réinitialiser…")))
                    .clicked()
                {
                    *request = Some(Request::Reset);
                }
                if ui.button(tr("Fermer")).clicked() {
                    *close = true;
                }
            }
        });
    }

    fn files_changed(&self, files: &Files) -> bool {
        let old = files.options();
        self.files.directory != old.directory
            || self.files.cache.directory != old.cache.directory
            || self.files.backup != old.backup
    }

    fn clean(&self, app: &App) -> bool {
        !self.files_changed(&app.files)
            && self.paths == locations::settings()
            && self.network.settings == app.services
    }

    fn tabs(&mut self, ui: &mut Ui, app: &App) {
        let previous = self.page;
        let clean = self.clean(app);
        ui.add_enabled_ui(self.pending.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.page, 0, tr("Dossiers"));
                ui.selectable_value(&mut self.page, 1, tr("Dialogues"));
                ui.selectable_value(&mut self.page, 3, tr("Services en ligne"));
                ui.add_enabled_ui(clean, |ui| {
                    let tab =
                        ui.selectable_value(&mut self.page, 2, tr("Transfert et réinitialisation"));
                    tab.on_disabled_hover_text(tr(
                        "Appliquez ou annulez les changements avant le transfert.",
                    ));
                });
            });
        });
        if previous != self.page {
            self.notice.clear();
            self.error.clear();
        }
    }

    fn run(&mut self, app: &mut App, ctx: &Context, request: Request) -> io::Result<bool> {
        self.error.clear();
        self.notice.clear();
        let root = config::path("")?;
        let archive = match request {
            Request::Apply => {
                let mut changes = Values::new();
                if self.paths != locations::settings() {
                    changes.insert(Group::Directories, serde_json::to_value(&self.paths)?);
                }
                if self.network.settings != app.services || (app.first_services && self.page == 3) {
                    changes.insert(
                        Group::Services,
                        serde_json::to_value(&self.network.settings)?,
                    );
                }
                if self.files_changed(&app.files) {
                    changes.insert(Group::Files, serde_json::to_value(&self.files)?);
                }
                if changes.is_empty() {
                    return Ok(true);
                }
                Archive::new(changes)?
            }
            Request::Import => {
                if let Some(path) = locations::PreferencesIn
                    .dialog()
                    .add_filter(tr("Préférences HexaForge"), &["json"])
                    .pick_file()
                {
                    let archive = Archive::open(&path)?;
                    self.selected = archive.groups.keys().copied().collect();
                    self.pending = Some(Pending::Import(path, archive));
                }
                return Ok(false);
            }
            Request::Export => {
                if let Some(path) = locations::PreferencesOut
                    .dialog()
                    .add_filter(tr("Préférences HexaForge"), &["json"])
                    .set_file_name("preferences-hexaforge.json")
                    .save_file()
                {
                    app.spaces.flush()?;
                    let archive = Archive::from_local(&root, &self.selected)?;
                    archive.export(&path)?;
                    self.notice = say!(
                        "{} groupe(s) exporté(s) — {}" => "Groups exported: {} — {}",
                        archive.groups.len(),
                        path.display()
                    );
                }
                return Ok(false);
            }
            Request::Reset => {
                self.pending = Some(Pending::Reset);
                return Ok(false);
            }
            Request::Confirm => match &self.pending {
                Some(Pending::Import(_, archive)) => archive.selected(&self.selected)?,
                Some(Pending::Reset) => Archive::defaults(&self.selected)?,
                None => return Ok(false),
            },
        };
        app.spaces.flush()?;
        archive.install(&root, |groups| app.reload_preferences(ctx, groups))?;
        if archive.groups.contains_key(&Group::Services) {
            app.first_services = false;
        }
        app.message = if archive.groups.contains_key(&Group::Directories)
            && let Err(e) = locations::forget_unused()
        {
            say!("Réglages appliqués · anciens dossiers non effacés — {e}" => "Settings applied · old folders not deleted — {e}")
        } else {
            say!(
                "Préférences appliquées · {} groupe(s)" => "Preferences applied · groups: {}",
                archive.groups.len()
            )
        };
        Ok(true)
    }
}

impl App {
    pub(crate) fn settings_modal(&mut self, ctx: &Context) {
        let Some(mut manager) = self.settings_manager.take() else {
            return;
        };
        let mut close = false;
        let mut request = None;
        let modified = manager.pending.is_some() || !manager.clean(self);
        // The first visit records an explicit choice even when it keeps the default.
        let choosing = self.first_services && manager.page == 3;
        let modal = crate::settings::modal(ctx, crate::settings::Page::Folders, modified, |ui| {
            let rect = ctx.content_rect();
            let native = ui.ctx().viewport_id() != ViewportId::ROOT;
            ui.set_width(crate::settings::width(ctx));
            ui.heading(tr("Dossiers et services"));
            manager.tabs(ui, self);
            ui.separator();
            let height = if native {
                ui.available_height() - 68.
            } else {
                rect.height() - 220.
            };
            ScrollArea::vertical()
                .id_salt((manager.page, manager.pending.is_some()))
                .max_height(height.max(122.))
                .show(ui, |ui| match manager.page {
                    0 => manager.folders(ui),
                    1 => manager.dialogs.show(ui, &mut manager.paths),
                    3 => manager.network.show(ui),
                    _ => manager.transfer(ui),
                });
            for (msg, color) in [
                (&manager.error, colors().warning),
                (&manager.notice, colors().value),
            ] {
                if !msg.is_empty() {
                    ui.add(Label::new(RichText::new(msg).color(color)).truncate())
                        .on_hover_text(msg);
                }
            }
            ui.separator();
            manager.controls(ui, modified || choosing, &mut request, &mut close);
        });
        if close || modal.should_close() {
            return;
        }
        if let Some(req) = request {
            match manager.run(self, ctx, req) {
                Ok(true) => {
                    manager = Manager {
                        page: manager.page,
                        notice: tr("Réglages appliqués").into(),
                        ..Manager::new(&self.files, &self.services)
                    }
                }
                Ok(false) => {}
                Err(e) => manager.error = e.to_string(),
            }
            ctx.request_repaint();
        }
        self.settings_manager = Some(manager);
    }
}
