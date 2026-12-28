use crate::interface::say;
use crate::interface::tr;
mod exchange;
pub(crate) use exchange::reset_files;
mod manager;
use crate::{config, theme::*};
use eframe::egui::*;
use hexaforge_core::backup::{Backup, Naming};
pub(crate) use manager::Manager;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Append,
    Replace,
    Keep,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub code: crate::text_view::CodeOptions,
    pub execution: crate::models::Execution,
    pub records: crate::transfer::image::Settings,
    pub opening: crate::opening::Opening,
    pub cache: crate::range_edit::Settings,
    pub recovery: crate::recovery::Options,
    backup: bool,
    max_mib: u64,
    #[serde(with = "crate::config::portable")]
    directory: Option<PathBuf>,
    mode: Mode,
    extension: String,
    pub preserve_time: bool,
    pub remember: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            code: Default::default(),
            execution: Default::default(),
            opening: Default::default(),
            records: Default::default(),
            recovery: Default::default(),
            cache: Default::default(),
            backup: false,
            max_mib: 256,
            directory: None,
            mode: Mode::Append,
            extension: "bak".into(),
            preserve_time: false,
            remember: true,
        }
    }
}
impl Options {
    fn differs(&self, other: &Self) -> bool {
        serde_json::to_value(self).ok() != serde_json::to_value(other).ok()
    }
    fn validate(&self) -> io::Result<()> {
        self.cache.validate()?;
        if let Some(backup) = self.backup() {
            backup.validate()?;
        }
        Ok(())
    }
    fn saving(&mut self, ui: &mut Ui) {
        ui.add_space(8.);
        ui.checkbox(
            &mut self.remember,
            tr("Mémoriser les douze derniers fichiers ouverts"),
        );
        ui.checkbox(
            &mut self.preserve_time,
            tr("Conserver la date de modification de la destination"),
        );
        ui.add_space(7.);
        ui.separator();
        ui.add_space(6.);
        ui.checkbox(
            &mut self.backup,
            tr("Créer une copie de sécurité avant le remplacement"),
        );
        ui.add_enabled_ui(self.backup, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Taille maximale"));
                ui.add(
                    DragValue::new(&mut self.max_mib)
                        .range(0..=1_048_576)
                        .suffix(tr(" Mio")),
                );
                ui.label(small(tr("0 pour ne pas limiter")));
            });
            ui.horizontal(|ui| {
                if ui.button(tr("Choisir un dossier…")).clicked()
                    && let Some(dir) = crate::locations::Backup.dialog().pick_folder()
                {
                    self.directory = Some(dir);
                }
                if ui.button(tr("À côté du fichier")).clicked() {
                    self.directory = None;
                }
            });
            let dir = self.directory.as_ref().map_or_else(
                || tr("Dossier du fichier d’origine").to_owned(),
                |p| p.display().to_string(),
            );
            ui.add(Label::new(small(&dir)).truncate())
                .on_hover_text(dir);
            ui.horizontal(|ui| {
                ui.label("Extension");
                for (mode, label) in [
                    (Mode::Append, tr("Ajouter")),
                    (Mode::Replace, tr("Remplacer")),
                    (Mode::Keep, tr("Conserver")),
                ] {
                    ui.selectable_value(&mut self.mode, mode, label);
                }
            });
            ui.horizontal(|ui| {
                if self.mode != Mode::Keep {
                    ui.add(
                        TextEdit::singleline(&mut self.extension)
                            .desired_width(80.)
                            .hint_text("bak"),
                    );
                }
                let ext = self.extension.trim().trim_start_matches('.');
                let example = match self.mode {
                    Mode::Append => format!("image.bin.{ext}"),
                    Mode::Replace => format!("image.{ext}"),
                    Mode::Keep => "image.bin".to_owned(),
                };
                ui.label(mono(example, colors().accent));
            });
            ui.label(small(tr(
                "Les copies existantes sont conservées. Un numéro est ajouté en cas de conflit.",
            )));
        });
    }

    pub fn backup(&self) -> Option<Backup> {
        self.backup.then(|| Backup {
            directory: self.directory.clone(),
            naming: match self.mode {
                Mode::Keep => Naming::Keep,
                Mode::Append => Naming::Append(self.extension.trim().to_owned()),
                Mode::Replace => Naming::Replace(self.extension.trim().to_owned()),
            },
            max_bytes: (self.max_mib > 0).then(|| self.max_mib.saturating_mul(1 << 20)),
        })
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recent {
    #[serde(with = "crate::config::portable")]
    pub path: PathBuf,
    pub mapped: bool,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Stored {
    options: Options,
    recent: Vec<Recent>,
    #[serde(with = "crate::config::portable")]
    last_model: Option<PathBuf>,
}
#[derive(Default)]
pub struct Files {
    data: Stored,
    path: Option<PathBuf>,
    draft: Option<Options>,
    section: u8,
    error: String,
}

impl Stored {
    fn forget_history(&mut self) {
        self.recent.clear();
        self.last_model = None;
    }
}

impl Files {
    pub(crate) fn last_model(&self) -> Option<&Path> {
        self.data.last_model.as_deref()
    }
    pub(crate) fn select_model(&mut self, path: Option<&Path>) -> io::Result<()> {
        if !self.data.options.remember || path == self.last_model() {
            return Ok(());
        }
        self.data.last_model = path.filter(|p| p.to_str().is_some()).map(Path::to_owned);
        self.persist()
    }

    pub fn load(&mut self) -> io::Result<()> {
        let path = config::path("files.json")?;
        self.data = config::load(&path)?;
        self.path = Some(path);
        if !self.data.options.remember {
            self.data.forget_history();
        }
        self.data.recent.truncate(12);
        Ok(())
    }
    fn persist(&self) -> io::Result<()> {
        if let Some(path) = &self.path {
            config::save(path, &self.data)?;
        }
        Ok(())
    }
    pub fn move_path(&mut self, old: &Path, next: Option<&Path>) -> io::Result<()> {
        let previous = self.data.recent.clone();
        if let Some(new) = next {
            self.data.recent.retain(|entry| entry.path != new);
            for item in &mut self.data.recent {
                if item.path == old {
                    item.path = new.into();
                }
            }
        } else {
            self.data.recent.retain(|entry| entry.path != old);
        }
        let moved = self.last_model() == Some(old);
        if moved {
            self.data.last_model = next.map(Path::to_owned);
        }
        if moved || previous != self.data.recent {
            self.persist()?;
        }
        Ok(())
    }
    pub fn recent(&self) -> &[Recent] {
        &self.data.recent
    }
    pub fn options(&self) -> &Options {
        &self.data.options
    }
    pub fn remember(&mut self, path: &Path, mapped: bool, message: &mut String) {
        if !self.data.options.remember || path.to_str().is_none() {
            return;
        }
        let recent = Recent {
            path: path.to_path_buf(),
            mapped,
        };
        if self.data.recent.first() == Some(&recent) {
            return;
        }
        self.data.recent.retain(|entry| *entry != recent);
        self.data.recent.insert(0, recent);
        self.data.recent.truncate(12);
        if let Err(e) = self.persist() {
            *message =
                say!("Fichiers récents non enregistrés — {e}" => "Recent files not saved — {e}");
        }
    }
    pub fn menu(&mut self, ui: &mut Ui, message: &mut String) -> Option<Recent> {
        let mut open = None;
        ui.menu_button(
            (
                crate::icons::Icon::Command(crate::Action::History).atom(),
                tr("Fichiers récents"),
            ),
            |ui| {
                let mut remove = None;
                if self.data.recent.is_empty() {
                    ui.label(small(tr("Aucun fichier récent")));
                }
                for (i, file) in self.data.recent.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text(tr("Retirer de la liste"))
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        let label = file.path.file_name().unwrap_or_default().to_string_lossy();
                        let name = if file.mapped {
                            say!("{label}  ·  Régions" => "{label}  ·  Regions")
                        } else {
                            label.to_string()
                        };
                        if ui
                            .button(name)
                            .on_hover_text(file.path.display().to_string())
                            .clicked()
                        {
                            open = Some(file.clone());
                            ui.close();
                        }
                    });
                }
                ui.separator();
                let mut changed = false;
                if let Some(index) = remove {
                    let removed = self.data.recent.remove(index);
                    if self.last_model() == Some(&removed.path) {
                        self.data.last_model = None;
                    }
                    changed = true;
                }
                if ui
                    .add_enabled(
                        !self.data.recent.is_empty() || self.data.last_model.is_some(),
                        Button::new(tr("Vider la liste")),
                    )
                    .clicked()
                {
                    self.data.forget_history();
                    changed = true;
                }
                if ui
                    .checkbox(
                        &mut self.data.options.remember,
                        tr("Mémoriser les fichiers"),
                    )
                    .changed()
                {
                    if !self.data.options.remember {
                        self.data.forget_history();
                    }
                    changed = true;
                }
                if changed && let Err(e) = self.persist() {
                    *message = e.to_string();
                }
            },
        );
        open
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub(crate) fn discard(&mut self) {
        self.draft = None;
    }
    pub(crate) fn edit_execution(&mut self) {
        self.section = 6;
        self.edit();
    }
    pub fn edit_recovery(&mut self) {
        self.section = 1;
        self.edit();
    }
    pub fn edit(&mut self) {
        self.draft = Some(self.data.options.clone());
        self.error.clear();
    }
    fn apply(&mut self, new: Options) -> io::Result<()> {
        new.validate()?;
        let recent = if new.remember {
            self.data.recent.clone()
        } else {
            vec![]
        };
        let updated = Stored {
            last_model: if new.remember {
                self.data.last_model.clone()
            } else {
                None
            },
            options: new,
            recent,
        };
        if let Some(path) = &self.path {
            config::save(path, &updated)?;
        }
        self.data = updated;
        Ok(())
    }
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut prefs) = self.draft.take() else {
            return;
        };
        let mut cancel = false;
        let mut save = false;
        let modified = prefs.differs(&self.data.options);
        let modal = crate::settings::modal(ctx, crate::settings::Page::Files, modified, |ui| {
            ui.set_width(crate::settings::width(ctx));
            ui.heading(tr("Fichiers et modèles"));
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.section, 3, tr("Ouverture"));
                ui.selectable_value(&mut self.section, 0, tr("Enregistrement"));
                ui.selectable_value(&mut self.section, 1, tr("Récupération"));
                ui.selectable_value(&mut self.section, 2, "Cache");
                ui.selectable_value(&mut self.section, 4, "Intel / Motorola");
                ui.selectable_value(&mut self.section, 5, tr("Modèles"));
                ui.selectable_value(
                    &mut self.section,
                    6,
                    crate::interface::say!("Exécution" => "Execution"),
                );
            });
            ui.separator();
            if self.section == 6 {
                ScrollArea::vertical()
                    .id_salt("execution-options")
                    .max_height((ctx.content_rect().height() - 187.).max(140.))
                    .show(ui, |ui| prefs.execution.show(ui));
            } else if self.section == 5 {
                eframe::egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 187.).max(140.))
                    .show(ui, |ui| prefs.code.show(ui));
            } else if self.section == 4 {
                prefs.records.show(ui);
            } else if self.section == 3 {
                eframe::egui::ScrollArea::vertical()
                    .max_height((ctx.content_rect().height() - 187.).max(140.))
                    .show(ui, |ui| prefs.opening.show(ui));
            } else if self.section == 2 {
                prefs.cache.show(ui);
            } else if self.section == 1 {
                prefs.recovery.show(ui);
            } else {
                prefs.saving(ui);
            }
            if !self.error.is_empty() {
                ui.colored_label(colors().warning, &self.error);
            }
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    crate::settings::buttons(ui, modified, &mut save, &mut cancel);
                });
            });
        });
        if cancel || modal.should_close() {
            return;
        }
        if save {
            match self.apply(prefs.clone()) {
                Ok(()) => {
                    self.error.clear();
                    ctx.request_repaint();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        self.draft = Some(prefs);
    }
}

#[cfg(test)]
impl Files {
    pub fn set_keep_for_tests(&mut self) {
        self.data.options.recovery.keep_on_close = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_model_follows_file_history_privacy_and_moves() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("prefs.json");
        let mut files = Files {
            path: Some(path.clone()),
            ..Default::default()
        };
        let a = dir.path().join("a.bt");
        let b = dir.path().join("b.bt");
        files.select_model(Some(&a))?;
        let stored: Stored = config::load(&path)?;
        assert_eq!(stored.last_model.as_ref(), Some(&a));
        files.move_path(&a, Some(&b))?;
        assert_eq!(files.last_model(), Some(b.as_path()));
        files.move_path(&b, None)?;
        assert!(files.last_model().is_none());
        files.select_model(Some(&b))?;
        files.apply(Options {
            remember: false,
            ..Default::default()
        })?;
        files.select_model(Some(&a))?;
        let stored: Stored = config::load(&path)?;
        assert!(stored.last_model.is_none() && files.last_model().is_none());
        Ok(())
    }
    #[test]
    fn recent_paths_are_bounded_and_can_be_forgotten() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("prefs.json");
        let mut files = Files {
            path: Some(path.clone()),
            ..Default::default()
        };
        let mut msg = String::new();
        for i in 0..16 {
            files.remember(Path::new(&format!("f{i}")), false, &mut msg);
        }
        for mapped in [false, true, false] {
            files.remember(Path::new("f6"), mapped, &mut msg);
        }
        let loaded: Stored = config::load(&path)?;
        assert_eq!(loaded.recent.len(), 12);
        assert_eq!(loaded.recent[0].path, Path::new("f6"));
        assert!(!loaded.recent[0].mapped && loaded.recent[1].mapped);
        assert_eq!(loaded.recent[2].path, Path::new("f15"));
        assert!(
            files
                .apply(Options {
                    backup: true,
                    extension: String::new(),
                    ..Default::default()
                })
                .is_err()
        );
        assert!(!files.options().backup);
        files.apply(Options {
            remember: false,
            preserve_time: true,
            ..Default::default()
        })?;
        files.remember(Path::new("f7"), false, &mut msg);
        let loaded: Stored = config::load(&path)?;
        assert!(loaded.recent.is_empty() && loaded.options.preserve_time);
        assert!(msg.is_empty());
        Ok(())
    }
}
