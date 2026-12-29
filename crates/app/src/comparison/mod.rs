mod panel;
mod visual;
use crate::interface::tr;
use crate::{Tab, job::Job, timeline::TabId};
use hexaforge_core::{
    Snapshot,
    comparison::{self, Kind, Options, Report, Row},
};
use hexaforge_editor::number;
use std::{
    io,
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};
pub(crate) use visual::Scroll;

#[derive(Clone, PartialEq, Eq)]
struct Side {
    id: TabId,
    full: bool,
    at: String,
    len: String,
}
impl Side {
    fn new(t: &Tab) -> Self {
        let mut s = Self {
            id: t.id,
            full: true,
            at: String::new(),
            len: String::new(),
        };
        s.set(t.cursor.selection(t.doc.len()).unwrap_or(0..t.doc.len()));
        s
    }
    fn set(&mut self, r: Range<u64>) {
        self.at = format!("0x{:X}", r.start);
        self.len = (r.end - r.start).to_string();
    }
    fn range(&self, t: &Tab) -> io::Result<Range<u64>> {
        if self.full {
            return Ok(0..t.doc.len());
        }
        let start = number(&self.at)?;
        let end = start
            .checked_add(number(&self.len)?)
            .filter(|&v| v <= t.doc.len())
            .ok_or_else(|| io::Error::other(tr("Plage hors du document")))?;
        Ok(start..end)
    }
}

#[derive(Default)]
pub struct Comparison {
    visual: visual::Views,
    sides: Option<[Side; 2]>,
    sources: Option<[Snapshot; 2]>,
    job: Option<Job<Report>>,
    pub(super) report: Option<Arc<Report>>,
    options: Options,
    pub(super) matches: bool,
    current: Option<usize>,
    scroll: bool,
    pending: Option<Instant>,
    jump_on_finish: bool,
    next_rank: usize,
    notice: String,
    // Après une fusion, l’annulation doit aussi retrouver les bornes précédentes.
    saved_scopes: Vec<(TabId, u64, [Side; 2])>,
}

