mod draw;
mod floating;
mod settings;
pub(crate) use settings::Settings as Preferences;
#[cfg(test)]
mod tests;

use crate::interface::tr;
use crate::{App, Tab, columns::Columns, grid::Grid, text_view::View, timeline::TabId};
use hexaforge_editor::Cursor;
use std::{
    collections::{BTreeMap, HashSet},
    io,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Duplicate,
    Right,
    Below,
    Synchronize,
    Move,
    Detach,
    Merge,
    Next,
    Previous,
    Choose(u64),
    Configure,
}
use Command::*;

struct State {
    cursor: Cursor,
    grid: Grid,
    text: View,
    columns: Columns,
}
impl State {
    fn fork(t: &Tab) -> Self {
        let mut cursor = t.cursor.clone();
        cursor.cancel_partial();
        Self {
            cursor,
            grid: t.grid.clone(),
            text: t.text.duplicate(),
            columns: Columns::default(),
        }
    }
    fn exchange(&mut self, t: &mut Tab) {
        std::mem::swap(&mut self.cursor, &mut t.cursor);
        std::mem::swap(&mut self.grid, &mut t.grid);
        std::mem::swap(&mut self.text, &mut t.text);
        std::mem::swap(&mut self.columns, &mut t.columns);
    }
}
/// Each document owns one active view. Other views store only independent
/// navigation and rendering state, without copying the document or its history.
struct Item {
    key: u64,
    group: u64,
    doc: TabId,
    parked: Option<Box<State>>,
    revision: u64,
    pending_top: Option<u64>,
    last_top: Option<u64>,
    blink: crate::editing::Blink,
}
impl Item {
    fn check(&mut self, t: &mut Tab) {
        if self.revision != t.doc.revision() {
            self.revision = t.doc.revision();
            t.cursor.pos = t.cursor.pos.min(t.doc.len());
            t.cursor.anchor = t.cursor.anchor.map(|i| i.min(t.doc.len()));
            t.cursor.cancel_partial();
            t.text.revision(self.revision);
            t.sync_columns();
        }
    }
}

