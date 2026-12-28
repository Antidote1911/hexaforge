//! Adapter between the editor's immutable snapshots and statically linked
//! extensions. Only this adapter knows about tabs, jobs and the GUI.
mod atelier;
mod manager;
#[cfg(test)]
mod tests;
mod ui;

use crate::{App, Tab, interface::tr, job::Job, timeline::TabId};
use hexaforge_core::{Access, Document, Snapshot};
use hexaforge_extensions::v1::*;
use std::{io, ops::Range};

fn invalid(s: &str) -> io::Error {
    io::Error::other(tr(s).to_owned())
}

#[derive(Clone)]
struct Target {
    tab: TabId,
    revision: u64,
    data: Snapshot,
    big: bool,
    range: Range<u64>,
}

impl Target {
    fn capture(t: &Tab, feature: &Feature) -> io::Result<Option<Self>> {
        if matches!(feature, Feature::Source(_)) {
            return Ok(None);
        }
        if t.external || t.loading || t.doc.following() {
            return Err(invalid(tr("Document indisponible")));
        }
        if t.columns.active() {
            return Err(invalid("Choisissez une sélection continue"));
        }
        let len = t.doc.len();
        let selection = t.cursor.selection(len);
        let range = if let Feature::Inspector(handler) = feature {
            let at = t.cursor.pos.min(len);
            at..len.min(at.saturating_add(handler.width() as u64))
        } else {
            selection.unwrap_or(0..len)
        };
        if range.end - range.start > MAX_INPUT as u64 {
            return Err(invalid("Sélectionnez une plage de 1 Mio au maximum"));
        }
        Ok(Some(Self {
            tab: t.id,
            revision: t.doc.revision(),
            data: t.doc.snapshot().clone(),
            big: t.big,
            range,
        }))
    }
    fn matches(&self, other: &Self) -> bool {
        self.tab == other.tab
            && self.revision == other.revision
            && self.big == other.big
            && self.range == other.range
            && self.data.same_root(&other.data)
    }
    fn select(&self, tab: &mut Tab, feature: &Feature, range: Range<usize>) -> io::Result<()> {
        if !Self::capture(tab, feature)?.is_some_and(|t| self.matches(&t))
            || range.start >= range.end
            || range.end as u64 > self.range.end - self.range.start
        {
            return Err(invalid("La cible a changé. Relancez le module."));
        }
        tab.clear_columns();
        tab.cursor
            .select(self.range.start + range.start as u64..self.range.start + range.end as u64);
        tab.reason = Some("Extension Rust");
        Ok(())
    }
}

fn run(
    entry: Entry,
    target: Option<Target>,
    argument: String,
    direction: Direction,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Output> {
    let (bytes, offset, big_endian) = if let Some(source) = target {
        source.data.check_sources()?;
        let bytes = source.data.slice(source.range.clone())?;
        source.data.check_sources()?;
        (bytes, source.range.start, source.big)
    } else {
        (vec![], 0, false)
    };
    entry.run(
        Input {
            bytes: &bytes,
            offset,
            big_endian,
            argument: &argument,
            progress,
        },
        direction,
    )
}

#[derive(Default)]
struct Execution {
    target: Option<Target>,
    job: Option<Job<Output>>,
    result: Option<Output>,
    texture: Option<eframe::egui::TextureHandle>,
    error: String,
}

impl Execution {
    fn matches(&self, target: Option<&Target>) -> bool {
        match (&self.target, target) {
            (Some(old), Some(new)) => old.matches(new),
            (None, None) => true,
            _ => false,
        }
    }
}

pub(crate) struct Panel {
    manager: manager::Manager,
    open: bool,
    registry: Registry,
    selected: usize,
    argument: String,
    direction: Direction,
    execution: Execution,
}

impl Default for Panel {
    fn default() -> Self {
        let mut registry = Registry::default();
        registry
            .register(atelier::module())
            .expect("Déclarations du module atelier");
        Self {
            manager: Default::default(),
            registry,
            open: false,
            selected: 0,
            argument: String::new(),
            direction: Direction::Encode,
            execution: Execution::default(),
        }
    }
}
enum Action {
    Open,
    Select(Range<usize>),
}
impl Panel {
    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.execution = Execution::default();
        }
    }
    fn entry(&self) -> &Entry {
        self.registry
            .entries()
            .nth(self.selected)
            .expect("Module sélectionné")
    }
    fn launch(&mut self, target: Option<Target>) {
        let entry = self.entry().clone();
        let capture = target.clone();
        let argument = self.argument.clone();
        let direction = self.direction;
        self.execution = Execution {
            target,
            job: Some(Job::named("Extension Rust", move |progress| {
                run(entry, capture, argument, direction, progress)
            })),
            ..Default::default()
        };
    }
}

impl App {
    pub(crate) fn show_extensions(&mut self, ctx: &eframe::egui::Context, enabled: bool) {
        self.extensions.show_manager(ctx, enabled);
        if let Some(action) = self.extensions.show(ctx, enabled, &self.tabs[self.active])
            && let Err(error) = self.apply_extension(action)
        {
            self.extensions.execution.error = error.to_string();
        }
    }
    fn apply_extension(&mut self, action: Action) -> io::Result<()> {
        let panel = &self.extensions;
        let feature = &panel.entry().feature;
        let current = Target::capture(&self.tabs[self.active], feature)?;
        if !panel.execution.matches(current.as_ref()) {
            return Err(invalid("La cible a changé. Relancez le module."));
        }
        match action {
            Action::Select(range) => {
                let target = current.ok_or_else(|| invalid(tr("Cible absente")))?;
                target.select(&mut self.tabs[self.active], feature, range)?;
            }
            Action::Open => {
                let (data, text) = match panel.execution.result.as_ref() {
                    Some(Output::Bytes(data)) => (data.clone(), false),
                    Some(Output::Text(s)) => (s.as_bytes().to_vec(), true),
                    _ => return Err(invalid(tr("Aucun résultat à ouvrir"))),
                };
                let title = tr(panel.entry().label).to_owned();
                self.comparison.close();
                self.new_tab();
                let t = &mut self.tabs[self.active];
                t.alias = title;
                t.doc = Document::from_bytes(data, Access::Resizable);
                if text {
                    t.toggle_text()?;
                }
            }
        }
        Ok(())
    }
}
