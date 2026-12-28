use super::*;
use crate::{interface::tr, navigation::Move, shortcuts::Keys};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    Editor,
    Tabs,
    Main,
    File,
    Edit,
    Search,
    Marks,
    Display,
    Tools,
}
impl Place {
    fn label(self) -> &'static str {
        match self {
            Self::Editor => "Clic droit · éditeur",
            Self::Tabs => "Clic droit · onglet",
            Self::Main => "Barre de menus",
            Self::File => "Fichier",
            Self::Edit => "Édition",
            Self::Search => "Recherche",
            Self::Marks => "Signets",
            Self::Display => "Affichage",
            Self::Tools => "Outils",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Item {
    id: String,
    title: String,
    submenu: String,
}
/// Identifier of a line between two groups of commands.
const LINE: &str = "-";
impl Item {
    fn line(submenu: &str) -> Self {
        Self::new(LINE, submenu)
    }
    fn new(id: &str, submenu: &str) -> Self {
        Self {
            id: id.into(),
            title: String::new(),
            submenu: submenu.into(),
        }
    }
    fn draw(&self, ui: &mut Ui, keys: &Keys, t: &Tab, action: &mut Option<Action>) {
        if self.id == LINE {
            ui.separator();
            return;
        }
        let Some((_, label, command)) = keys.catalog().find(|&(id, _, _)| id == self.id) else {
            return;
        };
        let pointer = match command {
            Navigate(Move::PointerLe) => Some(t.pointer(true).ok()),
            Navigate(Move::PointerBe) => Some(t.pointer(false).ok()),
            _ => None,
        };
        let mut title = if self.title.trim().is_empty() {
            let name = translated(label);
            // The submenu already says that these commands copy.
            match command {
                CopyFormat(_) if !self.submenu.trim().is_empty() => {
                    name.split_once(" · ").map_or(name, |(_, format)| format)
                }
                _ => name,
            }
        } else {
            self.title.trim()
        }
        .to_owned();
        if let Some(Some((address, _))) = pointer {
            title += &format!("  ·  0x{address:X}");
        }
        let enabled = match command {
            ShowFolder | OpenExternal => t.source_path().is_some(),
            Navigate(_) => !t.doc.is_empty() && pointer != Some(None),
            _ => available(command, t),
        };
        if ui
            .add_enabled(
                enabled,
                Button::new((Icon::Command(command).atom(), title))
                    .shortcut_text(keys.label(command)),
            )
            .clicked()
        {
            *action = Some(command);
            ui.close();
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Menu {
    name: String,
    place: Place,
    items: Vec<Item>,
}
impl Menu {
    fn draw(&self, ui: &mut Ui, keys: &Keys, t: &Tab, action: &mut Option<Action>) {
        let mut drawn = std::collections::BTreeSet::new();
        for entry in &self.items {
            let group = entry.submenu.trim();
            if group.is_empty() {
                entry.draw(ui, keys, t, action);
            } else if drawn.insert(group) {
                // The submenu shows the icon of its first command.
                let first = keys
                    .catalog()
                    .find(|&(id, _, _)| id == entry.id)
                    .map(|(_, _, a)| Icon::Command(a));
                ui.menu_button((Icon::slot(first), tr(group)), |ui| {
                    for item in self.items.iter().filter(|m| m.submenu.trim() == group) {
                        item.draw(ui, keys, t, action);
                    }
                });
            }
        }
    }
    fn edit(&mut self, ui: &mut Ui, keys: &Keys, height: f32) {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Emplacement")));
            ComboBox::from_id_salt("place")
                .width(166.)
                .selected_text(tr(self.place.label()))
                .show_ui(ui, |ui| {
                    for p in [
                        Place::Editor,
                        Place::Tabs,
                        Place::Main,
                        Place::File,
                        Place::Edit,
                        Place::Search,
                        Place::Marks,
                        Place::Display,
                        Place::Tools,
                    ] {
                        ui.selectable_value(&mut self.place, p, tr(p.label()));
                    }
                });
            ui.label(small(tr("Nom")));
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .char_limit(48)
                    .desired_width(159.),
            );
            ui.menu_button(tr("Ajouter…"), |ui| {
                ui.set_width(300.);
                let mut commands = keys.catalog().collect::<Vec<_>>();
                commands.sort_by_key(|(_, name, _)| name.to_lowercase());
                if ui.button(tr("Séparateur")).clicked() {
                    self.items.push(Item::line(""));
                    ui.close();
                }
                ui.separator();
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    for (id, name, _) in commands {
                        if ui
                            .add_enabled(!self.items.iter().any(|e| e.id == id), Button::new(name))
                            .clicked()
                        {
                            self.items.push(Item::new(id, ""));
                            ui.close();
                        }
                    }
                });
            });
        });
        ui.label(small(tr("Donnez le même nom de sous-menu aux commandes à regrouper. Un champ vide conserve le libellé ou le niveau d’origine.")));
        ui.separator();
        let mut movement = None;
        let mut remove = None;
        let count = self.items.len();
        ScrollArea::both()
            .max_height(height)
            .auto_shrink([false, false])
            .id_salt("menu-entries")
            .show(ui, |ui| {
                Grid::new("menu-customization")
                    .num_columns(4)
                    .spacing(vec2(8., 6.))
                    .striped(true)
                    .show(ui, |ui| {
                        for name in ["COMMANDE", "LIBELLÉ", "SOUS-MENU", "ORDRE"] {
                            ui.label(small(tr(name)));
                        }
                        ui.end_row();
                        for (i, entry) in self.items.iter_mut().enumerate() {
                            let name = keys.catalog().find(|(id, _, _)| *id == entry.id).map_or(
                                if entry.id == LINE {
                                    "Séparateur"
                                } else {
                                    &entry.id
                                },
                                |v| v.1,
                            );
                            ui.allocate_ui_with_layout(
                                vec2(164., 25.),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.set_width(164.);
                                    ui.add(Label::new(crate::interface::command(name)).truncate())
                                        .on_hover_text(crate::interface::command(name));
                                },
                            );
                            ui.add_enabled(
                                entry.id != LINE,
                                TextEdit::singleline(&mut entry.title)
                                    .min_size(vec2(150., 25.))
                                    .desired_width(150.)
                                    .char_limit(70)
                                    .hint_text(name),
                            );
                            ui.add(
                                TextEdit::singleline(&mut entry.submenu)
                                    .min_size(vec2(136., 25.))
                                    .desired_width(136.)
                                    .char_limit(48),
                            );
                            ui.horizontal(|ui| {
                                if ui.add_enabled(i > 0, Button::new(tr("Haut"))).clicked() {
                                    movement = Some((i, i - 1));
                                }
                                if ui
                                    .add_enabled(i + 1 < count, Button::new(tr("Bas")))
                                    .clicked()
                                {
                                    movement = Some((i, i + 1));
                                }
                                if ui.button("×").on_hover_text(tr("Retirer")).clicked() {
                                    remove = Some(i);
                                }
                            });
                            ui.end_row();
                        }
                    });
                if count == 0 {
                    ui.label(small(tr("Utilisez Ajouter pour choisir une commande.")));
                }
            });
        if let Some((a, b)) = movement {
            self.items.swap(a, b);
        }
        if let Some(i) = remove {
            self.items.remove(i);
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Menus(Vec<Menu>);
impl Menus {
    /// Contents of the editor menu before it was completed.
    fn earlier() -> Vec<Item> {
        [
            ("cut", ""),
            ("copy", ""),
            ("paste", ""),
            ("copy-as", "Formats"),
            ("paste-as", "Formats"),
            ("select_all", "Sélection"),
            ("rectangle", "Sélection"),
            ("find", ""),
            ("goto", ""),
            ("quick-bookmark", ""),
            ("checksums", ""),
        ]
        .into_iter()
        .map(|(id, group)| Item::new(id, group))
        .collect()
    }
    /// Replaces a saved editor menu that was never customized.
    pub(super) fn upgrade(&mut self) {
        let earlier = Self::earlier();
        for menu in &mut self.0 {
            if menu.place == Place::Editor && menu.items == earlier {
                menu.items = Self::editor();
            }
        }
    }
    fn editor() -> Vec<Item> {
        const COPY: &str = "Copier en tant que";
        const PASTE: &str = "Coller en tant que";
        const SELECT: &str = "Sélection";
        const FOLLOW: &str = "Suivre la sélection";
        const MODEL: &str = "Modèle";
        let mut items = Vec::new();
        let mut add = |list: &[(&str, &str)]| {
            items.extend(list.iter().map(|(id, group)| Item::new(id, group)));
        };
        add(&[
            ("undo", ""),
            ("redo", ""),
            (LINE, ""),
            ("cut", ""),
            ("copy", ""),
        ]);
        for (id, ..) in crate::transfer::COPIES {
            if *id == "copy-c" {
                add(&[(LINE, COPY)]);
            }
            add(&[(id, COPY)]);
        }
        add(&[
            (LINE, COPY),
            ("copy-as", COPY),
            ("paste", ""),
            ("paste-text", PASTE),
            ("paste-as", PASTE),
            (LINE, ""),
            ("select_all", ""),
            ("goto", ""),
            ("reverse", ""),
            ("rectangle", SELECT),
            ("select-word", SELECT),
            ("select-line", SELECT),
            (LINE, SELECT),
            ("pin-start", SELECT),
            ("pin-end", SELECT),
            ("pin-select", SELECT),
            (LINE, ""),
            ("base", ""),
            ("resize-file", ""),
            ("insert-bytes", ""),
            ("delete-selection", ""),
            ("fill-bytes", ""),
            ("operations", ""),
            ("insert", ""),
            ("pointer-le", FOLLOW),
            ("pointer-be", FOLLOW),
            ("grid-pages", ""),
            (LINE, ""),
            ("quick-bookmark", ""),
            ("add-bookmark", ""),
            ("range-view", ""),
            ("find-selection", ""),
            ("find", ""),
            ("color-rules", ""),
            ("decode-selection", ""),
            ("checksums", ""),
            ("run-model", MODEL),
            ("select-field", MODEL),
            ("select-parent", MODEL),
            ("structure", MODEL),
        ]);
        items
    }
}
impl Default for Menus {
    fn default() -> Self {
        Self(vec![
            Menu {
                name: "Éditeur".into(),
                place: Place::Editor,
                items: Self::editor(),
            },
            Menu {
                name: "Onglets".into(),
                place: Place::Tabs,
                items: [
                    "rename-tab",
                    "copy-path",
                    "rename-file",
                    "trash-file",
                    "compose-mail",
                    "show-folder",
                    "open-external",
                    "properties",
                    "close",
                ]
                .into_iter()
                .map(|id| Item::new(id, ""))
                .collect(),
            },
        ])
    }
}
impl Menus {
    pub fn validate(&self) -> io::Result<()> {
        let mut names = std::collections::BTreeSet::new();
        for m in &self.0 {
            if m.name.trim().is_empty() || !names.insert(m.name.trim().to_lowercase()) {
                return Err(io::Error::other(tr(
                    "Chaque menu doit avoir un nom distinct",
                )));
            }
        }
        Ok(())
    }
    pub fn edit(&mut self, ui: &mut Ui, index: &mut usize, keys: &Keys, height: f32) {
        ui.horizontal_wrapped(|ui| {
            if !self.0.is_empty() {
                ComboBox::from_id_salt("editing-menu")
                    .width(178.)
                    .selected_text(&self.0[*index].name)
                    .show_ui(ui, |ui| {
                        for (i, m) in self.0.iter().enumerate() {
                            ui.selectable_value(index, i, &m.name);
                        }
                    });
            }
            if ui.button(tr("Nouveau menu")).clicked() {
                *index = self.0.len();
                let mut n = *index + 1;
                while self.0.iter().any(|m| m.name == format!("Menu {n}")) {
                    n += 1;
                }
                self.0.push(Menu {
                    name: format!("Menu {n}"),
                    place: Place::Main,
                    items: Vec::new(),
                });
            }
            if ui
                .add_enabled(*index > 0, Button::new(tr("Haut")))
                .clicked()
            {
                self.0.swap(*index, *index - 1);
                *index -= 1;
            }
            if ui
                .add_enabled(*index + 1 < self.0.len(), Button::new(tr("Bas")))
                .clicked()
            {
                self.0.swap(*index, *index + 1);
                *index += 1;
            }
            if ui
                .add_enabled(!self.0.is_empty(), Button::new(tr("Supprimer")))
                .clicked()
            {
                self.0.remove(*index);
                *index = (*index).min(self.0.len().saturating_sub(1));
            }
        });
        if let Some(m) = self.0.get_mut(*index) {
            ui.push_id(*index, |ui| m.edit(ui, keys, height));
        }
    }
}
impl Toolbar {
    pub fn menu_at(
        &self,
        place: Place,
        ui: &mut Ui,
        keys: &Keys,
        t: &Tab,
        action: &mut Option<Action>,
    ) {
        let mut first = true;
        for m in self
            .settings
            .menus
            .0
            .iter()
            .filter(|m| m.place == place && !m.items.is_empty())
        {
            match place {
                Place::Editor | Place::Tabs => {
                    if !first {
                        ui.separator();
                    }
                    // A long menu scrolls inside a small window.
                    ui.spacing_mut().button_padding.y = 1.;
                    ui.spacing_mut().interact_size.y = ui_size() + 8.;
                    let height = ui.ctx().content_rect().height() - 24.;
                    ui.set_max_height(height);
                    ScrollArea::vertical()
                        .max_height(height)
                        .show(ui, |ui| m.draw(ui, keys, t, action));
                }
                _ => {
                    ui.menu_button(&m.name, |ui| m.draw(ui, keys, t, action));
                }
            }
            first = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn menu_actions_have_stable_identifiers() {
        let keys = Keys::default();
        let mut menus = Menus::default();
        for m in &menus.0 {
            for item in &m.items {
                assert!(
                    item.id == LINE || keys.catalog().any(|(id, _, _)| id == item.id),
                    "{}",
                    item.id
                );
            }
        }
        // A saved menu is completed only if it was never customized.
        let complete = menus.clone();
        menus.0[0].items = Menus::earlier();
        menus.upgrade();
        assert_eq!(menus, complete);
        menus.0[0].items = Menus::earlier();
        menus.0[0].items.pop();
        let custom = menus.clone();
        menus.upgrade();
        assert_eq!(menus, custom);
        menus.0[1].items[0].submenu = "Source".into();
        menus.0[0].items[0].title = "Découper".into();
        let json = serde_json::to_string(&menus).unwrap();
        assert_eq!(serde_json::from_str::<Menus>(&json).unwrap(), menus);
    }
}
