use super::*;
use crate::interface::{Language, tr};
use crate::{config, identify::matches_name, theme::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

const MAX_RULES: usize = 64;
const TARGETS: [(Target, &str); 4] = [
    (Target::Main, "Principal"),
    (Target::Current, "Groupe actif"),
    (Target::Side, "Second volet"),
    (Target::Floating, "Nouvelle fenêtre"),
];

#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
enum Title {
    #[default]
    Path,
    Name,
    Group,
    App,
    Random,
}
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
enum Opening {
    #[default]
    Center,
    Cascade,
    Pointer,
}
#[derive(Default, Debug, PartialEq, Eq, Clone, Copy, Serialize, Deserialize)]
enum Target {
    #[default]
    Main,
    Current,
    Side,
    Floating,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Rule {
    masks: String,
    target: Target,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub(crate) struct Settings {
    title: Title,
    language: Language,
    palette_in_title: bool,
    always_tabs: bool,
    shortcut_cues: bool,
    opening: Opening,
    pub native: bool,
    native_tools: bool,
    native_dialogs: bool,
    pub taskbar: bool,
    target: Target,
    below: bool,
    rules: Vec<Rule>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            title: Title::Path,
            language: Language::Fr,
            palette_in_title: false,
            always_tabs: true,
            shortcut_cues: false,
            opening: Opening::Center,
            native: true,
            native_tools: true,
            native_dialogs: true,
            taskbar: true,
            target: Target::Main,
            below: false,
            rules: Vec::new(),
        }
    }
}
impl Settings {
    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.rules.len() > MAX_RULES {
            return Err(io::Error::other("Limite de 64 règles d’ouverture"));
        }
        for (i, r) in self.rules.iter().enumerate() {
            if r.masks.len() > 256
                || r.masks
                    .split(';')
                    .any(|p| p.trim().is_empty() || p.contains(['/', '\\', '\n', '\r']))
            {
                return Err(io::Error::other(format!(
                    "Règle {} — indiquez un ou plusieurs masques de noms valides (256 octets maximum).",
                    i + 1
                )));
            }
        }
        Ok(())
    }
    fn target(&self, name: &str) -> Target {
        self.rules
            .iter()
            .find(|r| r.masks.split(';').any(|m| matches_name(m.trim(), name)))
            .map_or(self.target, |r| r.target)
    }
    pub(super) fn position(&self, ctx: &Context, group: u64, size: Vec2) -> Pos2 {
        let r = ctx.content_rect().shrink(12.);
        let at = match self.opening {
            Opening::Center => r.center() - size * 0.5,
            Opening::Pointer => ctx
                .pointer_latest_pos()
                .map_or_else(|| r.center() - size * 0.5, |p| p - vec2(80., 16.)),
            Opening::Cascade => r.min + Vec2::splat(22. + (group % 7) as f32 * 25.),
        };
        at.clamp(r.min, (r.max - size).max(r.min))
    }
}
// Use a single choice for the whole process. Repainting, switching tabs and
// detaching views should not make a window jump around in a desktop task list.
fn session_title() -> &'static str {
    use std::{
        hash::{BuildHasher, RandomState},
        sync::OnceLock,
    };
    const NAMES: &[&str] = &[
        "Aurore",
        "Quartz",
        "Orion",
        "Opale",
        "Polaris",
        "Atlas",
        "Vega",
        "Nova",
        "Argon",
        "Andromède",
        "Éclipse",
        "Lynx",
        "Jade",
        "Sirius",
        "Boréal",
        "Nacre",
    ];
    static PICK: OnceLock<usize> = OnceLock::new();
    let index =
        PICK.get_or_init(|| RandomState::new().hash_one("HexaForge") as usize % NAMES.len());
    NAMES[*index]
}

