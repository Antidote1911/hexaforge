//! The guided tour lights up one part of the real window at a time and explains
//! it in a card next to it. Next is always available: no exercise can block it.
mod samples;
mod steps;
#[cfg(test)]
mod tests;
mod ui;

use crate::interface::say;
use crate::{
    Action, App, Tab, config, home::Page, interface::tr, shortcuts::Keys, text_view::Syntax,
    theme::*, timeline::TabId, toolbar, workspace::Kind,
};
use eframe::egui::*;
use hexaforge_core::{Access, Document};
use samples::Sample;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::PathBuf};
pub(crate) use steps::Show;
use steps::{STEPS, Step};

/// Bytes selected in the example: `#include`.
const WORD: std::ops::Range<u64> = 0..8;

/// Parts of the window that the tour can light up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Spot {
    MenuBar,
    Menu(&'static str),
    Toolbar,
    Tabs,
    Template,
    Search,
    Bytes,
    Characters,
    Inspector,
    Text,
    Tree,
    Map,
    Status,
    Scale,
    Panel(Kind),
    Jump,
    /// The tool or menu that the step opened.
    Window,
}

fn spot_id(spot: Spot) -> Id {
    Id::unique(("tour-spot", spot))
}

/// Remember where a part was drawn. Forgotten if the next frame does not draw it.
pub(crate) fn mark(ctx: &Context, spot: Spot, rect: Rect) {
    if ctx.viewport_id() == ViewportId::ROOT && rect.is_positive() {
        let frame = ctx.cumulative_frame_nr();
        ctx.data_mut(|d| d.insert_temp(spot_id(spot), (rect, frame)));
    }
}

/// Same, for a part drawn in several places.
pub(crate) fn mark_also(ctx: &Context, spot: Spot, rect: Rect) {
    let rect = spotted(ctx, spot).map_or(rect, |old| old | rect);
    mark(ctx, spot, rect);
}

fn request_id() -> Id {
    Id::unique("tour-request")
}

/// What the current step wants to see open.
pub(crate) fn requested(ctx: &Context) -> Option<Show> {
    ctx.data(|d| d.get_temp(request_id()))
}

fn spotted(ctx: &Context, spot: Spot) -> Option<Rect> {
    let frame = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<(Rect, u64)>(spot_id(spot)))
        .filter(|(_, last)| *last == frame)
        .map(|(rect, _)| rect.intersect(ctx.content_rect()))
}

#[derive(Default, Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(default)]
pub(crate) struct Progress {
    simple: bool,
}

/// Tools of the user, put aside untouched while the tour shows its own.
struct Tools {
    comparison: crate::comparison::Comparison,
    relocation: crate::relocation::Relocation,
    checksums: crate::checksums::Checksums,
    assembly: Box<crate::assembly::Tool>,
    visual: crate::minimap::Visual,
    calculator: crate::palette::desk::Calculator,
    palette: crate::palette::Palette,
    converters: crate::converters::Tools,
    scripts: Box<crate::models::scripts::Scripts>,
    models: crate::models::Runner,
}

struct Tour {
    step: usize,
    /// Frames drawn since the step began.
    frames: u32,
    samples: Vec<TabId>,
    tools: Tools,
    selected: BTreeMap<u64, u64>,
    settings: crate::settings::Page,
    /// What the window looked like before, restored at the end.
    previous: Option<TabId>,
    panels: Panels,
}

/// Panels shared by all tabs. The tour opens the one it explains.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Panels {
    inspector: bool,
    projects: bool,
    marks: bool,
    history: bool,
    search: bool,
    text_search: Option<Action>,
}

#[derive(Default)]
pub(crate) struct Guide {
    progress: Progress,
    last_attempt: Progress,
    path: Option<PathBuf>,
    tour: Option<Tour>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Move {
    To(usize),
    End,
    Open,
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
    pub fn simple(&self) -> bool {
        self.progress.simple
    }
    /// The layout shown during the tour must not replace the saved one.
    pub fn touring(&self) -> bool {
        self.tour.is_some()
    }
    /// Examples are never saved for recovery nor offered for saving.
    pub fn owns(&self, tab: TabId) -> bool {
        self.tour.as_ref().is_some_and(|t| t.samples.contains(&tab))
    }
    /// Tell the parts drawn during this frame what the step wants to open.
    pub fn bind(&mut self, ctx: &Context) {
        crate::secondary::hold(ctx, self.touring());
        let request = self.tour.as_mut().and_then(|tour| {
            tour.frames = tour.frames.saturating_add(1);
            let show = STEPS[tour.step].show;
            // A menu opens once, after the click that led here has ended.
            // Then it closes like any other.
            (!matches!(show, Show::Menu(_)) || tour.frames == 3).then_some(show)
        });
        ctx.data_mut(|d| match request {
            Some(show) => {
                d.insert_temp(request_id(), show);
            }
            None => d.remove::<Show>(request_id()),
        });
    }
}

impl App {
    fn shared_panels(&self) -> Panels {
        Panels {
            inspector: self.inspector,
            projects: self.projects.visible,
            marks: self.show_marks,
            history: self.history,
            search: self.search,
            text_search: self.text_search,
        }
    }
    fn set_shared_panels(&mut self, panels: Panels) {
        self.inspector = panels.inspector;
        self.projects.visible = panels.projects;
        self.show_marks = panels.marks;
        self.history = panels.history;
        self.search = panels.search;
        self.text_search = panels.text_search;
    }