impl Comparison {
    pub fn visible(&self) -> bool {
        self.sides.is_some()
    }
    pub fn close(&mut self) {
        self.visual = Default::default();
        self.reset();
        self.sides = None;
    }
    pub fn prepare(&mut self, tabs: &[Tab], active: usize) -> usize {
        let left = if active > 0 {
            active - 1
        } else {
            1.min(tabs.len() - 1)
        };
        self.sides = Some([Side::new(&tabs[left]), Side::new(&tabs[active])]);
        left
    }
    pub fn toggle(&mut self, tabs: &[Tab], active: usize) -> io::Result<()> {
        if self.visible() {
            self.close();
            return Ok(());
        }
        let left = self.prepare(tabs, active);
        if left == active {
            self.notice = tr("Définissez deux plages ou ouvrez un second document.").into();
            return Ok(());
        }
        self.start(tabs, true)
    }
    fn reset(&mut self) {
        self.job = None;
        self.pending = None;
        self.sources = None;
        self.report = None;
        self.current = None;
        self.notice.clear();
        self.saved_scopes.clear();
    }
    fn indices(&self, tabs: &[Tab]) -> io::Result<[usize; 2]> {
        let Some(sides) = self.sides.as_ref() else {
            return Err(io::Error::other(tr("Ouvrez une comparaison")));
        };
        let find = |s: &Side| {
            tabs.iter()
                .position(|t| t.id == s.id)
                .ok_or_else(|| io::Error::other(tr("Une source de la comparaison a été fermée")))
        };
        Ok([find(&sides[0])?, find(&sides[1])?])
    }
    fn fresh(&self, tabs: &[Tab], pair: [usize; 2]) -> bool {
        self.sources
            .as_ref()
            .is_some_and(|s| (0..2).all(|k| s[k].same_root(tabs[pair[k]].doc.snapshot())))
    }
    fn start(&mut self, tabs: &[Tab], jump: bool) -> io::Result<()> {
        let [a, b] = self.indices(tabs)?;
        let sides = self.sides.as_ref().unwrap();
        self.pending = None;
        self.job = None;
        self.report = None;
        self.current = None;
        self.notice.clear();
        self.jump_on_finish = jump;
        if jump {
            self.next_rank = 0;
        }
        let left = tabs[a].doc.snapshot().clone();
        let right = tabs[b].doc.snapshot().clone();
        self.sources = Some([left.clone(), right.clone()]);
        let ra = sides[0]
            .range(&tabs[a])
            .map_err(|e| io::Error::other(format!("A — {e}")))?;
        let rb = sides[1]
            .range(&tabs[b])
            .map_err(|e| io::Error::other(format!("B — {e}")))?;
        let options = self.options;
        self.job = Some(Job::named(
            tr("Comparaison de documents"),
            move |progress| comparison::compare((&left, ra), (&right, rb), options, progress),
        ));
        Ok(())
    }
    fn rank(&self) -> usize {
        match (self.report.as_ref(), self.current) {
            (Some(report), Some(i)) => report.differences.partition_point(|&v| v < i),
            _ => 0,
        }
    }
    fn refresh(&mut self, tabs: &mut [Tab], pair: [usize; 2]) -> io::Result<()> {
        if self.sources.is_some() && !self.fresh(tabs, pair) {
            if self.current.is_some() {
                self.next_rank = self.rank();
            }
            let old = self.sources.as_ref().unwrap();
            for k in 0..2 {
                let t = &tabs[pair[k]];
                if !old[k].same_root(t.doc.snapshot())
                    && let Some((_, _, sides)) = self
                        .saved_scopes
                        .iter()
                        .rev()
                        .find(|(id, rev, _)| *id == t.id && *rev == t.doc.revision())
                {
                    for (cur, prev) in self.sides.as_mut().unwrap().iter_mut().zip(sides) {
                        if cur.id == t.id {
                            cur.clone_from(prev);
                        }
                    }
                }
            }
            self.job = None;
            self.report = None;
            self.current = None;
            self.sources = Some(pair.map(|i| tabs[i].doc.snapshot().clone()));
            self.pending = Some(Instant::now() + Duration::from_millis(220));
            self.notice = tr("Actualisation…").into();
        }
        if self.pending.is_some_and(|at| Instant::now() >= at) {
            self.start(tabs, false)?;
        }
        if let Some(result) = Job::poll(&mut self.job) {
            let report = result?;
            self.current = report
                .differences
                .get(
                    self.next_rank
                        .min(report.differences.len().saturating_sub(1)),
                )
                .copied();
            self.report = Some(Arc::new(report));
            self.scroll = true;
            if self.jump_on_finish
                && let Some(i) = self.current
            {
                self.select(tabs, pair, i, 1);
            }
        }
        Ok(())
    }
    fn select(&mut self, tabs: &mut [Tab], [a, b]: [usize; 2], index: usize, side: usize) {
        let Some(row) = self.report.as_ref().and_then(|r| r.rows.get(index)) else {
            return;
        };
        for (k, (i, r)) in [(a, &row.a), (b, &row.b)].into_iter().enumerate() {
            if a != b || side == k {
                tabs[i].cursor.select(r.clone());
                tabs[i].reason = Some(tr("Comparaison"));
            }
        }
        self.current = Some(index);
        self.visual.reveal = true;
    }
    pub fn navigate(&mut self, tabs: &mut [Tab], prev: bool) -> io::Result<()> {
        let pair = self.indices(tabs)?;
        if !self.fresh(tabs, pair) {
            return Ok(());
        }
        let Some(report) = self.report.as_ref() else {
            return Ok(());
        };
        let diffs = &report.differences;
        if diffs.is_empty() {
            return Ok(());
        }
        let next = if prev {
            self.rank().checked_sub(1).unwrap_or(diffs.len() - 1)
        } else {
            let rank = self
                .current
                .map_or(0, |i| diffs.partition_point(|&d| d <= i));
            rank % diffs.len()
        };
        self.select(tabs, pair, diffs[next], 1);
        self.scroll = true;
        Ok(())
    }
    fn row(&self) -> Option<&Row> {
        self.report.as_ref()?.rows.get(self.current?)
    }
    fn check_merge(
        &self,
        tabs: &[Tab],
        pair: [usize; 2],
        target: usize,
    ) -> io::Result<[Range<u64>; 2]> {
        if !self.fresh(tabs, pair) {
            return Err(io::Error::other(tr("Comparaison périmée")));
        }
        let row = self
            .row()
            .filter(|r| r.kind != Kind::Equal)
            .ok_or_else(|| io::Error::other(tr("Choisissez une différence")))?;
        let dst = &tabs[pair[target]];
        if dst.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        let ranges = [row.a.clone(), row.b.clone()];
        let [from, to] = [ranges[1 - target].clone(), ranges[target].clone()];
        dst.doc
            .capabilities()
            .check_edit(to.end - to.start, from.end - from.start)?;
        if tabs[pair[1 - target]]
            .doc
            .snapshot()
            .subrange(from.clone())?
            .has_gaps()
        {
            return Err(io::Error::other(tr(
                "La plage source contient des adresses non mappées",
            )));
        }
        Ok([from, to])
    }
    fn merge(&mut self, tabs: &mut [Tab], target: usize) -> io::Result<usize> {
        let pair = self.indices(tabs)?;
        let [from, to] = self.check_merge(tabs, pair, target)?;
        let block = tabs[pair[1 - target]].doc.snapshot().subrange(from)?;
        let size = block.len();
        let dst = &mut tabs[pair[target]];
        let sides = self.sides.as_mut().unwrap();
        let before = (dst.id, dst.doc.revision(), sides.clone());
        let delta = size as i128 - (to.end - to.start) as i128;
        let mut updated = sides.clone();
        for (k, s) in updated.iter_mut().enumerate() {
            if s.id != dst.id || s.full {
                continue;
            }
            let r = s.range(dst)?;
            let shift = |v: u64| (v as i128 + delta) as u64;
            if k == target {
                s.set(r.start..shift(r.end));
            } else if to.end <= r.start {
                s.set(shift(r.start)..shift(r.end));
            } else if to.start < r.end && delta != 0 {
                return Err(io::Error::other(tr(
                    "Redimensionnement impossible sur ces plages superposées",
                )));
            }
        }
        dst.doc.replace_snapshot(
            to.clone(),
            block,
            if target == 1 {
                "Fusion A vers B"
            } else {
                "Fusion B vers A"
            },
        )?;
        *sides = updated;
        self.saved_scopes.push(before);
        self.saved_scopes
            .push((dst.id, dst.doc.revision(), sides.clone()));
        dst.cursor.select(to.start..to.start + size);
        dst.reason = Some(tr("Fusion"));
        dst.invalidate();
        self.refresh(tabs, pair)?;
        Ok(pair[target])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn tab(data: &[u8]) -> Tab {
        Tab {
            doc: Document::from_bytes(data.to_vec(), Access::Resizable),
            ..Default::default()
        }
    }
    fn finish(c: &mut Comparison, tabs: &mut [Tab]) -> io::Result<()> {
        let start = Instant::now();
        let indices = c.indices(tabs)?;
        loop {
            if c.pending.is_some() {
                c.pending = Some(Instant::now());
            }
            c.refresh(tabs, indices)?;
            if c.report.is_some() {
                return Ok(());
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::yield_now();
        }
    }
    #[test]
    fn sync_navigate_merge_undo_recalculate() -> io::Result<()> {
        let mut tabs = [tab(b"abcdefghi"), tab(b"aZcdeFghi")];
        let mut c = Comparison::default();
        c.toggle(&tabs, 1)?;
        finish(&mut c, &mut tabs)?;
        for t in &tabs {
            assert_eq!(t.cursor.selection(9), Some(1..2));
        }
        c.navigate(&mut tabs, true)?;
        assert_eq!(tabs[0].cursor.pos, 5);
        assert_eq!(tabs[1].cursor.pos, 5);
        c.navigate(&mut tabs, false)?;
        assert_eq!(c.merge(&mut tabs, 1)?, 1);
        assert_eq!(tabs[1].doc.snapshot().slice(0..9)?, b"abcdeFghi");
        finish(&mut c, &mut tabs)?;
        assert_eq!(c.row().unwrap().a, 5..6);
        c.merge(&mut tabs, 0)?;
        finish(&mut c, &mut tabs)?;
        assert!(c.report.as_ref().unwrap().differences.is_empty());
        for t in &mut tabs {
            t.history(false);
        }
        finish(&mut c, &mut tabs)?;
        assert_eq!(c.report.as_ref().unwrap().differences.len(), 2);
        Ok(())
    }
    #[test]
    fn resizes_same_source_and_restores_both_scopes() -> io::Result<()> {
        let mut tabs = [tab(b"abc---abXYc")];
        let mut c = Comparison::default();
        c.toggle(&tabs, 0)?;
        for (s, r) in c.sides.as_mut().unwrap().iter_mut().zip([0..3, 6..11]) {
            s.full = false;
            s.set(r);
        }
        c.start(&tabs, true)?;
        finish(&mut c, &mut tabs)?;
        assert_eq!(c.row().unwrap().kind, Kind::Added);
        c.merge(&mut tabs, 0)?;
        finish(&mut c, &mut tabs)?;
        assert_eq!(tabs[0].doc.snapshot().slice(0..13)?, b"abXYc---abXYc");
        assert_eq!(c.sides.as_ref().unwrap()[1].range(&tabs[0])?, 8..13);
        assert!(c.report.as_ref().unwrap().differences.is_empty());
        tabs[0].history(false);
        finish(&mut c, &mut tabs)?;
        assert_eq!(c.sides.as_ref().unwrap()[1].range(&tabs[0])?, 6..11);
        assert_eq!(c.row().unwrap().b, 8..10);
        assert_eq!(tabs[0].doc.snapshot().slice(0..11)?, b"abc---abXYc");
        Ok(())
    }
    #[test]
    fn stale_reload_closed_and_locked_targets_are_rejected() -> io::Result<()> {
        let mut tabs = [tab(b"alpha"), tab(b"bravo")];
        let mut c = Comparison::default();
        c.toggle(&tabs, 1)?;
        finish(&mut c, &mut tabs)?;
        tabs[1].doc.set_locked(true);
        assert!(c.merge(&mut tabs, 1).is_err());
        tabs[1].doc = Document::from_bytes(b"gamma".to_vec(), Access::Resizable);
        assert!(c.merge(&mut tabs, 1).is_err());
        assert_eq!(tabs[1].doc.revision(), 0);
        tabs.swap(0, 1);
        assert_eq!(c.indices(&tabs)?, [1, 0]);
        assert!(c.indices(&tabs[..1]).is_err());
        Ok(())
    }
}
