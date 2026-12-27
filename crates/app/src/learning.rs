//! Interactive help follows the real editor, including keyboard and menu actions.
//! The profile keeps only the simplified mode and the names of discovered tools.
#[cfg(test)]
mod tests;
mod ui;

use crate::{
    Action, App, Tab, config, interface::tr, shortcuts::Keys, text_view::Syntax, theme::*,
    timeline::TabId, toolbar,
};
use eframe::egui::*;
use hexaforge_core::{Access, Document};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Feature {
    Text,
    Select,
    Decode,
    Detach,
    Find,
    Journal,
}

impl Feature {
    const ALL: [Self; 6] = [
        Self::Text,
        Self::Select,
        Self::Decode,
        Self::Detach,
        Self::Find,
        Self::Journal,
    ];
    fn label(self) -> &'static str {
        tr(match self {
            Self::Text => "Vue texte",
            Self::Select => "Tout sélectionner",
            Self::Decode => "Sélection décodée",
            Self::Detach => "Fenêtre indépendante",
            Self::Find => "Recherche",
            Self::Journal => "Journal",
        })
    }
    fn hint(self) -> &'static str {
        tr(match self {
            Self::Text => {
                "Lisez les mêmes octets comme du texte. Le codage se règle dans la barre d’état."
            }
            Self::Select => "Sélectionnez tous les octets du document actif.",
            Self::Decode => "Lisez la sélection dans un autre encodage, sans convertir le fichier.",
            Self::Detach => {
                "Dans Sélection décodée, cliquez sur Détacher si la fenêtre est intégrée."
            }
            Self::Find => "Recherchez des octets ou du texte dans le document actif.",
            Self::Journal => "Consultez les diagnostics et le système de fenêtres utilisé.",
        })
    }
    fn action(self) -> Option<Action> {
        Some(match self {
            Self::Text => Action::TextView,
            Self::Select => Action::All,
            Self::Decode => Action::DecodeSelection,
            Self::Detach => return None,
            Self::Find => Action::Find,
            Self::Journal => Action::Diagnostics,
        })
    }
}

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(default)]
pub(crate) struct Progress {
    simple: bool,
    discovered: BTreeSet<Feature>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Topic {
    Text,
    Windows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Text,
    Select,
    Hex,
    Decode,
    Detach,
    Move,
    Done,
}

struct Tour {
    topic: Topic,
    target: TabId,
    step: Step,
}
impl Tour {
    fn new(topic: Topic, target: TabId) -> Self {
        Self {
            topic,
            target,
            step: if topic == Topic::Text {
                Step::Text
            } else {
                Step::Select
            },
        }
    }
    fn update(&mut self, tab: &Tab, decoded: bool, detached: bool) {
        if self.target != tab.id || self.step == Step::Done {
            return;
        }
        let selected =
            !tab.doc.is_empty() && tab.cursor.selection(tab.doc.len()) == Some(0..tab.doc.len());
        self.step = match self.topic {
            Topic::Text if self.step == Step::Hex && !tab.text.visible => Step::Done,
            Topic::Text if !tab.text.visible => Step::Text,
            Topic::Text if selected || self.step == Step::Hex => Step::Hex,
            Topic::Windows if !selected => Step::Select,
            Topic::Windows if !decoded => Step::Decode,
            Topic::Windows if !detached => Step::Detach,
            Topic::Windows => Step::Move,
            Topic::Text => Step::Select,
        };
    }
}

#[derive(Default)]
pub(crate) struct Guide {
    progress: Progress,
    last_attempt: Progress,
    path: Option<PathBuf>,
    // Holding a window open must not mark it again after a reset.
    previous: [bool; Feature::ALL.len()],
    open: bool,
    tour: Option<Tour>,
    example: Option<TabId>,
    use_current: bool,
}

impl Guide {
    pub fn load(&mut self) -> io::Result<()> {
        self.restore(config::path("guide-progress.json")?)
    }
    fn restore(&mut self, path: PathBuf) -> io::Result<()> {
        self.progress = config::load(&path)?;
        self.last_attempt = self.progress.clone();
        self.path = Some(path);
        Ok(())
    }
    fn save(&mut self) -> io::Result<()> {
        if self.progress == self.last_attempt {
            return Ok(());
        }
        // A write failure is reported once. Retry on the next change, never on every frame.
        self.last_attempt = self.progress.clone();
        if let Some(path) = &self.path {
            config::save(path, &self.progress)?;
        }
        Ok(())
    }
    fn observe(&mut self, state: [bool; Feature::ALL.len()]) {
        for (i, feature) in Feature::ALL.into_iter().enumerate() {
            if state[i] && !self.previous[i] {
                self.progress.discovered.insert(feature);
            }
        }
        self.previous = state;
    }
    pub fn simple(&self) -> bool {
        self.progress.simple
    }
    pub fn open(&mut self) {
        self.open = true;
        self.tour = None;
    }
    pub fn dismiss(&mut self) -> bool {
        self.tour = None;
        std::mem::take(&mut self.open)
    }
}

impl App {
    fn start_tour(&mut self, topic: Topic, current: bool) {
        self.home.hide();
        if !current {
            if let Some(i) = self.tabs.iter().position(|tab| {
                Some(tab.id) == self.learning.example
                    && tab.source_path().is_none()
                    && !tab.doc.dirty()
                    && !tab.doc.capabilities().editable()
            }) {
                self.active = i;
            } else {
                let mut sample = Tab {
                    doc: Document::from_bytes(
                        include_bytes!("../../../examples/formatting/capteurs.cpp").to_vec(),
                        Access::ReadOnly,
                    ),
                    alias: "capteurs.cpp".into(),
                    ..Default::default()
                };
                sample.text.set_syntax(Syntax::Cpp);
                self.learning.example = Some(sample.id);
                self.add_tab(sample);
            }
        }
        self.learning.open = true;
        self.learning.tour = Some(Tour::new(topic, self.tabs[self.active].id));
    }

    pub(crate) fn learning_panel(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let tab = &self.tabs[self.active];
        let guide = &mut self.learning;
        let detached = self.decoded.detached(ui.ctx());
        guide.observe([
            tab.text.visible,
            !tab.doc.is_empty() && tab.cursor.selection(tab.doc.len()) == Some(0..tab.doc.len()),
            self.decoded.visible,
            detached,
            self.search || self.text_search.is_some(),
            self.journal.visible,
        ]);
        if guide.open {
            if let Some(tour) = &mut guide.tour {
                if !self.tabs.iter().any(|t| t.id == tour.target) {
                    guide.tour = None;
                } else if !self.home.visible() {
                    tour.update(tab, self.decoded.visible, detached);
                }
            }
            let mut start = None;
            Panel::top("learning")
                .frame(strip(colors().row))
                .show(ui, |ui| {
                    if guide.tour.is_some() {
                        guide.lesson(ui, tab, self.home.visible(), &self.keys, action);
                    } else {
                        start = guide.chooser(ui, tab, &self.keys);
                    }
                });
            if let Some((topic, current)) = start {
                self.start_tour(topic, current);
                ui.ctx().request_repaint();
            }
        }
        if let Err(e) = self.learning.save() {
            self.message = format!("Prise en main — {e}");
        }
    }
}
