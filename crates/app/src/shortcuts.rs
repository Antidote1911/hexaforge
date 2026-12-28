use crate::interface::say;
use crate::interface::tr;
use crate::interface::{command, shortcut};
use crate::{
    Action::{self, *},
    config,
    theme::*,
    toolbar,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "SavedSetting")]
struct Setting {
    combo: String,
    grid: bool,
    extra: Vec<String>,
}

#[derive(Deserialize)]
struct SavedSetting {
    combo: String,
    grid: bool,
    extra: Option<Vec<String>>,
}
impl From<SavedSetting> for Setting {
    fn from(s: SavedSetting) -> Self {
        let extra = s.extra.unwrap_or_else(|| secondary(&s.combo));
        Self {
            combo: s.combo,
            grid: s.grid,
            extra,
        }
    }
}
fn secondary(combo: &str) -> Vec<String> {
    let s = match combo {
        "Ctrl+Y" => "Ctrl+Maj+Z",
        "Ctrl+C" => "Ctrl+Inser",
        "Ctrl+V" => "Maj+Inser",
        "Ctrl+X" => "Maj+Suppr",
        _ => return vec![],
    };
    vec![s.into()]
}
impl Setting {
    fn combos(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.combo.as_str()).chain(self.extra.iter().map(String::as_str))
    }
    fn display(&self) -> String {
        self.combos()
            .filter(|s| !s.is_empty())
            .map(shortcut)
            .collect::<Vec<_>>()
            .join("  ·  ")
    }
    fn remove(&mut self, slot: usize) {
        if slot == 0 {
            self.combo = if self.extra.is_empty() {
                String::new()
            } else {
                self.extra.remove(0)
            };
        } else {
            self.extra.remove(slot - 1);
        }
    }
}
#[derive(Clone)]
struct Entry {
    id: &'static str,
    label: &'static str,
    action: Action,
    setting: Setting,
    factory: Setting,
}
#[derive(Clone)]
struct Map(Vec<Entry>);
type Stored = BTreeMap<String, Setting>;

fn name(key: Key) -> &'static str {
    match key {
        Key::ArrowUp => "Haut",
        Key::ArrowDown => "Bas",
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::Insert => "Inser",
        Key::Enter => "Entrée",
        Key::Delete => "Suppr",
        Key::Space => "Espace",
        _ => key.name(),
    }
}
pub(crate) fn combo(key: Key, m: Modifiers) -> String {
    let mut result = String::new();
    if m.command || m.ctrl {
        result.push_str("Ctrl+");
    }
    if m.alt {
        result.push_str("Alt+");
    }
    if m.shift {
        result.push_str("Maj+");
    }
    result.push_str(name(key));
    result
}
fn modifier(key: Key) -> bool {
    matches!(
        key,
        Key::ShiftLeft
            | Key::ShiftRight
            | Key::ControlLeft
            | Key::ControlRight
            | Key::AltLeft
            | Key::AltRight
            | Key::SuperLeft
            | Key::SuperRight
    )
}

// The native backend also emits presses for each physical modifier. Wait for
// the actual key, whose event carries the complete modifier state.
pub(crate) fn capture(events: &mut Vec<Event>) -> Option<(Key, Modifiers)> {
    let i = events.iter().position(
        |event| matches!(event,Event::Key{key,pressed:true,repeat:false,..} if !modifier(*key)),
    )?;
    match events.remove(i) {
        Event::Key { key, modifiers, .. } => Some((key, modifiers)),
        _ => None,
    }
}

fn allowed(key: Key, m: Modifiers) -> bool {
    if modifier(key) {
        return false;
    }
    !matches!(
        key,
        Key::Escape | Key::Copy | Key::Cut | Key::Paste | Key::Tab
    ) && (m.command
        || m.ctrl
        || m.alt
        || key == Key::Insert
        || (key == Key::Delete && m.shift)
        || key
            .name()
            .strip_prefix('F')
            .is_some_and(|s| s.parse::<u8>().is_ok()))
}
pub(crate) fn valid(combo_text: &str) -> bool {
    if combo_text.is_empty() {
        return true;
    }
    let mut text = combo_text;
    let mut m = Modifiers::default();
    if let Some(t) = text.strip_prefix("Ctrl+") {
        m.command = true;
        text = t;
    }
    if let Some(t) = text.strip_prefix("Alt+") {
        m.alt = true;
        text = t;
    }
    if let Some(t) = text.strip_prefix("Maj+") {
        m.shift = true;
        text = t;
    }
    Key::ALL.iter().any(|&k| name(k) == text && allowed(k, m))
}

