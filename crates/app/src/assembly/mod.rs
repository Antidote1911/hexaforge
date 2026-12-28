//! Detached instruction window. A tab revision owns one immutable listing.
#[cfg(test)]
mod tests;
mod ui;

use crate::{App, Tab, interface::tr, job::Job, timeline::TabId};
use eframe::egui::Context;
use hexaforge_core::Snapshot;
use hexaforge_editor::{
    assembly::{Description, Page, Plan, Target},
    number,
};
use std::{collections::VecDeque, io, ops::Range, time::Duration};

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    target: Target,
    custom: Option<Description>,
    choose_json: bool,
    description_path: String,
    parsing: Option<Job<Description>>,
    image: String,
    load: String,
    error: String,
    session: Option<Session>,
}

struct Loaded {
    page: Page,
    starts: VecDeque<u64>,
}

struct Session {
    tab: TabId,
    revision: u64,
    source: Snapshot,
    plan: Plan,
    result: Option<Loaded>,
    job: Option<Job<Loaded>>,
    cursor: u64,
    reveal: Option<u64>,
    pending_selection: Option<u64>,
    back: Vec<u64>,
}

fn locate(
    source: Snapshot,
    plan: Plan,
    mut starts: VecDeque<u64>,
    goal: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Loaded> {
    let mut reader = plan.reader(&source)?;
    // Always decode from an established instruction boundary, even when the
    // requested address points into the middle of a variable-width instruction.
    let first = starts
        .iter()
        .copied()
        .rev()
        .find(|&p| p <= goal)
        .unwrap_or(plan.range.start);
    let mut pos = first;
    while starts.back().is_some_and(|&n| n > pos) {
        starts.pop_back();
    }
    loop {
        if !progress(pos - first, goal - first + 1) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Décodage interrompu"),
            ));
        }
        let page = reader.page(pos)?;
        if starts.back() != Some(&pos) {
            starts.push_back(pos);
        }
        if starts.len() > 4096 {
            starts.pop_front();
        }
        if page.range.contains(&goal) {
            return Ok(Loaded { page, starts });
        }
        pos = page.range.end;
    }
}

impl Session {
    fn new(t: &Tab, plan: Plan) -> Self {
        let start = plan.range.start;
        let mut s = Self {
            tab: t.id,
            revision: t.doc.revision(),
            source: t.doc.snapshot().clone(),
            plan,
            result: None,
            job: None,
            cursor: t.cursor.pos,
            reveal: None,
            pending_selection: None,
            back: vec![],
        };
        s.seek(start);
        s
    }
    fn matches(&self, t: &Tab) -> bool {
        self.tab == t.id
            && self.revision == t.doc.revision()
            && self.source.same_root(t.doc.snapshot())
    }
    fn seek(&mut self, pos: u64) {
        if !self.plan.range.contains(&pos) {
            return;
        }
        self.pending_selection = None;
        self.reveal = Some(pos);
        self.job = None;
        if self
            .result
            .as_ref()
            .is_some_and(|r| r.page.range.contains(&pos))
        {
            return;
        }
        let starts = self
            .result
            .as_ref()
            .map(|r| r.starts.clone())
            .unwrap_or_default();
        let source = self.source.clone();
        let plan = self.plan.clone();
        self.job = Some(Job::spawn(move |progress| {
            locate(source, plan, starts, pos, progress)
        }));
    }
    fn observe(&mut self, t: &Tab) {
        if self.cursor != t.cursor.pos {
            self.cursor = t.cursor.pos;
            self.seek(self.cursor);
        }
    }
    fn jump(&mut self, t: &mut Tab, pos: u64, remember: bool) {
        if !self.plan.range.contains(&pos) {
            return;
        }
        if remember && self.plan.range.contains(&self.cursor) {
            if self.back.len() >= 128 {
                self.back.remove(0);
            }
            self.back.push(self.cursor);
        }
        self.seek(pos);
        if self.job.is_some() {
            self.pending_selection = Some(pos);
        } else {
            self.select(t, pos);
        }
    }
    fn select(&mut self, t: &mut Tab, pos: u64) {
        if let Some(result) = &self.result
            && let Some(i) = result.page.index(pos)
        {
            let row = &result.page.rows[i];
            t.clear_columns();
            t.cursor.select(row.range.clone());
            t.reason = Some("Désassemblage");
            self.cursor = row.range.start;
        }
    }
}

impl Tool {
    pub fn toggle(&mut self, t: &Tab) {
        self.open = !self.open;
        if self.open {
            self.attach(t);
        } else {
            self.session = None;
            self.parsing = None;
        }
    }
    fn attach(&mut self, t: &Tab) {
        self.image = "0x0".into();
        self.load = format!("0x{:X}", t.base.0);
        self.apply(t, t.cursor.selection(t.doc.len()).unwrap_or(0..t.doc.len()));
    }
    fn plan(&self, range: Range<u64>) -> io::Result<Plan> {
        let image = number(&self.image)?;
        let load = number(&self.load)?;
        if range.is_empty() || image > range.start {
            return Err(io::Error::other(tr(
                "Début de l’image hors de la plage utilisable",
            )));
        }
        let plan = Plan {
            range,
            image,
            load,
            target: self.target,
            custom: self.custom.clone(),
        };
        if plan.address(plan.range.end - 1).is_none() {
            return Err(io::Error::other(tr("Adresse de chargement hors limites")));
        }
        Ok(plan)
    }
    fn apply(&mut self, t: &Tab, range: Range<u64>) {
        self.error.clear();
        match self.plan(range) {
            Ok(plan) => self.session = Some(Session::new(t, plan)),
            Err(e) => self.error = e.to_string(),
        }
    }
}

impl App {
    pub(crate) fn show_assembly(&mut self, ctx: &Context, enabled: bool) {
        if !self.assembly.open {
            return;
        }
        let t = &mut self.tabs[self.active];
        let tool = &mut self.assembly;
        if tool.session.as_ref().is_some_and(|s| !s.matches(t)) {
            tool.session = None;
        }
        if tool.session.is_none() && !t.doc.is_empty() {
            tool.attach(t);
        }
        if let Some(s) = &mut tool.session {
            s.observe(t);
            if let Some(result) = Job::poll(&mut s.job) {
                match result {
                    Ok(loaded) => {
                        s.result = Some(loaded);
                        if let Some(pos) = s.pending_selection.take() {
                            s.select(t, pos);
                        }
                        tool.error.clear();
                    }
                    Err(e) => tool.error = e.to_string(),
                }
            }
            if s.job.is_some() {
                ctx.request_repaint_after(Duration::from_millis(32));
            }
        }
        if let Some((source, plan)) = tool.window(ctx, t, enabled)
            && let Err(e) = self.export_file(
                "instructions",
                tr("Désassemblage"),
                "asm",
                move |out, progress| plan.reader(&source)?.export(out, progress).map(|_| ()),
            )
        {
            self.message = e.to_string();
        }
    }
}