    /// Replace every tool by a new one and return those in use.
    fn fresh_tools(&mut self) -> Tools {
        use std::mem::{replace, take};
        let models = self.models.lend();
        let checksums = self.checksums.lend();
        Tools {
            comparison: take(&mut self.comparison),
            relocation: take(&mut self.relocation),
            checksums: replace(&mut self.checksums, checksums),
            assembly: take(&mut self.assembly),
            visual: take(&mut self.visual),
            calculator: take(&mut self.calculator),
            palette: take(&mut self.palette),
            converters: take(&mut self.converters),
            scripts: take(&mut self.scripts),
            models: replace(&mut self.models, models),
        }
    }
    fn restore_tools(&mut self, mut tools: Tools) {
        tools.models.reclaim(&mut self.models);
        tools.checksums.reclaim(&mut self.checksums);
        self.comparison = tools.comparison;
        self.relocation = tools.relocation;
        self.checksums = tools.checksums;
        self.assembly = tools.assembly;
        self.visual = tools.visual;
        self.calculator = tools.calculator;
        self.palette = tools.palette;
        self.converters = tools.converters;
        self.scripts = tools.scripts;
        self.models = tools.models;
    }

    pub(crate) fn start_tour(&mut self, ctx: &Context) {
        self.end_tour();
        let previous = (!self.placeholder()).then(|| self.tabs[self.active].id);
        self.learning.tour = Some(Tour {
            step: 0,
            frames: 0,
            samples: Vec::new(),
            previous,
            panels: self.shared_panels(),
            tools: self.fresh_tools(),
            selected: self.views.selection(),
            settings: self.last_settings,
        });
        self.tour_step(0, ctx);
    }

    /// Open and run what the step explains, on new examples. Nothing remains
    /// from the previous step, whatever was tried there.
    fn tour_step(&mut self, step: usize, ctx: &Context) {
        let Some(tour) = &mut self.learning.tour else {
            return;
        };
        tour.step = step;
        tour.frames = 0;
        let old = std::mem::take(&mut tour.samples);
        let inspector = tour.panels.inspector;
        let Step { spot, show, .. } = STEPS[step];
        self.fresh_tools();
        self.close_settings();
        self.prompt = None;
        let mut samples = Vec::new();
        for sample in show.samples() {
            let tab = sample.tab();
            samples.push(tab.id);
            self.add_tab(tab);
        }
        let active = self.tabs[self.active].id;
        self.tabs.retain(|t| {
            // Saving an example turns it into an ordinary document.
            let keep = !old.contains(&t.id) || t.doc.path().is_some() || t.save.is_some();
            if !keep {
                self.timeline.forget(t.id);
            }
            keep
        });
        self.active = self
            .tabs
            .iter()
            .position(|t| t.id == active)
            .unwrap_or_default();
        let tour = self.learning.tour.as_mut().unwrap();
        tour.samples.clone_from(&samples);
        self.set_shared_panels(Panels {
            inspector: inspector || spot == Some(Spot::Inspector),
            projects: show == Show::Project,
            marks: show == Show::Marks,
            history: show == Show::Edit,
            search: show == Show::Search,
            text_search: (show == Show::Strings).then_some(Action::ExtractStrings),
        });
        if let Err(e) = self.demonstrate(show, &samples, ctx) {
            self.message = e.to_string();
        }
        ctx.request_repaint();
    }