pub struct Views {
    pub base_layout: crate::grid::LayoutOptions,
    items: Vec<Item>,
    selected: BTreeMap<u64, u64>,
    serial: u64,
    horizontal: bool,
    split: f32,
    synced: bool,
    drag: Option<(u64, eframe::egui::ViewportId)>,
    target: Option<(u64, Option<u64>)>,
    new_group: Option<u64>,
    last_group: Option<u64>,
    settings: settings::Settings,
    draft: Option<settings::Settings>,
    initial: BTreeMap<u64, eframe::egui::Pos2>,
    issue: String,
    pub forwarded: Option<crate::Action>,
    focus: Option<u64>,
}
impl Default for Views {
    fn default() -> Self {
        Self {
            base_layout: Default::default(),
            items: Vec::new(),
            selected: BTreeMap::new(),
            serial: 1,
            horizontal: false,
            split: 0.5,
            synced: false,
            drag: None,
            target: None,
            new_group: None,
            last_group: None,
            settings: Default::default(),
            draft: None,
            initial: Default::default(),
            issue: String::new(),
            forwarded: None,
            focus: None,
        }
    }
}
impl Views {
    fn allocate(&mut self) -> u64 {
        self.serial += 1;
        self.serial
    }
    fn insert(&mut self, t: &Tab, group: u64, parked: Option<Box<State>>) -> u64 {
        let key = self.allocate();
        self.items.push(Item {
            key,
            group,
            doc: t.id,
            parked,
            revision: t.doc.revision(),
            pending_top: None,
            last_top: None,
            blink: Default::default(),
        });
        self.selected.insert(group, key);
        key
    }
    fn repair(&mut self) {
        if !self.items.iter().any(|e| e.group == 0) && self.items.iter().any(|e| e.group == 1) {
            for e in &mut self.items {
                if e.group == 1 {
                    e.group = 0;
                }
            }
            if let Some(key) = self.selected.remove(&1) {
                self.selected.insert(0, key);
            }
        }
        let targets: HashSet<_> = self.items.iter().map(|e| (e.group, e.key)).collect();
        self.selected.retain(|&g, k| targets.contains(&(g, *k)));
        self.initial
            .retain(|group, _| self.selected.contains_key(group));
        for e in &self.items {
            self.selected.entry(e.group).or_insert(e.key);
        }
        if self.selected.len() < 2 {
            self.synced = false;
            for e in &mut self.items {
                e.pending_top = None;
            }
        }
    }
    pub fn has_multiple(&self, doc: TabId) -> bool {
        self.items.iter().filter(|v| v.doc == doc).nth(1).is_some()
    }
    pub(crate) fn active_key(&self, doc: TabId) -> Option<u64> {
        self.owner(doc).map(|v| v.key)
    }
    fn owner(&self, doc: TabId) -> Option<&Item> {
        self.items
            .iter()
            .find(|e| e.doc == doc && e.parked.is_none())
    }
    fn sync(&mut self, tabs: &[Tab], index: usize) {
        let docs: HashSet<_> = tabs.iter().map(|t| t.id).collect();
        self.items.retain(|e| docs.contains(&e.doc));
        let known: HashSet<_> = self.items.iter().map(|e| e.doc).collect();
        for t in tabs.iter().filter(|t| !known.contains(&t.id)) {
            let dest = self.destination(t);
            self.insert(t, dest, None);
        }
        self.repair();
        if let Some(t) = tabs.get(index)
            && let Some(e) = self.owner(t.id)
        {
            let (g, k) = (e.group, e.key);
            self.selected.insert(g, k);
            self.last_group = Some(g);
        }
    }
    fn activate(&mut self, key: u64, tabs: &mut [Tab], active: &mut usize) {
        let Some(i) = self.items.iter().position(|v| v.key == key) else {
            return;
        };
        let doc = self.items[i].doc;
        let Some(n) = tabs.iter().position(|t| t.id == doc) else {
            return;
        };
        let Some(owner) = self
            .items
            .iter()
            .position(|v| v.doc == doc && v.parked.is_none())
        else {
            return;
        };
        let t = &mut tabs[n];
        if i != owner
            && let Some(mut view) = self.items[i].parked.take()
        {
            t.cursor.cancel_partial();
            view.exchange(t);
            self.items[owner].parked = Some(view);
            self.items[i].check(t);
            t.cursor.cancel_partial();
            t.sync_columns();
        }
        self.last_group = Some(self.items[i].group);
        self.selected.insert(self.items[i].group, key);
        *active = n;
    }
    fn move_to(&mut self, key: u64, group: u64, before: Option<u64>) {
        if before == Some(key) {
            return;
        }
        let Some(i) = self.items.iter().position(|e| e.key == key) else {
            return;
        };
        let mut item = self.items.remove(i);
        item.group = group;
        let to = before
            .and_then(|id| self.items.iter().position(|e| e.key == id))
            .unwrap_or(self.items.len());
        self.items.insert(to, item);
        self.selected.insert(group, key);
        self.repair();
    }
    fn close_duplicate(&mut self, tabs: &mut [Tab], active: &mut usize) -> bool {
        let id = tabs[*active].id;
        let Some(closed) = self.owner(id).map(|v| v.key) else {
            return false;
        };
        let Some(next) = self
            .items
            .iter()
            .find(|e| e.doc == id && e.key != closed)
            .map(|e| e.key)
        else {
            return false;
        };
        self.activate(next, tabs, active);
        self.items.retain(|e| e.key != closed);
        self.repair();
        true
    }
    fn reunite(&mut self) {
        for e in &mut self.items {
            e.group = 0;
            e.pending_top = None;
        }
        self.synced = false;
        self.repair();
    }
    /// Selected view of each group.
    pub(crate) fn selection(&self) -> BTreeMap<u64, u64> {
        self.selected.clone()
    }
    pub(crate) fn select_again(&mut self, selected: BTreeMap<u64, u64>) {
        self.selected.extend(selected);
        self.repair();
    }
    /// Show two documents next to each other.
    pub(crate) fn side_by_side(&mut self, tabs: &[Tab], active: usize, left: TabId, right: TabId) {
        self.sync(tabs, active);
        let key = |doc| self.owner(doc).map(|v| v.key);
        if let (Some(left), Some(right)) = (key(left), key(right)) {
            self.move_to(right, 1, None);
            self.selected.insert(0, left);
        }
    }
    fn cycle(&self, key: u64, reverse: bool) -> u64 {
        let i = self
            .items
            .iter()
            .position(|e| e.key == key)
            .unwrap_or_default();
        let n = self.items.len();
        self.items[if reverse {
            (i + n - 1) % n
        } else {
            (i + 1) % n
        }]
        .key
    }
    fn broadcast(&mut self, source: u64, top: u64) {
        for (&group, &key) in &self.selected {
            if key != source
                && let Some(v) = self
                    .items
                    .iter_mut()
                    .find(|e| e.group == group && e.key == key)
            {
                v.pending_top = Some(top);
            }
        }
    }
}
impl App {
    pub fn reconcile_views(&mut self) {
        self.views.sync(&self.tabs, self.active);
    }
    pub fn close_view(&mut self) {
        self.reconcile_views();
        if !self.views.close_duplicate(&mut self.tabs, &mut self.active) {
            self.close();
        }
    }
    pub fn view_command(&mut self, cmd: Command) -> io::Result<()> {
        self.reconcile_views();
        let t = &self.tabs[self.active];
        let views = &mut self.views;
        let Some((current, group)) = views.owner(t.id).map(|v| (v.key, v.group)) else {
            return Ok(());
        };
        let next = match cmd {
            Configure => {
                views.configure();
                return Ok(());
            }
            Choose(key) => key,
            Next | Previous => views.cycle(current, cmd == Previous),
            Merge => {
                views.reunite();
                current
            }
            Synchronize => {
                views.synced = !views.synced && views.selected.len() > 1;
                if views.synced {
                    views.broadcast(current, t.view_top());
                } else {
                    for item in &mut views.items {
                        item.pending_top = None;
                    }
                }
                current
            }
            Duplicate | Right | Below => {
                if views.items.len().saturating_sub(self.tabs.len()) >= 64 {
                    return Err(io::Error::other(tr("Limite de 64 vues supplémentaires")));
                }
                let target = if cmd == Duplicate {
                    group
                } else {
                    views.horizontal = cmd == Below;
                    if group == 0 { 1 } else { 0 }
                };
                views.insert(t, target, Some(Box::new(State::fork(t))))
            }
            Move | Detach => {
                let target = if cmd == Detach {
                    views.allocate()
                } else if group == 0 {
                    1
                } else {
                    0
                };
                views.move_to(current, target, None);
                current
            }
        };
        views.activate(next, &mut self.tabs, &mut self.active);
        views.focus = views.items.iter().find(|v| v.key == next).map(|v| v.group);
        Ok(())
    }
}
impl Tab {
    fn view_top(&self) -> u64 {
        if self.text.visible {
            self.text.first_byte().unwrap_or(self.cursor.pos)
        } else {
            self.grid.visible(self.cursor.pos, self.doc.len()).start
        }
    }
    fn scroll_view(&mut self, offset: u64) {
        let at = offset.min(self.doc.len());
        self.cursor.reveal = false;
        if self.text.visible {
            self.text.align_to(at);
        } else {
            self.grid.align_to(at);
        }
    }
}
