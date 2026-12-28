use super::{App, Section};
use crate::interface::say;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Sort {
    Name,
    Modified,
    Original,
}
impl Section {
    pub(super) fn slot(self) -> usize {
        match self {
            Self::Project => 0,
            Self::Open => 1,
            Self::Favorites => 2,
            Self::Projects => 3,
            Self::Recent => 4,
            Self::Annotated => 5,
            Self::Directory | Self::Sync(_) => 6,
        }
    }
    pub(super) fn original(self) -> &'static str {
        match self {
            Self::Projects | Self::Recent => tr("Dernier accès"),
            Self::Project => tr("Manuel"),
            Self::Open => tr("Ordre des onglets"),
            Self::Favorites => tr("Dernier ajout"),
            _ => tr("Ordre initial"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Layout {
    pub visible: [bool; 7],
    pub(super) sort: [Sort; 7],
    pub paths: bool,
    pub headers: bool,
    pub modified: bool,
    pub stars: bool,
}
impl Default for Layout {
    fn default() -> Self {
        let mut sort = [Sort::Name; 7];
        for s in [Section::Projects, Section::Recent] {
            sort[s.slot()] = Sort::Original;
        }
        Self {
            visible: [true; 7],
            sort,
            paths: false,
            headers: true,
            modified: true,
            stars: true,
        }
    }
}
impl Layout {
    pub fn first(&self) -> Option<Section> {
        Section::MAIN.into_iter().find(|s| self.visible[s.slot()])
    }
    pub fn shows(&self, section: Section) -> bool {
        matches!(section, Section::Sync(_)) || self.visible[section.slot()]
    }
    pub fn label(&self, s: impl Into<String>) -> RichText {
        let label = RichText::new(s);
        if self.headers {
            label.strong().extra_letter_spacing(0.35)
        } else {
            label
        }
    }

    fn edit(&mut self, ui: &mut Ui) {
        ui.heading(tr("Réglages de l’explorateur"));
        ui.separator();
        Grid::new("workspace-sections")
            .spacing([32., 5.])
            .show(ui, |ui| {
                ui.strong(tr("Sections visibles"));
                ui.strong(tr("Trier par"));
                ui.end_row();
                for section in Section::MAIN {
                    let i = section.slot();
                    ui.checkbox(&mut self.visible[i], section.label());
                    let sort = &mut self.sort[i];
                    let label = |order| match order {
                        Sort::Name => tr("Nom"),
                        Sort::Modified => tr("Date de modification"),
                        Sort::Original => section.original(),
                    };
                    ComboBox::from_id_salt(i)
                        .width(206.)
                        .selected_text(label(*sort))
                        .show_ui(ui, |ui| {
                            for order in [Sort::Name, Sort::Modified, Sort::Original] {
                                ui.selectable_value(sort, order, label(order));
                            }
                        });
                    ui.end_row();
                }
            });
        ui.separator();
        ui.strong(tr("Apparence"));
        ui.checkbox(&mut self.headers, tr("Accentuer les en-têtes"));
        ui.checkbox(&mut self.modified, tr("Onglets modifiés en gras"));
        ui.checkbox(&mut self.stars, tr("Étoiles dans les favoris"));
        ui.checkbox(&mut self.paths, tr("Afficher les chemins sous les noms"));
        if self.first().is_none() {
            ui.colored_label(colors().warning, tr("Gardez au moins une section visible."));
        }
    }
}

impl App {
    pub fn project_layout_modal(&mut self, ctx: &Context) {
        let Some(mut layout) = self.projects.options.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("project-layout"),
            "Réglages de l’explorateur",
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(280., 490.));
                ScrollArea::both()
                    .max_height((ctx.content_rect().height() - 155.).max(95.))
                    .show(ui, |ui| layout.edit(ui));
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    apply = ui
                        .add_enabled(layout.first().is_some(), Button::new(tr("Appliquer")))
                        .clicked();
                    cancel = ui.button(tr("Annuler")).clicked();
                    if ui.button(tr("Par défaut")).clicked() {
                        layout = Layout::default();
                    }
                });
            },
        );
        if apply {
            self.projects.library.layout = layout;
            if !layout.shows(self.projects.explorer.section)
                && let Some(first) = layout.first()
            {
                self.projects.select_section(first);
            }
            if let Err(e) = self.projects.persist() {
                self.message = say!("Réglages non enregistrés — {e}" => "Settings not saved — {e}");
            }
        } else if !cancel && !modal.should_close() {
            self.projects.options = Some(layout);
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Drag(pub usize);
#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::{
        Library, Manifest,
        storage::{Detached, View},
    };
    use std::io;

    #[test]
    fn drag_preserves_every_link_in_both_directions() -> io::Result<()> {
        for from in 0..4 {
            for target in 0..4 {
                for after in [true, false] {
                    let mut data = Manifest::default();
                    for name in ["data.bin", "other", "model.bt", "third"] {
                        data.add(name.into(), None)?;
                    }
                    data.active = Some(3);
                    data.model = Some((2, 0));
                    data.groups.push("Mesures".into());
                    data.members[target].group = "Mesures".into();
                    data.detached.push(Detached {
                        name: "saved".into(),
                        mapped: None,
                        group: String::new(),
                        view: Some(View::positioned(5, None, false)),
                        peer: Some((1, true)),
                    });
                    let moved = data.members[from].path.clone();
                    let destination = data.members[target].path.clone();
                    let changed = data.move_member(from, target, after);
                    data.validate()?;
                    assert_eq!(changed, from != target);
                    assert!(data.members[data.active.unwrap()].path.ends_with("third"));
                    let (a, b) = data.model.unwrap();
                    assert!(data.members[a].path.ends_with("model.bt"));
                    assert!(data.members[b].path.ends_with("data.bin"));
                    assert!(
                        data.members[data.detached[0].peer.unwrap().0]
                            .path
                            .ends_with("other")
                    );
                    let pos = data.find(&moved, None).unwrap();
                    assert_eq!(data.members[pos].group, "Mesures");
                    if changed {
                        let dest = data.find(&destination, None).unwrap();
                        assert_eq!(pos as i32 - dest as i32, if after { 1 } else { -1 });
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn legacy_settings_default_to_access_order_and_customizations_round_trip() -> io::Result<()> {
        let mut library: Library = serde_json::from_str(r#"{"recent":[],"favorites":[]}"#)?;
        assert!(library.layout.sort[Section::Recent.slot()] == Sort::Original);
        assert!(library.layout.sort[Section::Projects.slot()] == Sort::Original);
        library.layout.sort[Section::Recent.slot()] = Sort::Name;
        library.layout.visible[Section::Project.slot()] = false;
        library.layout.stars = false;
        let copy: Library = serde_json::from_slice(&serde_json::to_vec(&library)?)?;
        assert!(copy.layout == library.layout);
        assert!(copy.layout.first() == Some(Section::Open));
        assert!(copy.layout.shows(Section::Sync(2)));
        Ok(())
    }
}