impl Settings {
    fn interface(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Langue"));
            ui.selectable_value(&mut self.language, Language::Fr, "Français");
            ui.selectable_value(&mut self.language, Language::En, "English");
        });
        ui.label(small(tr("Les textes non traduits restent en français.")));
        ui.add_space(6.);
        ui.label(small(tr("BARRE DE TITRE")));
        ui.horizontal_wrapped(|ui| {
            for (mode, name) in [
                (Title::Path, "Chemin complet"),
                (Title::Name, "Nom de l’onglet"),
                (Title::Group, "Groupe et nom"),
                (Title::App, "HexaForge seul"),
                (Title::Random, "Titre aléatoire"),
            ] {
                ui.selectable_value(&mut self.title, mode, tr(name));
            }
        });
        if self.title == Title::Random {
            ui.label(small(format!(
                "{}  —  HexaForge · {}",
                session_title(),
                tr("un titre par lancement")
            )));
        }
        ui.checkbox(
            &mut self.palette_in_title,
            tr("Palette de commandes dans la barre de titre"),
        );
        ui.checkbox(
            &mut self.always_tabs,
            tr("Afficher les onglets même pour une seule vue"),
        );
        ui.checkbox(
            &mut self.shortcut_cues,
            tr("Surligner le menu lors d’un raccourci clavier"),
        );
    }
}

impl Views {
    pub(crate) fn configure_secondary(&self, ctx: &Context) {
        crate::secondary::configure(
            ctx,
            self.settings.native_tools,
            self.settings.native_dialogs,
        );
    }
    pub fn set_language(&mut self, language: Language) {
        self.settings.language = language;
    }
    pub fn language(&self) -> Language {
        self.settings.language
    }
    pub fn palette_in_title(&self) -> bool {
        self.settings.palette_in_title
    }
    pub fn shortcut_cues(&self) -> bool {
        self.settings.shortcut_cues
    }
    pub(super) fn tabs_visible(&self, group: u64) -> bool {
        self.settings.always_tabs
            || self.drag.is_some()
            || self
                .items
                .iter()
                .filter(|v| v.group == group)
                .nth(1)
                .is_some()
    }

