use super::*;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Action {
    Import,
    Export,
    ImHex,
    Insert,
    Save(NodeId),
}

impl Action {
    fn title(self) -> &'static str {
        tr(match self {
            Self::Import => "Importer un graphe…",
            Self::ImHex => "Exporter pour ImHex…",
            Self::Export => "Exporter le graphe…",
            Self::Insert => "Insérer un nœud…",
            Self::Save(_) => "Exporter ce nœud…",
        })
    }
    fn save(self) -> bool {
        matches!(self, Self::Export | Self::Save(_) | Self::ImHex)
    }
    fn path(self) -> Option<PathBuf> {
        let dialog = if self.save() {
            crate::locations::WriteGraph
        } else {
            crate::locations::ReadGraph
        }
        .dialog()
        .set_title(self.title())
        .add_filter(tr("Graphe de données"), &["hexnode"]);
        if self.save() {
            dialog.set_file_name("graphe.hexnode").save_file()
        } else {
            dialog.pick_file()
        }
    }
}

pub(super) struct Panel {
    action: Action,
    path: String,
}

impl Editor {
    pub(super) fn mark(&mut self, k: NodeId) {
        let mut marked = std::mem::take(&mut self.marked);
        if !marked.remove(&k) {
            marked.insert(k);
        }
        self.select(marked.last().copied().map(Item::Node));
        self.marked = marked;
    }

    pub(super) fn encapsulate(&mut self) {
        match self.sheet.pack(&self.marked) {
            Ok((sheet, k)) => {
                self.example(sheet);
                self.select(Some(Item::Node(k)));
            }
            Err(e) => self.status = e.to_owned(),
        }
    }

    pub(super) fn file_menu(&mut self, ui: &mut Ui) {
        ui.menu_button(tr("Graphe"), |ui| {
            let selected = match self.selection {
                Some(Item::Node(k))
                    if self.marked.len() == 1 && self.sheet.nodes[&k].group.is_some() =>
                {
                    Some(k)
                }
                _ => None,
            };
            for action in [
                Action::Import,
                Action::Export,
                Action::Insert,
                Action::ImHex,
            ] {
                if ui.button(action.title()).clicked() {
                    self.file = Some(Panel {
                        action,
                        path: String::new(),
                    });
                    self.status.clear();
                    ui.close();
                }
            }
            ui.separator();
            if ui
                .add_enabled(
                    !self.marked.is_empty(),
                    Button::new(tr("Encapsuler la sélection")),
                )
                .on_hover_text(tr("Ctrl+clic pour sélectionner plusieurs nœuds."))
                .clicked()
            {
                self.encapsulate();
                ui.close();
            }
            if let Some(k) = selected {
                if ui.button(tr("Ouvrir une copie du contenu")).clicked() {
                    let inner = self.sheet.nodes[&k].group.as_deref().unwrap().clone();
                    self.example(inner);
                    ui.close();
                }
                let action = Action::Save(k);
                if ui.button(action.title()).clicked() {
                    self.file = Some(Panel {
                        action,
                        path: String::new(),
                    });
                    self.status.clear();
                    ui.close();
                }
            }
        });
    }

    fn transfer(&mut self, action: Action, path: &Path) -> Result<(), String> {
        match action {
            Action::Import => {
                let sheet = Sheet::read(path)?;
                self.example(sheet);
            }
            Action::Insert => {
                let sheet = Sheet::read(path)?;
                let single = if sheet.nodes.len() == 1 {
                    sheet
                        .nodes
                        .values()
                        .next()
                        .filter(|n| n.kind == Kind::Group)
                } else {
                    None
                };
                let (name, inner) = if let Some(n) = single {
                    (n.text.clone(), n.group.as_deref().unwrap().clone())
                } else {
                    (
                        path.file_stem()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        sheet,
                    )
                };
                let old = self.sheet.clone();
                let at = self.camera.place(&self.sheet, Kind::Group);
                let key = self.sheet.insert_group(inner, &name, at)?;
                self.commit(old);
                self.camera.reveal(&self.sheet.nodes[&key]);
                self.select(Some(Item::Node(key)));
            }
            Action::ImHex => self.sheet.expanded()?.write(path, None)?,
            Action::Export => self.sheet.write(path, None)?,
            Action::Save(k) => self.sheet.write(path, Some(k))?,
        }
        Ok(())
    }

    pub(super) fn file_panel(&mut self, ui: &mut Ui) {
        let Some(mut file) = self.file.take() else {
            return;
        };
        let mut keep = true;
        ui.horizontal_wrapped(|ui| {
            let action = file.action;
            ui.label(action.title());
            let response = ui.add(
                TextEdit::singleline(&mut file.path)
                    .desired_width(310.)
                    .hint_text("*.hexnode"),
            );
            if ui.small_button(tr("Parcourir…")).clicked()
                && let Some(path) = action.path()
            {
                file.path = path.to_string_lossy().into_owned();
            }
            let confirm = ui
                .add_enabled(!file.path.is_empty(), Button::new(tr("Confirmer")))
                .clicked()
                || (response.lost_focus()
                    && !file.path.is_empty()
                    && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)));
            if confirm {
                let mut path = PathBuf::from(&file.path);
                if action.save() && path.extension().is_none() {
                    path.set_extension("hexnode");
                }
                match self.transfer(action, &path) {
                    Ok(()) => {
                        keep = false;
                        self.status = format!("{} · {}", tr("Terminé"), path.display());
                    }
                    Err(e) => self.status = e,
                }
            }
            if ui.button(tr("Annuler")).clicked() {
                keep = false;
                self.status.clear()
            }
        });
        if keep {
            self.file = Some(file)
        }
    }
}