impl Default for Map {
    fn default() -> Self {
        use crate::range_edit::Task;
        let extra = [
            ("key-settings", "Raccourcis clavier", "", KeySettings),
            (
                "toolbar-settings",
                "Personnaliser la barre d’outils",
                "",
                ToolbarSettings,
            ),
            (
                "recover-documents",
                "Récupérer des documents et consulter le diagnostic",
                "",
                Recover,
            ),
            ("file-settings", "Préférences de fichiers", "", FileSettings),
            ("rename-tab", "Renommer l’onglet", "", RenameTab),
            ("show-folder", "Ouvrir le dossier", "", ShowFolder),
            (
                "open-external",
                "Ouvrir avec l’application système",
                "",
                OpenExternal,
            ),
            ("copy-as", "Copier sous", "Ctrl+Alt+C", CopyAs),
            ("paste-as", "Collage spécial", "Ctrl+Alt+V", PasteAs),
            (
                "between-tabs",
                "Transférer une plage",
                "Ctrl+Alt+Maj+V",
                Transfer,
            ),
            (
                "import-text",
                "Importer des données textuelles",
                "",
                ImportText,
            ),
            (
                "report-markdown",
                "Exporter un rapport Markdown",
                "",
                MarkdownReport,
            ),
            ("export-as", "Exporter avec un format", "", ExportAs),
            ("close-all", "Tout fermer", "Ctrl+Maj+W", CloseAll),
            ("close-others", "Fermer les autres onglets", "", CloseOthers),
            ("exit", "Quitter", "Ctrl+Q", Exit),
            ("paste-text", "Coller comme texte", "Ctrl+Maj+V", PasteText),
            (
                "resize-file",
                "Redimensionner…",
                "",
                RangeTask(Task::Resize),
            ),
            (
                "insert-bytes",
                "Insérer des octets…",
                "",
                RangeTask(Task::Insert),
            ),
            ("fill-bytes", "Remplir…", "", RangeTask(Task::Fill)),
            (
                "delete-selection",
                "Supprimer la sélection",
                "",
                DeleteSelection,
            ),
            (
                "find-selection",
                "Trouver les occurrences de la sélection",
                "",
                FindSelection,
            ),
        ];
        Self(
            toolbar::commands()
                .chain(extra)
                .chain(crate::transfer::COPIES.iter().copied())
                .chain(crate::navigation::COMMANDS.iter().copied())
                .chain(crate::text_view::COMMANDS.iter().copied())
                .chain(crate::text_view::TRANSFORMS.iter().copied())
                .map(|(id, label, keys, action)| {
                    let grid = matches!(
                        action,
                        Undo | Redo
                            | Copy
                            | Cut
                            | Paste
                            | CopyAs
                            | PasteAs
                            | PasteText
                            | All
                            | Reverse
                            | Insert
                            | Lock
                            | Navigate(_)
                            | LineCommand(_)
                            | Rewrite(_)
                            | Bookmark
                            | QuickMark
                            | Rectangle
                            | RangeEdit
                            | RangeTask(_)
                            | DeleteSelection
                            | FindSelection
                            | CopyFormat(_)
                    );
                    let setting = Setting {
                        combo: keys.to_owned(),
                        grid,
                        extra: secondary(keys),
                    };
                    Entry {
                        id,
                        label,
                        action,
                        factory: setting.clone(),
                        setting,
                    }
                })
                .collect(),
        )
    }
}
pub(crate) fn preferences(raw: Option<serde_json::Value>) -> io::Result<serde_json::Value> {
    let saved = raw
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default();
    Ok(serde_json::to_value(Map::restore(saved)?.stored())?)
}
impl Map {
    fn stored(&self) -> Stored {
        self.0
            .iter()
            .map(|e| (e.id.to_owned(), e.setting.clone()))
            .collect()
    }
    fn restore(stored: Stored) -> io::Result<Self> {
        let mut map = Self::default();
        // A newly introduced command must not take over a saved user binding.
        let claimed = map
            .0
            .iter()
            .filter_map(|row| stored.get(row.id))
            .flat_map(Setting::combos)
            .filter(|s| !s.is_empty())
            .collect::<std::collections::BTreeSet<_>>();
        for row in &mut map.0 {
            if let Some(setting) = stored.get(row.id) {
                row.setting = setting.clone();
            } else {
                row.setting
                    .extra
                    .retain(|key| !claimed.contains(key.as_str()));
                if claimed.contains(row.setting.combo.as_str()) {
                    row.setting.remove(0);
                }
            }
        }
        map.validate()?;
        Ok(map)
    }
    fn validate(&self) -> io::Result<()> {
        let mut used = std::collections::BTreeSet::new();
        for row in &self.0 {
            for (slot, combination) in row.setting.combos().enumerate() {
                if combination.is_empty() && slot == 0 && row.setting.extra.is_empty() {
                    continue;
                }
                if combination.is_empty() || !valid(combination) || !used.insert(combination) {
                    return Err(io::Error::other(say!(
                        "Raccourci invalide ou utilisé deux fois — {combination} ({})" => "Shortcut invalid or used twice — {combination} ({})",
                        row.label
                    )));
                }
            }
        }
        Ok(())
    }
    fn assign(&mut self, index: usize, slot: usize, key: Key, mods: Modifiers) -> io::Result<()> {
        if !allowed(key, mods) {
            return Err(io::Error::other(tr(
                "Utilisez Ctrl, Alt, une touche de fonction ou Inser.",
            )));
        }
        let combo = combo(key, mods);
        if let Some((_, existing)) = self.0.iter().enumerate().find(|(i, e)| {
            e.setting
                .combos()
                .enumerate()
                .any(|(s, c)| (*i != index || slot != s) && c == combo)
        }) {
            return Err(io::Error::other(say!(
                "{combo} est déjà affecté à « {} »." => "{combo} is already assigned to “{}”.",
                existing.label
            )));
        }
        let setting = &mut self.0[index].setting;
        if slot == 0 || setting.combo.is_empty() {
            setting.combo = combo;
        } else if slot <= setting.extra.len() {
            setting.extra[slot - 1] = combo;
        } else {
            setting.extra.push(combo);
        }
        Ok(())
    }
}
#[derive(Default)]
struct Editor {
    draft: Map,
    capture: Option<(usize, usize)>,
    changed_only: bool,
    error: String,
    filter: String,
}
#[derive(Default)]
pub struct Keys {
    map: Map,
    edit: Option<Editor>,
    path: Option<PathBuf>,
}
impl Keys {
    pub(crate) fn assigned(&self, shortcut: &str) -> bool {
        !shortcut.is_empty()
            && self
                .map
                .0
                .iter()
                .any(|e| e.setting.combos().any(|s| s == shortcut))
    }
    pub fn catalog(&self) -> impl Iterator<Item = (&'static str, &'static str, Action)> + '_ {
        self.map.0.iter().map(|e| (e.id, e.label, e.action))
    }
    pub fn actions(&self) -> impl Iterator<Item = (Action, &str, String)> {
        self.map
            .0
            .iter()
            .map(|e| (e.action, e.label, e.setting.display()))
    }
    pub fn load(&mut self) -> io::Result<()> {
        let path = config::path("shortcuts.json")?;
        self.path = Some(path.clone());
        self.map = Map::restore(config::load(&path)?)?;
        Ok(())
    }
    pub fn label(&self, a: Action) -> String {
        self.map
            .0
            .iter()
            .find(|e| e.action == a)
            .map(|e| shortcut(&e.setting.combo))
            .unwrap_or_default()
    }
    pub fn hint(&self, a: Action) -> String {
        let Some(entry) = self.map.0.iter().find(|e| e.action == a) else {
            return String::new();
        };
        if entry.setting.combo.is_empty() {
            command(entry.label).into()
        } else {
            format!("{}   ·   {}", command(entry.label), entry.setting.display())
        }
    }
    pub fn lookup(&self, key: Key, m: Modifiers, focused: bool) -> Option<Action> {
        if focused
            && (m.command || m.ctrl)
            && !m.alt
            && matches!(key, Key::A | Key::C | Key::V | Key::X | Key::Z | Key::Y)
        {
            return None;
        }
        if !allowed(key, m) && !matches!(key, Key::Copy | Key::Cut | Key::Paste | Key::Delete) {
            return None;
        }
        let text = combo(key, m);
        if let Some(row) = self
            .map
            .0
            .iter()
            .find(|e| e.setting.combos().any(|s| s == text))
        {
            return (!focused || !row.setting.grid).then_some(row.action);
        }
        if focused {
            return None;
        }
        match (key, text.as_str()) {
            (Key::Copy, _) => Some(Copy),
            (Key::Cut, _) => Some(Cut),
            (Key::Paste, _) => Some(Paste),
            _ => None,
        }
    }
    pub fn configure(&mut self) {
        self.edit = Some(Editor {
            draft: self.map.clone(),
            ..Default::default()
        });
    }
    pub fn editing(&self) -> bool {
        self.edit.is_some()
    }
    pub fn discard(&mut self) {
        self.edit = None;
    }
    pub fn capturing(&self) -> bool {
        self.edit.as_ref().is_some_and(|e| e.capture.is_some())
    }
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut edit) = self.edit.take() else {
            return;
        };
        let was_capturing = edit.capture.is_some();
        let mut cancel = false;
        let mut apply = false;
        let changed = edit.draft.stored() != self.map.stored();
        let modal = crate::settings::modal(
            ctx,
            crate::settings::Page::Keys,
            changed || was_capturing,
            |ui| {
                if let Some((index, slot)) = edit.capture
                    && let Some((key, m)) = ui.input_mut(|input| capture(&mut input.events))
                {
                    if key == Key::Escape {
                        edit.error.clear();
                        edit.capture = None;
                    } else {
                        match edit.draft.assign(index, slot, key, m) {
                            Ok(()) => {
                                edit.capture = None;
                                edit.error.clear();
                            }
                            Err(e) => edit.error = e.to_string(),
                        }
                    }
                }

                ui.set_width(crate::settings::width(ctx));
                ui.heading(tr("Raccourcis clavier"));
                ui.add_space(6.);
                ui.label(small(tr(
                    "Les raccourcis de grille sont inactifs dans les champs de saisie.",
                )));
                ui.add_space(5.);
                let modified = edit
                    .draft
                    .0
                    .iter()
                    .filter(|e| e.setting != e.factory)
                    .count();
                ui.horizontal_wrapped(|ui| {
                    ui.add_enabled(
                        edit.capture.is_none(),
                        TextEdit::singleline(&mut edit.filter)
                            .hint_text(tr("Commande ou raccourci"))
                            .desired_width(330.),
                    );
                    ui.checkbox(
                        &mut edit.changed_only,
                        say!("Modifiés ({modified})" => "Modified ({modified})"),
                    );
                });
                let filter = edit.filter.to_lowercase();
                ui.separator();
                ScrollArea::vertical()
                    .id_salt("shortcuts")
                    .auto_shrink([false, false])
                    .max_height((ctx.content_rect().height() - 272.).clamp(115., 416.))
                    .show(ui, |ui| {
                        for (i, entry) in edit.draft.0.iter_mut().enumerate() {
                            let changed = entry.setting != entry.factory;
                            if edit.changed_only && !changed {
                                continue;
                            }
                            if !command(entry.label).to_lowercase().contains(&filter)
                                && !entry.label.to_lowercase().contains(&filter)
                                && !entry.setting.display().to_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            ui.push_id(entry.id, |ui| {
                                let mut remove = None;
                                let mut reset = false;
                                let n = entry.setting.extra.len() + 1;
                                let capturing_extra = edit.capture == Some((i, n));
                                for slot in 0..n + usize::from(capturing_extra) {
                                    ui.horizontal_wrapped(|ui| {
                                        let active = edit.capture == Some((i, slot));
                                        let label =
                                            if slot == 0 { command(entry.label) } else { "" };
                                        let tint = if changed {
                                            colors().warning
                                        } else {
                                            colors().text
                                        };
                                        ui.allocate_ui_with_layout(
                                            vec2(232., 26.),
                                            Layout::left_to_right(Align::Center),
                                            |ui| {
                                                ui.set_width(232.);
                                                ui.add(
                                                    Label::new(RichText::new(label).color(tint))
                                                        .truncate(),
                                                )
                                                .on_hover_text(say!(
                                                    "{}\nPar défaut · {}" => "{}\nDefault · {}",
                                                    command(entry.label),
                                                    entry.factory.display()
                                                ));
                                            },
                                        );
                                        let shortcut =
                                            entry.setting.combos().nth(slot).unwrap_or_default();
                                        let label = if active {
                                            tr("Saisir les touches…")
                                        } else if shortcut.is_empty() {
                                            "—"
                                        } else {
                                            shortcut
                                        };
                                        let button =
                                            Button::new(RichText::new(label).color(if active {
                                                colors().warning
                                            } else {
                                                colors().accent
                                            }));
                                        if ui.add_sized([145., 27.], button).clicked() {
                                            edit.capture = (!active).then_some((i, slot));
                                            edit.error.clear();
                                            ui.ctx().memory_mut(|m| m.stop_text_input());
                                        }
                                        if ui
                                            .add_enabled(
                                                slot < n && !shortcut.is_empty(),
                                                Button::new("×"),
                                            )
                                            .on_hover_text(tr("Retirer ce raccourci"))
                                            .clicked()
                                        {
                                            remove = Some(slot);
                                        }
                                        if slot == 0 {
                                            if ui
                                                .button("+")
                                                .on_hover_text(tr("Ajouter une autre combinaison"))
                                                .clicked()
                                            {
                                                edit.capture = Some((
                                                    i,
                                                    if shortcut.is_empty() { 0 } else { n },
                                                ));
                                                edit.error.clear();
                                                ui.ctx().memory_mut(|m| m.stop_text_input());
                                            }
                                            ui.selectable_value(
                                                &mut entry.setting.grid,
                                                false,
                                                "Global",
                                            );
                                            ui.selectable_value(
                                                &mut entry.setting.grid,
                                                true,
                                                tr("Grille"),
                                            );
                                            if changed && ui.small_button(tr("Rétablir")).clicked()
                                            {
                                                reset = true;
                                            }
                                        }
                                    });
                                }
                                if let Some(slot) = remove {
                                    entry.setting.remove(slot);
                                }
                                if reset {
                                    entry.setting = entry.factory.clone();
                                }
                                if remove.is_some() || reset {
                                    edit.capture = None;
                                    edit.error.clear();
                                }
                            });
                        }
                    });
                ui.separator();
                if !edit.error.is_empty() {
                    ui.colored_label(colors().warning, &edit.error);
                } else if edit.capture.is_some() {
                    ui.label(small(tr(
                        "Appuyez sur la combinaison souhaitée. Échap annule la saisie.",
                    )));
                }
                ui.horizontal(|ui| {
                    if ui.button(tr("Réinitialiser")).clicked() {
                        edit = Editor::default();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        crate::settings::buttons(
                            ui,
                            changed && edit.capture.is_none(),
                            &mut apply,
                            &mut cancel,
                        );
                    });
                });
            },
        );
        if cancel || (!was_capturing && modal.should_close()) {
            return;
        }
        if apply {
            if let Err(e) = edit.draft.validate() {
                edit.error = e.to_string();
            } else if let Some(path) = &self.path
                && let Err(e) = config::save(path, &edit.draft.stored())
            {
                edit.error = e.to_string();
            } else {
                self.map = edit.draft.clone();
                edit.error.clear();
                ctx.request_repaint();
            }
        }
        self.edit = Some(edit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capturing_waits_for_the_key_after_left_and_right_modifiers() {
        let press = |key, modifiers| Event::Key {
            key,
            physical_key: Some(key),
            pressed: true,
            repeat: false,
            modifiers,
        };
        let both = Modifiers::CTRL | Modifiers::SHIFT;
        let mut events = vec![
            press(Key::ControlLeft, Modifiers::NONE),
            press(Key::ShiftRight, Modifiers::CTRL),
        ];
        assert_eq!(capture(&mut events), None);
        events.push(press(Key::F7, both));
        let (key, mods) = capture(&mut events).unwrap();
        assert_eq!(combo(key, mods), "Ctrl+Maj+F7");
        assert!(!valid("Ctrl+ShiftRight"));
        assert_eq!(capture(&mut events), None);
    }
    #[test]
    fn defaults_have_no_collisions_and_modes_respect_text_editors() -> io::Result<()> {
        let keys = Keys::default();
        let checked = Map::restore(keys.map.stored())?;
        assert_eq!(checked.0.len(), keys.map.0.len());
        let ctrl = Modifiers::COMMAND;
        let shift = ctrl | Modifiers::SHIFT;
        for (k, m, a) in [
            (Key::S, ctrl, Save),
            (Key::S, shift, SaveAs),
            (Key::H, shift, History),
            (Key::Enter, Modifiers::ALT, Properties),
            (Key::F3, Modifiers::SHIFT, Prev),
            (Key::F3, Modifiers::NONE, Next),
        ] {
            assert_eq!(keys.lookup(k, m, true), Some(a));
        }
        assert_eq!(keys.lookup(Key::Z, shift, false), Some(Redo));
        assert_eq!(keys.lookup(Key::C, ctrl, false), Some(Copy));
        assert_eq!(keys.lookup(Key::C, ctrl, true), None);
        assert_eq!(
            keys.lookup(Key::Insert, Modifiers::SHIFT, false),
            Some(Paste)
        );
        assert_eq!(keys.lookup(Key::Insert, Modifiers::NONE, true), None);
        Ok(())
    }
    #[test]
    fn extra_shortcuts_can_be_added_removed_and_reassigned() -> io::Result<()> {
        let mut keys = Keys::default();
        let index = keys.map.0.iter().position(|e| e.action == Find).unwrap();
        keys.map.assign(index, 1, Key::F7, Modifiers::NONE)?;
        assert!(keys.map.assign(index, 2, Key::F7, Modifiers::NONE).is_err());
        assert!(
            keys.map
                .assign(index, 2, Key::Insert, Modifiers::SHIFT)
                .is_err()
        );
        assert_eq!(keys.lookup(Key::F7, Modifiers::NONE, false), Some(Find));
        assert_eq!(keys.lookup(Key::F, Modifiers::COMMAND, false), Some(Find));
        let settings = serde_json::to_string(&keys.map.stored())?;
        keys.map = Map::restore(serde_json::from_str(&settings)?)?;
        assert_eq!(keys.lookup(Key::F7, Modifiers::NONE, false), Some(Find));
        keys.map.0[index].setting.remove(0);
        assert_eq!(keys.label(Find), "F7");
        let old: Setting = serde_json::from_str(r#"{"combo":"Ctrl+X","grid":true}"#)?;
        assert_eq!(old.extra, ["Maj+Suppr"]);
        Ok(())
    }
    #[test]
    fn preexisting_shortcuts_take_priority_over_new_commands() -> io::Result<()> {
        let saved = serde_json::from_str(r#"{"new":{"combo":"F11","grid":false}}"#)?;
        let keys = Keys {
            map: Map::restore(saved)?,
            ..Default::default()
        };
        assert_eq!(keys.lookup(Key::F11, Modifiers::NONE, false), Some(New));
        assert_eq!(keys.label(Fullscreen), "");
        assert!(
            keys.map
                .0
                .iter()
                .any(|e| e.action == Fullscreen && e.setting != e.factory)
        );
        Ok(())
    }
    #[test]
    fn edit_rejects_conflicts_and_persists_when_reopened() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("shortcuts.json");
        let mut keys = Keys::default();
        let i = keys
            .map
            .0
            .iter()
            .position(|row| row.action == Find)
            .unwrap();
        assert!(keys.map.assign(i, 0, Key::H, Modifiers::COMMAND).is_err());
        assert!(keys.map.assign(i, 0, Key::F, Modifiers::NONE).is_err());
        keys.map.assign(i, 0, Key::F7, Modifiers::NONE)?;
        keys.map.0[i].setting.grid = true;
        config::save(&path, &keys.map.stored())?;
        let restored = Keys {
            map: Map::restore(config::load(&path)?)?,
            ..Default::default()
        };
        assert_eq!(restored.label(Find), "F7");
        assert_eq!(restored.lookup(Key::F7, Modifiers::NONE, false), Some(Find));
        assert_eq!(restored.lookup(Key::F7, Modifiers::NONE, true), None);
        assert_eq!(restored.lookup(Key::F, Modifiers::COMMAND, false), None);
        assert_eq!(
            Keys::default().lookup(Key::F, Modifiers::COMMAND, false),
            Some(Find)
        );
        Ok(())
    }
}
