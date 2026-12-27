//! Each document owns an independent graph. Closing the tool preserves the sheet.
mod canvas;
mod crypto;
mod data;
mod eval;
mod figure;
mod files;
mod format;
mod groups;
mod run;
use crate::{interface::tr, theme::*};
use data::{Key as NodeId, *};
use eframe::egui::*;

#[derive(Default)]
pub(crate) struct Editor {
    open: bool,
    file: Option<files::Panel>,
    marked: std::collections::BTreeSet<NodeId>,
    run: run::Run,
    secrets: crypto::Session,
    sheet: Sheet,
    undo: Vec<Sheet>,
    redo: Vec<Sheet>,
    selection: Option<Item>,
    pending: Option<Pin>,
    camera: canvas::Camera,
    drag: Option<canvas::Drag>,
    status: String,
    draft: String,
    confirm_clear: bool,
    enlarged: Option<NodeId>,
}

impl Editor {
    pub fn toggle(&mut self) {
        self.cancel_drag();
        self.open = !self.open;
        if !self.open {
            self.run.invalidate();
            self.secrets = Default::default();
        }
    }

    fn select(&mut self, item: Option<Item>) {
        self.secrets.clear_draft();
        self.enlarged = None;
        self.marked.clear();
        if let Some(Item::Node(k)) = item {
            self.marked.insert(k);
        }
        self.selection = item;
        self.draft = match item {
            Some(Item::Node(k)) => self
                .sheet
                .nodes
                .get(&k)
                .map(|n| n.text.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.pending = None;
        self.confirm_clear = false;
        self.status.clear();
    }

    fn commit(&mut self, old: Sheet) {
        if old == self.sheet {
            return;
        }
        if self.undo.len() == 32 {
            self.undo.remove(0);
        }
        if !self.sheet.same_computation(&old) {
            self.secrets.retain(&old, &self.sheet);
            self.run.invalidate()
        }
        self.undo.push(old);
        self.redo.clear();
    }

    fn history(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(next) = from.pop() {
            if !self.sheet.same_computation(&next) {
                self.secrets = Default::default();
                self.run.invalidate()
            }
            to.push(std::mem::replace(&mut self.sheet, next));
            self.select(None);
            self.drag = None;
        }
    }

    fn add(&mut self, kind: Kind) {
        let at = self.camera.place(&self.sheet, kind);
        let old = self.sheet.clone();
        match self.sheet.add(kind, at) {
            Ok(k) => {
                self.commit(old);
                self.camera.reveal(&self.sheet.nodes[&k]);
                self.select(Some(Item::Node(k)));
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn connect(&mut self, a: Pin, b: Pin) {
        let old = self.sheet.clone();
        self.pending = None;
        if a == b {
            return;
        }
        match self.sheet.connect(a, b) {
            Ok(wire) => {
                self.commit(old);
                self.select(Some(Item::Wire(wire)));
            }
            Err(e) => self.status = e.to_string(),
        }
    }

    fn delete(&mut self) {
        if let Some(item) = self.selection {
            let old = self.sheet.clone();
            if self.marked.len() > 1 {
                for &k in &self.marked {
                    self.sheet.remove(Item::Node(k));
                }
            } else {
                self.sheet.remove(item);
            }
            self.commit(old);
            self.select(None);
        }
    }

    fn apply_text(&mut self, k: NodeId) {
        let old = self.sheet.clone();
        if let Some(n) = self.sheet.nodes.get_mut(&k) {
            let limit = if n.kind == Kind::Group || n.kind.boundary().is_some() {
                64
            } else {
                MAX_TEXT
            };
            n.text = self.draft.chars().take(limit).collect();
            self.draft.clone_from(&n.text);
            self.commit(old);
        }
    }

    fn menu(&mut self, ui: &mut Ui) {
        let mut group = "";
        for &kind in Kind::ALL {
            let spec = kind.spec();
            if spec.group == group {
                continue;
            }
            group = spec.group;
            ui.menu_button(group, |ui| {
                for &option in Kind::ALL {
                    let s = option.spec();
                    if option != Kind::Group && s.group == group && ui.button(s.title).clicked() {
                        self.add(option);
                        ui.close_kind(UiKind::Menu);
                    }
                }
            });
        }
    }

    fn example(&mut self, model: Sheet) {
        self.secrets = Default::default();
        self.run.invalidate();
        let old = std::mem::replace(&mut self.sheet, model);
        self.commit(old);
        self.camera.fit(&self.sheet);
        self.select(None);
    }

    /// Open the built-in example.
    pub(crate) fn demonstrate(&mut self) {
        self.open = true;
        self.example(Sheet::example());
        self.run.follow();
    }

    fn header(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            self.file_menu(ui);
            ui.menu_button(tr("Ajouter un nœud"), |ui| self.menu(ui));
            if ui.button(tr("Annotation")).clicked() {
                self.add(Kind::Note);
            }
            if ui
                .add_enabled(self.sheet.nodes.is_empty(), Button::new(tr("Exemple")))
                .clicked()
            {
                self.example(Sheet::example());
            }
            ui.separator();
            if ui
                .add_enabled(!self.undo.is_empty(), Button::new("↶"))
                .on_hover_text(tr("Annuler"))
                .clicked()
            {
                self.history(false);
            }
            if ui
                .add_enabled(!self.redo.is_empty(), Button::new("↷"))
                .on_hover_text(tr("Rétablir"))
                .clicked()
            {
                self.history(true);
            }
            if ui
                .add_enabled(self.selection.is_some(), Button::new(tr("Supprimer")))
                .clicked()
            {
                self.delete();
            }
            if ui
                .add_enabled(!self.sheet.nodes.is_empty(), Button::new(tr("Vider…")))
                .clicked()
            {
                self.confirm_clear = !self.confirm_clear;
            }
            ui.separator();
            if ui.small_button("−").clicked() {
                self.camera.zoom_at(1. / 1.2, None);
            }
            ui.label(small(format!("{:.0} %", self.camera.zoom * 100.)));
            if ui.small_button("+").clicked() {
                self.camera.zoom_at(1.2, None);
            }
            if ui.button(tr("Centrer")).clicked() {
                self.camera.fit(&self.sheet);
            }
            let counts = format!(
                "{} {} · {} {}",
                self.sheet.nodes.len(),
                tr("nœuds"),
                self.sheet.wires.len(),
                tr("liaisons")
            );
            let text = if ui.available_width() >= 130. {
                counts.clone()
            } else {
                format!("{} · {}", self.sheet.nodes.len(), self.sheet.wires.len())
            };
            ui.label(small(text)).on_hover_text(counts);
        });
        if self.confirm_clear {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Vider ce graphe ?"));
                if ui.button(tr("Vider")).clicked() {
                    let old = std::mem::take(&mut self.sheet);
                    self.commit(old);
                    self.camera = Default::default();
                    self.select(None);
                }
                if ui.button(tr("Annuler")).clicked() {
                    self.confirm_clear = false;
                }
            });
        }
    }

    fn footer(&mut self, ui: &mut Ui, model: Option<&hexaforge_models::Report>) {
        if self.marked.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(format!("{} {}", self.marked.len(), tr("nœuds")));
                if ui.button(tr("Encapsuler la sélection")).clicked() {
                    self.encapsulate();
                }
            });
        } else if let Some(pin) = self.pending
            && let Some((name, ty)) = self.sheet.pin(pin)
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(mono(
                    format!("{} · {}", tr(name), ty.name()),
                    canvas::color(ty),
                ));
                ui.label(tr("Choisissez le port à relier."));
                if ui.small_button(tr("Annuler")).clicked() {
                    self.pending = None;
                }
            });
        } else if let Some(Item::Node(k)) = self.selection
            && let Some(node) = self.sheet.nodes.get(&k)
        {
            let spec = node.spec();
            let title = spec.title.to_owned();
            let aes = node.kind == Kind::Aes;
            let editable = !aes && spec.initial.is_some();
            let text = node.kind == Kind::Note;
            let output = node.kind == Kind::ModelValue;
            let changed = node.text != self.draft;
            ui.horizontal_wrapped(|ui| {
                ui.label(mono(format!("#{k}  {title}"), colors().accent));
                if aes {
                    self.aes_settings(ui, k);
                }
                if self.enlarged.is_none()
                    && self.figure(k).is_some()
                    && ui.button(tr("Agrandir")).clicked()
                {
                    self.enlarged = Some(k);
                }
                if editable {
                    if output {
                        ui.menu_button(tr("Sorties"), |ui| {
                            let mut any = false;
                            for v in model.into_iter().flat_map(|m| &m.variables.locals) {
                                if matches!(
                                    v.binding,
                                    hexaforge_models::language::Binding::Output { .. }
                                ) {
                                    any = true;
                                    if ui.button(format!("{} · {}", v.path, v.value)).clicked() {
                                        self.draft.clone_from(&v.path);
                                        self.apply_text(k);
                                        ui.close();
                                    }
                                }
                            }
                            if !any {
                                ui.label(tr("Appliquez un modèle avec F5."));
                            }
                        });
                    }
                    let field = if text {
                        TextEdit::multiline(&mut self.draft).desired_rows(2)
                    } else if output {
                        TextEdit::singleline(&mut self.draft).hint_text(tr("Nom déclaré avec out"))
                    } else {
                        TextEdit::singleline(&mut self.draft)
                    };
                    let r = ui.add(
                        field
                            .id_salt(("node-value", k))
                            .char_limit(MAX_TEXT)
                            .desired_width((ui.available_width() - 140.).clamp(120., 540.)),
                    );
                    if ui
                        .add_enabled(changed, Button::new(tr("Appliquer")))
                        .clicked()
                        || (!text
                            && r.lost_focus()
                            && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter)))
                    {
                        self.apply_text(k);
                    }
                }
            });
            self.result_details(ui, k);
        } else if let Some(Item::Wire(w)) = self.selection {
            if let Some((_, ty)) = self.sheet.pin(w.from) {
                ui.label(mono(
                    format!("#{}  →  #{}    ·    {}", w.from.key, w.to.key, ty.name()),
                    canvas::color(ty),
                ));
            }
        } else {
            ui.label(small(tr("Reliez les ports de même couleur. Glissez sur le fond pour déplacer la vue, utilisez la molette pour zoomer.")));
        }
        if !self.status.is_empty() {
            ui.colored_label(colors().warning, &self.status);
        }
    }

    fn draw(&mut self, ui: &mut Ui, model: Option<&hexaforge_models::Report>) {
        self.header(ui);
        self.commands(ui);
        self.file_panel(ui);
        ui.separator();
        if !self.enlarged_figure(ui) {
            self.canvas(ui);
        }
        self.footer(ui, model);
    }

    fn show(
        &mut self,
        ctx: &Context,
        enabled: bool,
        tab: crate::timeline::TabId,
        model: Option<&hexaforge_models::Report>,
    ) {
        if !self.open {
            return;
        }
        let mut open = true;
        crate::secondary::tool(
            ctx,
            Id::unique(("data-graph", tab)),
            "Graphe de données",
            &mut open,
            enabled,
            |window| window.default_size([918., 610.]).resizable(true),
            |ui| self.draw(ui, model),
        );
        if !open {
            self.toggle();
        }
    }
}

#[cfg(test)]
mod tests;