    pub fn load(&mut self) -> io::Result<()> {
        let settings: Settings = config::load(&config::path("windows.json")?)?;
        settings.validate()?;
        self.settings = settings;
        Ok(())
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub(super) fn destination(&mut self, t: &Tab) -> u64 {
        if let Some(g) = self.new_group.take() {
            return g;
        }
        if t.source_path().is_none() {
            return 0;
        }
        match self.settings.target(&t.source_name()) {
            Target::Main => 0,
            Target::Current => self
                .last_group
                .filter(|g| self.items.iter().any(|e| e.group == *g))
                .unwrap_or(0),
            Target::Side => {
                if !self.items.iter().any(|e| e.group == 0) {
                    return 0;
                }
                if !self.items.iter().any(|e| e.group == 1) {
                    self.horizontal = self.settings.below;
                }
                1
            }
            Target::Floating => self.allocate(),
        }
    }
    pub fn main_title(&self, tabs: &[Tab], active: usize) -> String {
        if self
            .owner(tabs[active].id)
            .is_some_and(|v| self.native_group(v.group))
        {
            for group in [0, 1] {
                if let Some(key) = self.selected.get(&group)
                    && let Some(view) = self.items.iter().find(|e| e.key == *key)
                    && let Some(t) = tabs.iter().find(|t| t.id == view.doc)
                {
                    return self.title(t, Some(group));
                }
            }
            return "HexaForge".into();
        }
        self.title(&tabs[active], None)
    }
    pub fn title(&self, t: &Tab, group: Option<u64>) -> String {
        let prefix = if t.doc.dirty() { "* " } else { "" };
        let name = match self.settings.title {
            Title::Path => t
                .source_path()
                .map_or_else(|| t.title(), |p| p.display().to_string()),
            Title::Name => t.title(),
            Title::Group => format!(
                "{} · {}",
                self.group_name(
                    group
                        .or_else(|| self.owner(t.id).map(|v| v.group))
                        .unwrap_or(0)
                ),
                t.title()
            ),
            Title::App => return format!("{prefix}HexaForge"),
            Title::Random => session_title().to_owned(),
        };
        format!("{prefix}{name}  —  HexaForge")
    }
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("window-settings"),
            "Réglages des fenêtres",
            |ui| {
                let rect = ctx.content_rect();
                let outside = ctx.viewport_id() != ViewportId::ROOT;
                if outside {
                    ui.set_width(ui.available_width().max(280.));
                } else {
                    ui.set_width((rect.width() - 48.).clamp(280., 640.));
                    ui.set_min_height((rect.height() - 96.).clamp(220., 615.));
                }
                let _preview = draft.language.enter();
                ui.heading(tr("Fenêtres et ouverture des fichiers"));
                ui.add_space(5.);
                let height = if outside {
                    ui.available_height() - 56.
                } else {
                    rect.height() - 170.
                };
                ScrollArea::vertical().max_height(height.max(122.)).show(ui,|ui|{
                draft.interface(ui);
                ui.add_space(8.);
                ui.label(small(tr("FENÊTRES DÉTACHÉES")));
                ui.horizontal_wrapped(|ui|{
                    ui.label(tr("Position initiale"));
                    for (mode, name) in [(Opening::Center,tr("Au centre")),(Opening::Cascade,tr("En cascade")),(Opening::Pointer,tr("Au pointeur"))] {
                        ui.selectable_value(&mut draft.opening, mode, name);
                    }
                });
                ui.checkbox(&mut draft.native_tools,tr("Ouvrir les outils dans des fenêtres système"));
                ui.checkbox(&mut draft.native_dialogs,tr("Ouvrir les dialogues dans des fenêtres système"));
                ui.checkbox(&mut draft.native,tr("Ouvrir les groupes flottants dans des fenêtres système"));
                ui.add_enabled_ui(draft.native,|ui|{
                    ui.checkbox(&mut draft.taskbar,tr("Afficher les fenêtres détachées dans la barre des tâches"));
                });
                ui.label(small(tr("Le bureau peut imposer la position et la visibilité dans la barre des tâches.")));
                ui.add_space(8.);
                ui.label(small(tr("GROUPE CIBLE DES FICHIERS OUVERTS")));
                ui.horizontal_wrapped(|ui|{
                    ui.label(tr("Par défaut"));
                    target_box(ui,"default",&mut draft.target);
                    ui.label(tr("Second volet"));
                    ui.selectable_value(&mut draft.below,false,tr("À droite"));
                    ui.selectable_value(&mut draft.below,true,tr("En bas"));
                });
                ui.label(small(tr("La première règle correspondante s’applique. Séparez les masques par un point-virgule.")));
                ui.label(small(tr("Sans groupe principal ouvert, le premier fichier du second volet ouvre le groupe principal.")));
                let mut move_rule = None;
                let count = draft.rules.len();
                for (i,rule) in draft.rules.iter_mut().enumerate() {
                    ui.push_id(i,|ui|{
                        ui.horizontal_wrapped(|ui|{
                            ui.label(format!("{:02}",i+1));
                            ui.add(TextEdit::singleline(&mut rule.masks).desired_width(197.).hint_text("*.bt;*.hexpat"));
                            target_box(ui,"rule",&mut rule.target);
                            for (label,dir,enabled) in [(tr("Haut"),-1,i>0),(tr("Bas"),1,i+1<count),(tr("Supprimer"),0,true)] {
                                if ui.add_enabled(enabled,Button::new(label)).clicked() { move_rule = Some((i,dir)); }
                            }
                        });
                    });
                }
                if let Some((i,dir)) = move_rule {
                    if dir == 0 {draft.rules.remove(i);}
                    else {draft.rules.swap(i,i.saturating_add_signed(dir));}
                }
                if ui.add_enabled(count<MAX_RULES,Button::new(tr("+ Ajouter une règle"))).clicked() {
                    draft.rules.push(Rule{masks:String::new(),target:Target::Side});
                }
            });
                if !self.issue.is_empty() {
                    ui.colored_label(colors().warning, &self.issue);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Rétablir")).clicked() {
                        draft = Settings::default();
                        self.issue.clear();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        save = ui
                            .add(Button::new(tr("Appliquer")).fill(colors().selection))
                            .clicked();
                        cancel = ui.button(tr("Annuler")).clicked();
                    });
                });
            },
        );
        if cancel || modal.should_close() {
            return;
        }
        if save {
            match draft
                .validate()
                .and_then(|_| config::save(&config::path("windows.json")?, &draft))
            {
                Ok(()) => {
                    if self.settings.native != draft.native {
                        self.detached.clear();
                    }
                    self.settings = draft;
                    self.initial.clear();
                    self.issue.clear();
                    ctx.request_repaint();
                    return;
                }
                Err(e) => self.issue = e.to_string(),
            }
        }
        self.draft = Some(draft);
    }
}
fn target_box(ui: &mut Ui, salt: &str, target: &mut Target) {
    ComboBox::from_id_salt(salt)
        .width(146.)
        .selected_text(tr(TARGETS.iter().find(|v| v.0 == *target).unwrap().1))
        .show_ui(ui, |ui| {
            for (value, label) in TARGETS {
                ui.selectable_value(target, value, tr(label));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_preferences_keep_the_french_interface_and_tab_bar() -> io::Result<()> {
        let old: Settings = serde_json::from_str(r#"{"title":"Path"}"#)?;
        assert_eq!(old.language, Language::Fr);
        assert!(old.always_tabs);
        assert!(old.native_tools && old.native_dialogs && old.native);
        assert!(!old.shortcut_cues && !old.palette_in_title);
        let settings = Settings {
            title: Title::Random,
            language: Language::En,
            always_tabs: false,
            shortcut_cues: true,
            palette_in_title: true,
            ..old
        };
        let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
        assert_eq!(settings, restored);
        Ok(())
    }

    #[test]
    fn random_titles_stay_fixed_and_hide_file_names_even_when_dirty() {
        let mut t = Tab {
            alias: "private.bin".into(),
            ..Default::default()
        };
        let mut views = Views::default();
        views.settings.title = Title::Random;
        let clean = views.title(&t, None);
        assert!(clean.ends_with("HexaForge") && !clean.contains("private.bin"));
        t.doc.replace(0..0, vec![4], "Test").unwrap();
        assert_eq!(views.title(&t, Some(3)), format!("* {clean}"));
    }

    #[test]
    fn single_views_can_hide_the_tab_bar_while_drop_targets_remain_accessible() -> io::Result<()> {
        let mut app = App::new(&Context::default());
        app.reconcile_views();
        assert!(app.views.tabs_visible(0));
        app.views.settings.always_tabs = false;
        assert!(!app.views.tabs_visible(0));
        app.view_command(Right)?;
        assert!(!app.views.tabs_visible(0) && !app.views.tabs_visible(1));
        app.view_command(Duplicate)?;
        assert!(app.views.tabs_visible(1));
        app.views.drag = Some((1, ViewportId::ROOT));
        assert!(app.views.tabs_visible(0));
        Ok(())
    }

    #[test]
    fn first_match_case_insensitive_wildcards_fall_back_to_default() {
        let mut s = Settings {
            target: Target::Current,
            ..Settings::default()
        };
        s.rules.push(Rule {
            masks: "*.BT; *.hexpat".into(),
            target: Target::Side,
        });
        s.rules.push(Rule {
            masks: "abc.??".into(),
            target: Target::Floating,
        });
        assert_eq!(s.target("abc.bt"), Target::Side);
        assert_eq!(s.target("image.HEXPAT"), Target::Side);
        assert_eq!(s.target("ABC.rs"), Target::Floating);
        assert_eq!(s.target("readme"), Target::Current);
        assert!(s.validate().is_ok());
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), s);
        s.rules[0].masks = "*.bt;;".into();
        assert!(s.validate().is_err());
    }
    #[test]
    fn opening_in_second_pane_preserves_main_and_reuses_same_group() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(&Context::default());
        app.views.settings.target = Target::Side;
        app.views.settings.below = true;
        for name in ["a.txt", "b.bin", "c.bin"] {
            let path = dir.path().join(name);
            std::fs::write(&path, [1])?;
            app.open(path);
        }
        app.reconcile_views();
        let groups: Vec<_> = app.views.items.iter().map(|v| v.group).collect();
        assert_eq!(groups, vec![0, 1, 1]);
        assert!(app.views.horizontal);
        app.views.settings.target = Target::Current;
        let path = dir.path().join("d.bin");
        std::fs::write(&path, [3])?;
        app.open(path);
        app.reconcile_views();
        assert_eq!(app.views.owner(app.tabs[app.active].id).unwrap().group, 1);
        Ok(())
    }
    #[test]
    fn private_title_hides_path_but_keeps_dirty_indicator() {
        let mut t = Tab::default();
        t.doc.replace(0..0, vec![1], "Test").unwrap();
        let mut views = Views::default();
        views.settings.title = Title::App;
        assert_eq!(views.title(&t, None), "* HexaForge");
        views.settings.title = Title::Group;
        assert!(views.title(&t, Some(1)).contains("Droite"));
    }
}