    fn demonstrate(&mut self, show: Show, samples: &[TabId], ctx: &Context) -> io::Result<()> {
        let mut map = self.layout;
        map.map.enabled = true;
        let tab = &mut self.tabs[self.active];
        match show {
            Show::Code | Show::Context | Show::Menu(_) | Show::Project => {}
            Show::Text => tab.text.visible = true,
            Show::Tree => {
                tab.text.visible = true;
                tab.text.open_tree();
            }
            // Only the example shows the map. The grid settings stay untouched.
            Show::Map => tab.profile.layout = Some(map),
            Show::Edit => {
                tab.doc.replace(0..1, vec![0x41], "Saisie")?;
                tab.cursor.select(0..1);
            }
            Show::Search => {
                tab.search.settings.mode = crate::query::Mode::Text;
                tab.search.query = "valeur".into();
                tab.start_search()?;
            }
            Show::Strings => tab.strings.start(&tab.doc)?,
            Show::Jump => tab.nav.propose("0x40"),
            Show::Marks => tab.toggle_mark()?,
            Show::Analysis => tab.analyze(false)?,
            Show::Model => {
                self.model_command(crate::models::Command::Run)?;
                self.tabs[self.active].structure.visible = true;
            }
            Show::Compare => self.comparison.toggle(&self.tabs, self.active)?,
            Show::Identify => tab.detection.visible = true,
            Show::Checksums => {
                self.checksums.toggle(tab);
                self.checksums.run(tab)?;
            }
            Show::Disassemble => self.assembly.toggle(tab),
            Show::Visualize => self.visual.demonstrate(),
            Show::Calculate => self.calculator.propose("0x1F4 + 0b1010 * 3"),
            Show::Color => self.converters.toggle(crate::converters::Kind::Color),
            Show::Script => {
                // This script works on lines of text.
                tab.text.visible = true;
                self.scripts
                    .demonstrate(&self.tabs, samples[0], samples[1])?;
            }
            Show::Graph => tab.graph.demonstrate(),
            Show::Side => self
                .views
                .side_by_side(&self.tabs, self.active, samples[0], samples[1]),
            Show::Transform => self.action(Action::TransformValues, ctx)?,
            Show::Settings => self.open_settings(crate::settings::Page::Appearance),
            Show::Palette => self.palette.propose(tr("signet")),
        }
        Ok(())
    }

    /// Close the examples and give the window back as it was.
    pub(crate) fn end_tour(&mut self) -> bool {
        let Some(tour) = self.learning.tour.take() else {
            return false;
        };
        self.prompt = None;
        self.close_settings();
        self.last_settings = tour.settings;
        self.restore_tools(tour.tools);
        self.set_shared_panels(tour.panels);
        let here = self.tabs[self.active].id;
        for id in &tour.samples {
            if let Some(i) = self.tabs.iter().position(|t| t.id == *id)
                && self.tabs[i].doc.path().is_none()
                && self.tabs[i].save.is_none()
            {
                self.active = i;
                self.remove();
            }
        }
        let target = if tour.samples.contains(&here) {
            tour.previous
        } else {
            Some(here)
        };
        if let Some(i) = self.tabs.iter().position(|t| Some(t.id) == target) {
            self.active = i;
        }
        self.views.select_again(tour.selected);
        true
    }

    /// Is the window blocked only by a dialog that the tour itself opened?
    fn tour_dialog(&self) -> bool {
        self.learning
            .tour
            .as_ref()
            .is_some_and(|t| STEPS[t.step].show.dialog())
            && self.input_blocked()
            && self.closing.is_none()
            && self.batch.is_none()
            && !self.quitting
            && !self.recovery.active()
    }
    /// Dialogs keep the keyboard. Escape must still leave the tour.
    pub(crate) fn tour_escape(&mut self, ctx: &Context) {
        if self.tour_dialog()
            && !Popup::is_any_open(ctx)
            && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            self.end_tour();
            ctx.request_repaint();
        }
    }

    pub(crate) fn show_tour(&mut self, ctx: &Context, action: &mut Option<Action>) {
        if let Err(e) = self.learning.save() {
            self.message = say!("Mode simplifié — {e}" => "Simple mode — {e}");
        }
        let Some(tour) = &self.learning.tour else {
            return;
        };
        if self.home.visible() || !self.tabs.iter().any(|t| tour.samples.contains(&t.id)) {
            self.end_tour();
            return;
        }
        if self.input_blocked() && !self.tour_dialog() {
            return;
        }
        if tour.frames < 5 {
            ctx.request_repaint();
        }
        let Some(next) = ui::card(ctx, tour.step, &self.keys) else {
            return;
        };
        match next {
            Move::To(step) => self.tour_step(step, ctx),
            Move::End => {
                self.end_tour();
            }
            Move::Open => {
                self.end_tour();
                *action = Some(Action::Open);
            }
        }
        ctx.request_repaint();
    }
}
