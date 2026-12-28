use crate::interface::say;
use crate::interface::tr;
mod dashboard;
mod guide;
mod updates;

use crate::{Action, App, config, theme::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Start {
    #[default]
    Welcome,
    Resume,
    New,
    Empty,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(default)]
pub(crate) struct Options {
    start: Start,
    news: bool,
    splash: bool,
    on_close: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            start: Start::Welcome,
            news: true,
            splash: false,
            on_close: true,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Manual,
    Tutorials,
    Models,
    Releases,
    Updates,
    Support,
    Options,
    About,
}
impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Self::Manual => tr("Manuel"),
            Self::Tutorials => tr("Tutoriels"),
            Self::Models => tr("Modèles binaires"),
            Self::Releases => tr("Notes de version"),
            Self::Updates => tr("Mises à jour"),
            Self::Support => tr("Assistance"),
            Self::Options => tr("Démarrage"),
            Self::About => tr("À propos"),
        }
    }
}
#[derive(Default)]
pub struct Home {
    welcome: bool,
    empty: bool,
    settings: Options,
    path: Option<PathBuf>,
    session: Option<PathBuf>,
    page: Option<Page>,
    splash: Option<Instant>,
    tip: usize,
    projects: bool,
    guide: guide::Guide,
    pub(crate) updates: updates::Updates,
    error: String,
}
impl Home {
    pub(crate) fn load(&mut self, has_files: bool) -> io::Result<()> {
        let path = config::path("launch.json")?;
        self.settings = config::load(&path)?;
        self.session = Some(config::path("previous-session.json")?);
        self.path = Some(path);
        if !has_files {
            self.welcome = matches!(self.settings.start, Start::Welcome | Start::Resume);
            self.empty = self.settings.start == Start::Empty;
            self.splash = self.settings.splash.then(Instant::now);
        }
        Ok(())
    }
    pub fn visible(&self) -> bool {
        self.welcome || self.empty
    }
    pub fn editing(&self) -> bool {
        self.page.is_some()
    }
    pub fn hide(&mut self) {
        self.welcome = false;
        self.empty = false;
        self.splash = None;
    }
    pub fn show(&mut self) {
        self.welcome = true;
        self.empty = false;
    }
    pub fn after_close(&mut self) {
        if self.path.is_some() {
            self.welcome = self.settings.on_close;
            self.empty = !self.settings.on_close && self.settings.start == Start::Empty;
        }
    }
    pub fn open(&mut self, page: Page) {
        self.guide.select(page);
        self.page = Some(page);
        self.error.clear();
    }
    fn save(&self) -> io::Result<()> {
        if let Some(path) = &self.path {
            config::save(path, &self.settings)?;
        }
        if self.settings.start != Start::Resume
            && let Some(path) = &self.session
            && path.try_exists()?
        {
            std::fs::remove_file(path)?;
        }
        Ok(())
    }
    fn options(&mut self, ui: &mut Ui) {
        ui.heading(tr("Au lancement sans fichier"));
        ui.add_space(12.);
        let initial = self.settings;
        for (start, label) in [
            (Start::Welcome, tr("Afficher l’accueil")),
            (
                Start::Resume,
                tr("Rouvrir les fichiers et le projet de la dernière session"),
            ),
            (Start::New, tr("Créer un document vide")),
            (
                Start::Empty,
                tr("Afficher uniquement la barre de menus et les outils"),
            ),
        ] {
            ui.radio_value(&mut self.settings.start, start, label);
        }
        if self.settings.start == Start::Resume {
            ui.label(small(tr("À la fermeture, les chemins et les états de vue sont écrits en clair dans previous-session.json. Les onglets sans chemin ne sont pas inclus. Changer de mode supprime cette liste.")));
        }
        ui.add_space(14.);
        ui.separator();
        ui.add_space(9.);
        ui.checkbox(
            &mut self.settings.on_close,
            tr("Revenir à l’accueil après la fermeture du dernier onglet"),
        );
        ui.checkbox(
            &mut self.settings.splash,
            tr("Afficher brièvement le logo au démarrage"),
        );
        ui.checkbox(
            &mut self.settings.news,
            tr("Afficher les nouveautés de la version sur l’accueil"),
        );
        ui.add_space(8.);
        ui.label(small(tr("Les nouveautés et le manuel sont intégrés à l’application. Aucune connexion réseau n’est nécessaire.")));
        if initial != self.settings {
            match self.save() {
                Ok(()) => self.error.clear(),
                Err(e) => self.error = say!("Préférences — {e}" => "Preferences — {e}"),
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
    }
    pub fn splash(&mut self, ctx: &Context) {
        let Some(start) = self.splash else {
            return;
        };
        let until = Duration::from_millis(650).saturating_sub(start.elapsed());
        if until.is_zero() || ctx.input(|i| i.pointer.any_pressed() || !i.keys_down.is_empty()) {
            self.splash = None;
            return;
        }
        let p = ctx.layer_painter(LayerId::new(Order::Foreground, Id::unique("startup-logo")));
        let r = ctx.content_rect();
        p.rect_filled(r, 0., colors().background);
        dashboard::wordmark(&p, r.center() - vec2(134., 0.), 1.12);
        ctx.request_repaint_after(until);
    }
}
impl App {
    pub fn load_home(&mut self) -> io::Result<()> {
        let has_files = self.startup.has_files();
        self.home.load(has_files)?;
        if !has_files
            && self.home.settings.start == Start::Resume
            && let Some(path) = &self.home.session
        {
            self.projects.resume(path)?;
        }
        Ok(())
    }
    pub fn save_session(&mut self) -> io::Result<()> {
        if self.projects.busy() {
            return Ok(());
        }
        if self.home.settings.start == Start::Resume
            && let Some(path) = &self.home.session
        {
            self.remember_session(path)?;
        }
        Ok(())
    }
    pub fn switch_home(&mut self, action: Action) {
        if matches!(
            action,
            Action::HomeScreen
                | Action::Learning
                | Action::Help(_)
                | Action::Palette
                | Action::Exit
                | Action::Open
                | Action::OpenProject
                | Action::NewProject
                | Action::Import
                | Action::FileSettings
                | Action::ToolbarSettings
                | Action::KeySettings
                | Action::AppearanceSettings
                | Action::Settings
                | Action::Fullscreen
        ) {
            return;
        }
        self.home.hide();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn changing_launch_mode_clears_the_previous_files_but_keeps_preferences() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("launch.json");
        let previous = dir.path().join("session.json");
        let mut h = Home {
            path: Some(path.clone()),
            session: Some(previous.clone()),
            ..Default::default()
        };
        h.settings.start = Start::Resume;
        std::fs::write(&previous, b"{}")?;
        h.save()?;
        assert!(previous.exists());
        h.settings.start = Start::Empty;
        h.settings.on_close = false;
        h.save()?;
        assert!(!previous.exists());
        assert!(config::load::<Options>(&path)? == h.settings);
        h.after_close();
        assert!(h.empty && !h.welcome);
        h.settings.on_close = true;
        h.after_close();
        assert!(h.welcome && !h.empty);
        Ok(())
    }
}
