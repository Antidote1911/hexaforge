mod draw;
mod editor;
mod exchange;
pub use exchange::is_layout;
#[cfg(test)]
mod tests;

use crate::interface::say;
use crate::interface::tr;
use crate::{Action, App, config, theme::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Identification,
    Models,
    Comparison,
    Relocation,
    Explorer,
    Inspector,
    Analysis,
    TextSearch,
    Bookmarks,
    History,
    Results,
}
use Kind::*;
impl Kind {
    const ALL: [Self; 11] = [
        Identification,
        Models,
        Comparison,
        Relocation,
        Explorer,
        Inspector,
        Analysis,
        TextSearch,
        Bookmarks,
        History,
        Results,
    ];
    fn name(self) -> &'static str {
        match self {
            Explorer => "Explorateur",
            Inspector => "Inspecteur et structure",
            Analysis => "Fréquences et entropie",
            Bookmarks => "Signets",
            History => "Historique",
            Comparison => tr("Comparaison"),
            Relocation => "Report et comparaison à trois",
            TextSearch => "Recherches spécialisées",
            Results => "Recherche et résultats",
            Models => "Modèles binaires",
            Identification => "Identification",
        }
    }
    fn vertical(self) -> bool {
        matches!(self, Explorer | Inspector)
    }
    fn compact(self) -> bool {
        matches!(self, Models | Identification)
    }
    fn limits(self) -> (f32, f32, f32) {
        match self {
            Explorer => (190., 245., 470.),
            Inspector => (275., 314., 520.),
            Comparison => (190., 314., 650.),
            Relocation => (210., 350., 700.),
            Analysis => (180., 314., 540.),
            TextSearch => (125., 282., 550.),
            Bookmarks => (88., 167., 360.),
            History => (80., 171., 340.),
            Results => (78., 155., 360.),
            Models => (45., 84., 240.),
            Identification => (33., 75., 180.),
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
    Floating,
}
use Edge::*;
impl Edge {
    fn label(self) -> &'static str {
        match self {
            Left => "Gauche",
            Right => "Droite",
            Top => "Haut",
            Bottom => "Bas",
            Floating => "Flottant",
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub kind: Kind,
    visible: bool,
    edge: Edge,
    size: f32,
    position: [f32; 2],
    window: [f32; 2],
}
impl Slot {
    fn new(kind: Kind) -> Self {
        let edge = match kind {
            Explorer => Left,
            Inspector => Right,
            Models | Identification => Top,
            _ => Bottom,
        };
        let size = kind.limits().1;
        let window = if kind.vertical() {
            [size.max(315.), 460.]
        } else {
            [780., size.max(160.)]
        };
        let position = match kind {
            Inspector => [667., 138.],
            Explorer => [40., 170.],
            _ => [170., 274.],
        };
        Self {
            kind,
            edge,
            size,
            position,
            window,
            visible: kind == Inspector,
        }
    }
    fn edges(self) -> [Edge; 3] {
        if self.kind.vertical() {
            [Left, Right, Floating]
        } else {
            [Top, Bottom, Floating]
        }
    }
    fn normalize(&mut self) {
        if !self.edges().contains(&self.edge) {
            self.edge = Self::new(self.kind).edge;
        }
        let (min, _, max) = self.kind.limits();
        self.size = self.size.clamp(min, max);
        self.position = self.position.map(|x| x.clamp(0., 16384.));
        self.window[0] = self.window[0].clamp(195., 4000.);
        self.window[1] = self.window[1].clamp(70., 2400.);
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
struct Workspace {
    name: String,
    locked: bool,
    tree: bool,
    mini: bool,
    expressions: bool,
    #[serde(default)]
    constants: bool,
    slots: Vec<Slot>,
}
impl Default for Workspace {
    fn default() -> Self {
        Self {
            name: "Principal".into(),
            locked: false,
            tree: false,
            mini: false,
            expressions: false,
            constants: false,
            slots: Kind::ALL.into_iter().map(Slot::new).collect(),
        }
    }
}
impl Workspace {
    fn minimal() -> Self {
        let mut w = Self {
            name: "Minimal".into(),
            locked: true,
            ..Default::default()
        };
        w.slot(Inspector).visible = false;
        w
    }
    fn slot(&mut self, kind: Kind) -> &mut Slot {
        self.slots
            .iter_mut()
            .find(|s| s.kind == kind)
            .expect("Panneau normalisé")
    }
    fn normalize(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.slots.retain(|s| seen.insert(s.kind));
        for kind in Kind::ALL {
            if !seen.contains(&kind) {
                self.slots.push(Slot::new(kind));
            }
        }
        for s in &mut self.slots {
            s.normalize();
        }
        self.name = self.name.trim().chars().take(64).collect();
        if self.name.is_empty() {
            self.name = "Espace".into();
        }
    }
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
struct Geometry {
    position: Option<[f32; 2]>,
    size: Option<[f32; 2]>,
    maximized: bool,
}
impl Geometry {
    fn capture(&mut self, ctx: &Context) {
        ctx.input(|i| {
            let v = i.viewport();
            if v.fullscreen == Some(true) || v.minimized == Some(true) {
                return;
            }
            if let Some(max) = v.maximized {
                self.maximized = max;
            }
            if self.maximized {
                return;
            }
            if let Some(rect) = v
                .inner_rect
                .filter(|r| r.width() >= 760. && r.height() >= 480.)
            {
                self.size = Some([rect.width(), rect.height()]);
            }
            if let Some(rect) = v.outer_rect
                && rect.min.x >= 0.
                && rect.min.y >= 0.
            {
                self.position = Some([rect.min.x, rect.min.y]);
            }
        });
    }
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub(crate) struct Stored {
    active: usize,
    profiles: Vec<Workspace>,
    geometry: Geometry,
}
impl Default for Stored {
    fn default() -> Self {
        Self {
            active: 0,
            profiles: vec![Workspace::default(), Workspace::minimal()],
            geometry: Default::default(),
        }
    }
}
impl Stored {
    pub(crate) fn normalize(&mut self) {
        if self.profiles.is_empty() {
            *self = Self::default();
        }
        self.profiles.truncate(32);
        self.active = self.active.min(self.profiles.len() - 1);
        for w in &mut self.profiles {
            w.normalize();
        }
    }
    fn current(&self) -> &Workspace {
        &self.profiles[self.active]
    }
    fn current_mut(&mut self) -> &mut Workspace {
        &mut self.profiles[self.active]
    }
}
struct Draft {
    data: Stored,
    error: String,
}
#[derive(Default)]
pub struct Workspaces {
    data: Stored,
    draft: Option<Draft>,
    path: Option<PathBuf>,
    dirty: Option<Instant>,
    revision: u64,
    pub switch: Option<usize>,
    pub close: Option<Kind>,
}
impl Workspaces {
    pub fn load() -> io::Result<Self> {
        let path = config::path("workspaces.json")?;
        let mut data: Stored = config::load(&path)?;
        data.normalize();
        Ok(Self {
            path: Some(path),
            data,
            ..Default::default()
        })
    }
    pub fn viewport(&self, mut v: ViewportBuilder) -> ViewportBuilder {
        let g = &self.data.geometry;
        if let Some([w, h]) = g.size {
            v = v.with_inner_size([w.clamp(760., 7680.), h.clamp(480., 4320.)]);
        }
        if let Some([x, y]) = g.position
            && (0.0..=16384.).contains(&x)
            && (0.0..=8192.).contains(&y)
        {
            v = v.with_position([x, y]);
        }
        v.with_maximized(g.maximized)
    }
    pub fn slots(&self) -> Vec<Slot> {
        self.data.current().slots.clone()
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn edit(&mut self) {
        self.draft = Some(Draft {
            data: self.data.clone(),
            error: String::new(),
        });
    }
    fn changed(&mut self) {
        self.dirty = Some(Instant::now());
    }
    pub fn flush(&mut self) -> io::Result<()> {
        if self.dirty.take().is_some()
            && let Some(path) = &self.path
        {
            config::save(path, &self.data)?;
        }
        Ok(())
    }
    fn poll(&mut self, ctx: &Context) -> io::Result<()> {
        let old = self.data.geometry.clone();
        self.data.geometry.capture(ctx);
        if old != self.data.geometry {
            self.changed();
        }
        if let Some(time) = self.dirty {
            let delay = Duration::from_millis(600).saturating_sub(time.elapsed());
            if delay.is_zero() {
                self.flush()?;
            } else {
                ctx.request_repaint_after(delay);
            }
        }
        Ok(())
    }
    fn select(&mut self, index: usize) {
        if index >= self.data.profiles.len() {
            return;
        }
        self.data.active = index;
        self.revision = self.revision.wrapping_add(1);
        self.changed();
    }
    pub fn import(&mut self, path: &Path) -> io::Result<()> {
        let w = exchange::load(path)?;
        if self.data.profiles.len() >= 32 {
            return Err(io::Error::other(tr("Limite de 32 espaces de travail")));
        }
        self.edit();
        if let Some(d) = &mut self.draft {
            d.insert(w);
        }
        Ok(())
    }
}
impl App {
    pub fn workspace_visibility(&self, kind: Kind) -> bool {
        let t = &self.tabs[self.active];
        match kind {
            Identification => t.detection.visible,
            Models => self.models.visible,
            Comparison => self.comparison.visible(),
            Relocation => self.relocation.visible(),
            Explorer => self.projects.visible,
            Inspector => self.inspector,
            Analysis => t.analysis.visible,
            TextSearch => self.text_search.is_some(),
            Bookmarks => self.show_marks,
            History => self.history,
            Results => self.search,
        }
    }
    fn set_panel(&mut self, kind: Kind, visible: bool) {
        if self.workspace_visibility(kind) == visible {
            return;
        }
        let t = &mut self.tabs[self.active];
        match kind {
            Identification => t.detection.visible = visible,
            Models => self.toggle_models(),
            Comparison => {
                if visible {
                    self.comparison.prepare(&self.tabs, self.active);
                } else {
                    self.comparison.close();
                }
            }
            Relocation => {
                if visible {
                    self.relocation.prepare(&self.tabs, self.active);
                } else {
                    self.relocation.close();
                }
            }
            Explorer => self.projects.visible = visible,
            Inspector => self.inspector = visible,
            Analysis => {
                t.analysis.visible = visible;
                if !visible {
                    t.analysis.job = None;
                }
            }
            TextSearch => self.text_search = visible.then_some(Action::ExtractStrings),
            Bookmarks => self.show_marks = visible,
            History => self.history = visible,
            Results => self.search = visible,
        }
    }
    pub fn apply_workspace(&mut self) {
        let w = self.spaces.data.current().clone();
        for s in w.slots {
            self.set_panel(s.kind, s.visible);
        }
        self.tabs[self.active].structure.visible = w.tree;
        self.layout.map.enabled = w.mini;
        if w.constants && self.text_search.is_some() {
            self.text_search = Some(Action::Constants);
        } else if w.expressions && self.text_search.is_some() {
            self.text_search = Some(Action::Expressions);
        }
    }
    pub fn update_workspace(&mut self, ctx: &Context) {
        if let Some(kind) = self.spaces.close.take() {
            self.set_panel(kind, false);
        }
        self.switch_workspace(ctx);
        self.capture_workspace(ctx);
    }
    pub fn switch_workspace(&mut self, ctx: &Context) {
        if let Some(i) = self.spaces.switch.take() {
            self.spaces.select(i);
            self.apply_workspace();
            self.home.hide();
            ctx.request_repaint();
        }
    }
    fn capture_workspace(&mut self, ctx: &Context) {
        if !self.spaces.data.current().locked
            && !self.learning.touring()
            && !self.quitting
            && !self.home.visible()
            && !self.spaces.editing()
        {
            let mut w = self.spaces.data.current().clone();
            for s in &mut w.slots {
                s.visible = self.workspace_visibility(s.kind);
            }
            w.tree = self.tabs[self.active].structure.visible;
            w.mini = self.layout.map.enabled;
            w.expressions = self.text_search == Some(Action::Expressions);
            w.constants = self.text_search == Some(Action::Constants);
            if &w != self.spaces.data.current() {
                *self.spaces.data.current_mut() = w;
                self.spaces.changed();
            }
        }
        if let Err(e) = self.spaces.poll(ctx) {
            self.message = say!("Disposition — {e}" => "Layout — {e}");
        }
    }
}
