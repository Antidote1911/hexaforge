mod editor;
#[cfg(test)]
mod tests;

use crate::interface::say;
use crate::interface::tr;
use crate::{
    App, Tab, config,
    grid::LayoutOptions,
    identify::matches_name,
    preferences::Recent,
    text_view::{SavedView, Syntax},
    theme::*,
    timeline::TabId,
};
use eframe::egui::Context;
use hexaforge_editor::text::Encoding;
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, io, path::PathBuf};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Choice {
    #[default]
    Automatic,
    Global,
    Profile(u32),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Text {
    pub visible: bool,
    pub encoding: String,
    pub syntax: Option<Syntax>,
    pub tab: u8,
    pub wrap: bool,
    pub numbers: bool,
    pub ruler: bool,
    pub whitespace: bool,
}
impl Default for Text {
    fn default() -> Self {
        Self {
            visible: true,
            encoding: Encoding::Utf8.name().into(),
            syntax: None,
            tab: 4,
            wrap: true,
            numbers: true,
            ruler: true,
            whitespace: false,
        }
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Initial {
    big: bool,
    insert: bool,
    locked: bool,
    base: u64,
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Rules {
    colors: Option<crate::color_rules::Set>,
    layout: Option<LayoutOptions>,
    look: DocumentLook,
    text: Option<Text>,
    initial: Option<Initial>,
}
impl Rules {
    fn inherit(&mut self, base: &Self) {
        self.layout = self.layout.or(base.layout);
        if self.colors.is_none() {
            self.colors = base.colors.clone();
        }
        if self.look.font.is_none() {
            self.look.font = base.look.font.clone();
        }
        if self.look.palette.is_none() {
            self.look.palette = base.look.palette;
        }
        if self.text.is_none() {
            self.text = base.text.clone();
        }
        if self.initial.is_none() {
            self.initial = base.initial.clone();
        }
    }
}
#[derive(Default, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Profile {
    id: u32,
    name: String,
    mask: String,
    parent: Option<u32>,
    rules: Rules,
}
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Keep {
    cursor: bool,
    selection: bool,
    profile: bool,
    syntax: bool,
    project: bool,
    model: bool,
    script: bool,
}
impl Keep {
    fn enabled(&self) -> bool {
        *self != Self::default()
    }
}
#[derive(Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Links {
    project: Option<PathBuf>,
    model: Option<PathBuf>,
    script: Option<PathBuf>,
}
impl Links {
    fn restrict(&mut self, k: &Keep) {
        if !k.project {
            self.project = None;
        }
        if !k.model {
            self.model = None;
        }
        if !k.script {
            self.script = None;
        }
    }
    fn path(&mut self, key: Link) -> &mut Option<PathBuf> {
        match key {
            Link::Project => &mut self.project,
            Link::Model => &mut self.model,
            Link::Script => &mut self.script,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Link {
    Project,
    Model,
    Script,
}
impl Link {
    fn label(self) -> &'static str {
        match self {
            Self::Project => "Projet",
            Self::Model => "Modèle",
            Self::Script => "Script",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
struct Memory {
    file: Recent,
    offset: Option<u64>,
    selection: Option<(u64, u64)>,
    profile: Option<Choice>,
    syntax: Option<SavedView>,
    links: Links,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    profiles: Vec<Profile>,
    new: Choice,
    keep: Keep,
    documents: Vec<Memory>,
    colors: Vec<(Recent, crate::color_rules::Set)>,
    next_id: u32,
}
impl Default for Settings {
    fn default() -> Self {
        let text = Profile {
            id: 1,
            name: "Texte UTF-8".into(),
            rules: Rules {
                text: Some(Text::default()),
                ..Default::default()
            },
            ..Default::default()
        };
        let grid = LayoutOptions {
            columns: 16,
            group: 4,
            ..Default::default()
        };
        let binary = Profile {
            id: 2,
            name: tr("Binaire · 16 octets").into(),
            rules: Rules {
                layout: Some(grid),
                ..Default::default()
            },
            ..Default::default()
        };
        Self {
            profiles: vec![text, binary],
            new: Choice::Automatic,
            keep: Default::default(),
            documents: vec![],
            colors: vec![],
            next_id: 3,
        }
    }
}
impl Settings {
    fn get(&self, id: u32) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }
    fn rules(&self, id: u32) -> io::Result<Rules> {
        let mut current = Some(id);
        let mut seen = HashSet::new();
        let mut rules = Rules::default();
        while let Some(i) = current {
            if !seen.insert(i) {
                return Err(io::Error::other(tr("Héritage circulaire entre profils")));
            }
            let p = self
                .get(i)
                .ok_or_else(|| io::Error::other(tr("Profil parent absent")))?;
            rules.inherit(&p.rules);
            current = p.parent;
        }
        Ok(rules)
    }
    pub(crate) fn normalize(&mut self) -> io::Result<()> {
        if self.profiles.len() > 64 {
            return Err(io::Error::other(tr("Limite de 64 profils")));
        }
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        for p in &mut self.profiles {
            p.name = p.name.trim().to_owned();
            if p.name.is_empty()
                || p.name.len() > 256
                || p.mask.len() > 1024
                || !names.insert(p.name.to_lowercase())
                || !ids.insert(p.id)
            {
                return Err(io::Error::other(tr(
                    "Chaque profil doit avoir un nom distinct et un masque valide",
                )));
            }
            if let Some(colors) = &p.rules.colors {
                colors.validate()?;
            }
            if let Some(layout) = &mut p.rules.layout {
                layout.normalize();
            }
            if let Some(f) = &mut p.rules.look.font {
                f.text = f.text.clamp(10, 28);
                f.grid = f.grid.clamp(10, 28);
            }
            if let Some(t) = &mut p.rules.text {
                t.tab = t.tab.clamp(1, 64);
            }
        }
        for p in &self.profiles {
            self.rules(p.id)?;
        }
        if let Choice::Profile(id) = self.new
            && !ids.contains(&id)
        {
            self.new = Choice::Automatic;
        }
        if self.colors.len() > 256 {
            return Err(io::Error::other(tr(
                "Limite de 256 jeux de couleurs par fichier",
            )));
        }
        for (_, colors) in &self.colors {
            colors.validate()?;
        }
        self.documents.truncate(256);
        if !self.keep.enabled() {
            self.documents.clear();
        }
        for d in &mut self.documents {
            if !self.keep.cursor {
                d.offset = None;
            }
            if !self.keep.selection {
                d.selection = None;
            }
            if !self.keep.profile
                || matches!(d.profile,Some(Choice::Profile(id))if !ids.contains(&id))
            {
                d.profile = None;
            }
            if !self.keep.syntax {
                d.syntax = None;
            }
            d.links.restrict(&self.keep);
        }
        Ok(())
    }
    fn resolve(&self, choice: Choice, t: &Tab) -> Option<u32> {
        match choice {
            Choice::Profile(id) => self.get(id).map(|p| p.id),
            Choice::Global => None,
            Choice::Automatic => {
                if t.source_path().is_none() {
                    if let Choice::Profile(id) = self.new {
                        Some(id)
                    } else {
                        None
                    }
                } else {
                    let name = t.source_name();
                    self.profiles
                        .iter()
                        .find(|p| {
                            p.mask
                                .split(';')
                                .map(str::trim)
                                .any(|mask| !mask.is_empty() && matches_name(mask, &name))
                        })
                        .map(|p| p.id)
                }
            }
        }
    }
    fn apply(&self, t: &mut Tab, choice: Choice, initial: bool) -> io::Result<()> {
        let id = self.resolve(choice, t);
        let rules = id.map(|i| self.rules(i)).transpose()?.unwrap_or_default();
        let colors = self
            .colors
            .iter()
            .find(|(file, _)| {
                Some(file.path.as_path()) == t.source_path() && file.mapped == t.mapping.is_some()
            })
            .map(|(_, set)| set);
        t.colors.attach(rules.colors.unwrap_or_default(), colors)?;
        t.profile.choice = choice;
        t.profile.id = id;
        t.profile.layout = rules.layout;
        t.profile.look = rules.look;
        t.profile.initialized = true;
        if let Some(text) = rules.text {
            t.profile
                .before_text
                .get_or_insert_with(|| (t.text.state(), t.cursor.insert));
            let visible = text.visible && !t.doc.snapshot().has_gaps();
            t.text.configure(&text);
            if t.text.visible != visible {
                t.toggle_text()?;
            }
            t.clear_columns();
        } else if let Some((before, insert)) = t.profile.before_text.take() {
            t.text.restore(&before, t.doc.snapshot().has_gaps());
            t.cursor.insert = insert && t.doc.capabilities().can_insert();
            t.clear_columns();
        }
        if initial && let Some(init) = &rules.initial {
            t.big = init.big;
            t.doc.set_locked(t.doc.locked() || init.locked);
            t.cursor.insert = init.insert && t.doc.capabilities().can_insert();
            if t.mapping.is_none() && t.section.is_none() {
                t.base.0 = init.base;
            }
        }
        t.cursor.cancel_partial();
        t.cursor.reveal = true;
        Ok(())
    }
    fn remember(&mut self, t: &Tab, project: Option<PathBuf>, model: Option<PathBuf>) {
        let Some(path) = t.source_path() else {
            return;
        };
        let keep = &self.keep;
        if !keep.enabled() {
            return;
        }
        let mut links = t.profile.links.clone();
        if links.project.is_none() {
            links.project = project;
        }
        if links.model.is_none() {
            links.model = model;
        }
        links.restrict(keep);
        let file = Recent {
            path: path.to_owned(),
            mapped: t.mapping.is_some(),
        };
        self.documents.retain(|d| d.file != file);
        let selection = if keep.selection {
            t.cursor.anchor.map(|p| (t.cursor.pos, p))
        } else {
            None
        };
        let d = Memory {
            file,
            offset: keep.cursor.then_some(t.cursor.pos),
            selection,
            profile: keep.profile.then_some(t.profile.choice),
            syntax: keep.syntax.then(|| t.text.state()),
            links,
        };
        self.documents.insert(0, d);
        self.documents.truncate(256);
    }
}
#[derive(Default)]
pub struct Applied {
    pub(crate) model_tab: Option<TabId>,
    pub layout: Option<LayoutOptions>,
    pub look: DocumentLook,
    id: Option<u32>,
    initialized: bool,
    before_text: Option<(SavedView, bool)>,
    choice: Choice,
    links: Links,
}
impl Applied {
    pub(crate) fn model_path(&self) -> Option<&std::path::Path> {
        self.links.model.as_deref()
    }
    pub(crate) fn associate_model(&mut self, tab: Option<TabId>, path: Option<PathBuf>) {
        self.model_tab = tab;
        self.links.model = path;
    }
}
struct Draft {
    data: Settings,
    choice: Choice,
    selected: usize,
    tab: TabId,
    page: usize,
    links: Links,
    error: String,
}
#[derive(Default)]
pub struct Profiles {
    path: Option<PathBuf>,
    data: Settings,
    draft: Option<Draft>,
}
impl Profiles {
    pub fn load(&mut self) -> io::Result<()> {
        let path = config::path("profiles.json")?;
        let mut data: Settings = config::load(&path)?;
        data.normalize()?;
        self.data = data;
        self.path = Some(path);
        Ok(())
    }
    pub fn rename(
        &mut self,
        old: &std::path::Path,
        next: &std::path::Path,
        tabs: &mut [Tab],
    ) -> io::Result<()> {
        let update = |links: &mut Links| {
            for path in [&mut links.model, &mut links.project, &mut links.script] {
                if path.as_deref() == Some(old) {
                    *path = Some(next.into());
                }
            }
        };
        for t in tabs {
            update(&mut t.profile.links);
        }
        let old_colors = self.data.colors.clone();
        self.data.colors.retain(|(f, _)| f.path != next);
        for (f, _) in &mut self.data.colors {
            if f.path == old {
                f.path = next.into();
            }
        }
        let prior = self.data.documents.clone();
        self.data.documents.retain(|d| d.file.path != next);
        for d in &mut self.data.documents {
            if d.file.path == old {
                d.file.path = next.into();
            }
            update(&mut d.links);
        }
        if prior != self.data.documents || old_colors != self.data.colors {
            self.save()?;
        }
        Ok(())
    }
    pub fn attach(&self, t: &mut Tab) -> io::Result<()> {
        if t.profile.initialized || t.section.is_some() {
            return Ok(());
        }
        let prior = self.data.documents.iter().find(|m| {
            Some(m.file.path.as_path()) == t.source_path() && m.file.mapped == t.mapping.is_some()
        });
        let choice = prior.and_then(|m| m.profile).unwrap_or_default();
        self.data.apply(t, choice, true)?;
        if let Some(d) = prior {
            t.profile.links = d.links.clone();
            if let Some(s) = &d.syntax {
                t.text.restore(s, t.doc.snapshot().has_gaps());
                if t.text.visible {
                    t.cursor.insert = t.doc.capabilities().can_insert();
                }
            }
            let len = t.doc.len();
            if let Some((pos, anchor)) = d.selection {
                t.cursor.go(pos, false, len);
                t.cursor.anchor = Some(anchor.min(len));
            } else if let Some(pos) = d.offset {
                t.cursor.go(pos, false, len);
            }
        }
        Ok(())
    }
    pub fn file_colors(
        &mut self,
        tab: &Tab,
        set: Option<crate::color_rules::Set>,
    ) -> io::Result<()> {
        if self.draft.is_some() {
            return Err(io::Error::other(tr(
                "Fermez d’abord les profils de documents",
            )));
        }
        let key = Recent {
            path: tab
                .source_path()
                .ok_or_else(|| io::Error::other(tr("Document sans chemin")))?
                .to_owned(),
            mapped: tab.mapping.is_some(),
        };
        let mut next = self.data.clone();
        next.colors.retain(|(file, _)| file != &key);
        if let Some(set) = set {
            next.colors.push((key, set));
        }
        next.normalize()?;
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Préférences indisponibles")))?;
        config::save(path, &next)?;
        self.data = next;
        Ok(())
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn label<'a>(&'a self, t: &Tab) -> Option<&'a str> {
        self.data.get(t.profile.id?).map(|p| p.name.as_str())
    }
    pub fn edit(&mut self, t: &Tab) {
        let selected = self
            .data
            .profiles
            .iter()
            .position(|p| Some(p.id) == t.profile.id)
            .unwrap_or(0);
        self.draft = Some(Draft {
            data: self.data.clone(),
            choice: t.profile.choice,
            selected,
            tab: t.id,
            page: 0,
            links: t.profile.links.clone(),
            error: String::new(),
        });
    }
    fn save(&self) -> io::Result<()> {
        if let Some(path) = &self.path {
            config::save(path, &self.data)?;
        }
        Ok(())
    }
}
impl App {
    fn linked_paths(&self, t: &Tab) -> (Option<PathBuf>, Option<PathBuf>) {
        let project = self.projects.membership(t.id).map(|p| p.to_owned());
        let model = self
            .models
            .link()
            .filter(|(_, id)| *id == t.id)
            .and_then(|(id, _)| {
                self.tabs
                    .iter()
                    .find(|x| x.id == id)?
                    .source_path()
                    .map(|p| p.to_owned())
            });
        (project, model)
    }
    pub fn remember_documents(&mut self, all: bool) {
        if !self.profiles.data.keep.enabled() {
            return;
        }
        for (i, t) in self.tabs.iter().enumerate() {
            if i == self.active || all {
                let (p, m) = self.linked_paths(t);
                self.profiles.data.remember(t, p, m);
            }
        }
        if let Err(e) = self.profiles.save() {
            self.message = say!("État du document — {e}" => "Document state — {e}");
        }
    }
    fn open_link(&mut self, kind: Link, path: PathBuf, target: TabId) -> io::Result<()> {
        if kind == Link::Project {
            return self.projects.open(path);
        }
        if !self.open_with(path, self.files.options().opening) {
            return Err(io::Error::other(self.message.clone()));
        }
        let source = self.active;
        if !self.tabs[source].text.visible {
            self.tabs[source].toggle_text()?;
        }
        if kind == Link::Model
            && let Some(t) = self
                .tabs
                .iter()
                .find(|t| t.id == target && t.id != self.tabs[source].id)
        {
            self.models.suggest(t, &self.tabs[source]);
        }
        Ok(())
    }
    pub fn begin_profile(&mut self, ctx: &Context) -> (TabId, Option<LayoutOptions>) {
        let t = &self.tabs[self.active];
        if let Err(e) = self.appearance.document(ctx, &t.profile.look) {
            self.message = say!("Profil — {e}" => "Profile — {e}");
        }
        let base = t
            .profile
            .layout
            .map(|l| std::mem::replace(&mut self.layout, l));
        (t.id, base)
    }
    pub fn end_profile(
        &mut self,
        ctx: &Context,
        origin: (TabId, Option<LayoutOptions>),
        old: LayoutOptions,
    ) {
        // Resizing the map or a column must not bring the view back to the cursor.
        let reveal = |mut new: LayoutOptions| {
            new.map.width = old.map.width;
            new.hex_step = old.hex_step;
            new != old
        };
        if let Some(base) = origin.1 {
            let local = std::mem::replace(&mut self.layout, base);
            if local != old
                && let Some(t) = self.tabs.iter_mut().find(|t| t.id == origin.0)
            {
                t.profile.layout = Some(local);
                t.cursor.reveal |= reveal(local);
                local.sync(t);
                ctx.request_repaint();
            }
        } else if self.layout != old {
            for t in &mut self.tabs {
                if t.profile.layout.is_none() {
                    self.layout.sync(t);
                    t.cursor.reveal |= reveal(self.layout);
                }
            }
            if self.store_layout
                && let Err(e) = self.layout.save()
            {
                self.message = say!("Grille non enregistrée — {e}" => "Grid not saved — {e}");
            }
            ctx.request_repaint();
        }
    }
}
