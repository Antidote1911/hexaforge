mod scan;
#[cfg(test)]
mod tests;

use super::tree::worker;
use super::{Ending, Index, Job, Row, Syntax, Tab};
use crate::interface::tr;
use crate::theme::colors;
use eframe::egui::{Color32, Context};
use scan::{Block, Role, Scan, Token};
use std::{collections::BTreeSet, io, sync::Arc};

const MAX_BYTES: u64 = hexaforge_models::language::MAX_SOURCE as u64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Match,
    Definition,
    Toggle,
    Collapse,
    Expand,
}

#[derive(Default)]
pub(super) struct Code {
    pending: Option<(Arc<Index>, Syntax)>,
    job: Option<Job<Scan>>,
    scan: Option<Scan>,
    collapsed: BTreeSet<u32>,
    skips: Vec<Skip>,
    pub error: String,
}
struct Skip {
    start: u64,
    after: u64,
    at: u64,
    removed: u64,
}
impl Code {
    pub fn sync(&mut self, ctx: &Context, idx: &Arc<Index>, syntax: Syntax) {
        if !syntax.model() {
            *self = Self::default();
            return;
        }
        if !self
            .pending
            .as_ref()
            .is_some_and(|(old, s)| Arc::ptr_eq(old, idx) && syntax == *s)
        {
            if !self.pending.as_ref().is_some_and(|(old, s)| {
                idx.source.same_root(&old.source)
                    && old.layout.encoding == idx.layout.encoding
                    && syntax == *s
            }) {
                self.collapsed.clear();
            }
            self.pending = Some((idx.clone(), syntax));
            self.job = None;
            self.error.clear();
            self.skips.clear();
            self.scan = None;
            if idx.source.len() > MAX_BYTES {
                self.error = tr("Analyse du code limitée à 1 Mio").into();
            } else if idx.source.len() <= 32768 {
                self.receive(Scan::build(idx, syntax, &mut |_, _| true));
            } else {
                let idx = idx.clone();
                self.job = Some(Job::spawn(move |progress| {
                    Scan::build(&idx, syntax, progress)
                }));
            }
        }
        if let Some(result) = Job::poll(&mut self.job) {
            self.receive(result);
        }
        if self.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
    }
    fn receive(&mut self, result: io::Result<Scan>) {
        match result {
            Ok(data) => {
                self.scan = Some(data);
                self.rebuild();
            }
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn ready(&self) -> bool {
        self.scan.is_some()
    }
    fn rebuild(&mut self) {
        self.skips.clear();
        let Some(scan) = &self.scan else {
            return;
        };
        let mut removed = 0;
        for block in &scan.pairs {
            if !self.collapsed.contains(&block.start) {
                continue;
            }
            let start = block.first as u64 + 1;
            let after = block.last as u64 + 1;
            if let Some(skip) = self.skips.last_mut()
                && start <= skip.after
            {
                if after > skip.after {
                    removed += after - skip.after;
                    skip.after = after;
                    skip.removed = removed;
                }
                continue;
            }
            let at = start - removed;
            removed += after - start;
            self.skips.push(Skip {
                start,
                after,
                at,
                removed,
            });
        }
    }
    pub fn visual(&self, row: u64) -> u64 {
        let n = self.skips.partition_point(|s| s.start <= row);
        if n == 0 {
            return row;
        }
        let s = &self.skips[n - 1];
        if row < s.after {
            s.at - 1
        } else {
            row - s.removed
        }
    }
    pub fn physical(&self, row: u64) -> u64 {
        let n = self.skips.partition_point(|s| s.at <= row);
        if n == 0 {
            row
        } else {
            row + self.skips[n - 1].removed
        }
    }
    pub fn page(&self, idx: &Index, top: u64, count: u64) -> io::Result<Vec<Row>> {
        if self.skips.is_empty() {
            return idx.page(top, count);
        }
        let mut out = vec![];
        let mut cursor = top;
        let end = top.saturating_add(count).min(self.visual(idx.rows));
        for s in &self.skips[self.skips.partition_point(|s| s.at <= top)..] {
            if s.at >= end {
                break;
            }
            out.extend(idx.page(self.physical(cursor), s.at - cursor)?);
            cursor = s.at;
        }
        if cursor < end {
            out.extend(idx.page(self.physical(cursor), end - cursor)?);
        }
        Ok(out)
    }
    pub fn unfold_to(&mut self, row: u64) {
        if self.physical(self.visual(row)) == row {
            return;
        }
        if let Some(data) = &self.scan {
            for p in &data.pairs {
                if u64::from(p.first) < row && row <= u64::from(p.last) {
                    self.collapsed.remove(&p.start);
                }
            }
        }
        self.rebuild();
    }
    pub fn marker(&self, row: u64) -> Option<(bool, u64)> {
        let blocks = &self.scan.as_ref()?.pairs;
        let i = blocks.partition_point(|b| u64::from(b.first) < row);
        let b = blocks.get(i).filter(|b| u64::from(b.first) == row)?;
        Some((
            self.collapsed.contains(&b.start),
            u64::from(b.last - b.first),
        ))
    }
    fn containing(&self, row: u64) -> Option<Block> {
        let blocks = &self.scan.as_ref()?.pairs;
        let i = blocks.partition_point(|b| u64::from(b.first) < row);
        if let Some(b) = blocks.get(i).filter(|b| u64::from(b.first) == row) {
            return Some(*b);
        }
        blocks[..i]
            .iter()
            .rfind(|b| u64::from(b.last) >= row)
            .copied()
    }
    pub fn toggle(&mut self, row: u64, recursive: bool) -> Option<u64> {
        let block = self.containing(row)?;
        let add = !self.collapsed.contains(&block.start);
        let blocks = &self.scan.as_ref()?.pairs;
        let i = blocks.partition_point(|p| p.start < block.start);
        for b in &blocks[i..] {
            if b.start > block.end || (!recursive && b.start != block.start) {
                break;
            }
            if add {
                self.collapsed.insert(b.start);
            } else {
                self.collapsed.remove(&b.start);
            }
        }
        self.rebuild();
        Some(block.start as u64)
    }
    fn token(&self, offset: u64, after: bool) -> Option<&Token> {
        let tokens = &self.scan.as_ref()?.tokens;
        let i = tokens.partition_point(|t| u64::from(t.start) <= offset);
        tokens
            .get(i.checked_sub(1)?)
            .filter(|t| offset < u64::from(t.end) || after && offset == u64::from(t.end))
    }
    fn pair(&self, at: u64) -> Option<&Token> {
        self.token(at, false)
            .filter(|t| matches!(t.role, Role::Bracket(_)))
            .or_else(|| {
                self.token(at.checked_sub(1)?, false)
                    .filter(|t| matches!(t.role, Role::Bracket(_)) && u64::from(t.end) == at)
            })
    }
    pub fn highlight(&self, caret: u64) -> Option<[u64; 2]> {
        let pair = self.pair(caret)?;
        Some([pair.start as u64, pair.target? as u64])
    }
    pub fn color(&self, at: u64) -> Option<Color32> {
        let t = self.token(at, false)?;
        let c = colors();
        Some(match t.role {
            Role::String => crate::theme::readable(189, 216, 139),
            Role::Comment => c.muted,
            Role::Keyword => c.accent,
            Role::Type => c.value,
            Role::Function => crate::theme::readable(206, 173, 255),
            Role::Number => c.warning,
            Role::Member => crate::theme::readable(172, 209, 248),
            Role::Variable => crate::theme::readable(249, 202, 157),
            Role::Namespace => crate::theme::readable(220, 192, 253),
            Role::Bracket(n) => [c.warning, c.value, c.accent, c.text][n as usize],
            Role::Invalid => crate::theme::readable(255, 111, 118),
            Role::Ordinary => c.text,
        })
    }
}
impl Tab {
    pub fn code_syntax(&self) -> bool {
        self.text.visible
            && self
                .text
                .syntax
                .unwrap_or_else(|| self.detected_syntax())
                .model()
    }
    pub fn code_tools(&self) -> bool {
        self.code_syntax() || (self.text.visible && self.text.tree.ready())
    }
    pub fn code_action(&mut self, cmd: Command) -> io::Result<()> {
        if !self.code_tools() {
            return Err(io::Error::other(tr(
                "Choisissez un modèle ou activez une grammaire Tree-sitter",
            )));
        }
        let idx = self.text.ready(&self.doc)?;
        let len = self.doc.len();
        let at = self.text.caret(&self.cursor, len);
        let row = idx.locate(at)?.index;
        let code = &mut self.text.code;
        if !code.ready()
            || !code
                .pending
                .as_ref()
                .is_some_and(|(old, _)| Arc::ptr_eq(old, &idx))
        {
            return Err(io::Error::other(if code.error.is_empty() {
                tr("Analyse du code en cours").into()
            } else {
                code.error.clone()
            }));
        }
        let mut dest = None;
        let top = code.physical(self.text.top);
        match cmd {
            Command::Match => {
                dest = Some(
                    code.highlight(at)
                        .ok_or_else(|| io::Error::other(tr("Aucune paire à cette position")))?[1],
                )
            }
            Command::Definition => {
                let token = code
                    .token(at, false)
                    .filter(|t| t.target.is_some() && !matches!(t.role, Role::Bracket(_)));
                dest = Some(
                    token
                        .and_then(|t| t.target)
                        .ok_or_else(|| io::Error::other(tr("Déclaration locale introuvable")))?
                        as u64,
                );
            }
            Command::Toggle => {
                let open = code
                    .toggle(row, false)
                    .ok_or_else(|| io::Error::other(tr("Aucun bloc à cette ligne")))?;
                if code.physical(code.visual(row)) != row {
                    dest = Some(open);
                }
            }
            Command::Collapse => {
                if let Some(scan) = &code.scan {
                    code.collapsed.extend(scan.pairs.iter().map(|b| b.start));
                }
                code.rebuild();
                let first = code.physical(code.visual(row));
                if first != row {
                    dest = Some(idx.row(first)?.start);
                }
            }
            Command::Expand => {
                code.collapsed.clear();
                code.rebuild();
            }
        }
        self.text.top = code.visual(top);
        if let Some(pos) = dest {
            self.clear_columns();
            self.text.selection = None;
            self.text.desired_col = None;
            self.cursor.go(pos, false, len);
            self.reason = Some("Code");
        }
        Ok(())
    }
}

impl Code {
    /// Moves colours and folds along with the text, waiting for a new analysis.
    pub(super) fn follow(
        &mut self,
        old: &Index,
        new: &Index,
        report: &mut worker::Report,
    ) -> io::Result<()> {
        let a = old.source.slice(0..old.source.len())?;
        let b = new.source.slice(0..new.source.len())?;
        let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let same = a[start..]
            .iter()
            .rev()
            .zip(b[start..].iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        let (removed, added) = (a.len() - start - same, b.len() - start - same);
        let word = b[start..start + added]
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c >= 0x80);
        let move_to = |at: u32| {
            let at = at as usize;
            (if at <= start {
                at
            } else if at >= start + removed {
                at - removed + added
            } else {
                start
            }) as u32
        };
        // Typing at the end of a word extends it.
        let move_end = |at: u32| {
            if at as usize == start && word {
                (start + added) as u32
            } else {
                move_to(at)
            }
        };
        let shift = |r: &mut std::ops::Range<u32>| *r = move_to(r.start)..move_to(r.end);
        report.nodes.iter_mut().for_each(|n| shift(&mut n.span));
        report.folds.iter_mut().for_each(shift);
        report.pairs.iter_mut().flatten().for_each(shift);
        let Some(scan) = &mut self.scan else {
            return Ok(());
        };
        for t in &mut scan.tokens {
            t.start = move_to(t.start);
            t.end = move_end(t.end).max(t.start);
            t.target = t.target.map(move_to);
        }
        scan.tokens.retain(|t| t.start < t.end);
        let rows = new.rows as i64 - old.rows as i64;
        let relayout = old.layout != new.layout;
        let mut error = None;
        scan.pairs.retain_mut(|p| {
            let folded = self.collapsed.contains(&p.start);
            let after = |at: u32| at as usize > start;
            let (first, last) = (after(p.start), after(p.end));
            p.start = move_to(p.start);
            p.end = move_to(p.end);
            if relayout {
                // Only the folded blocks are worth locating again.
                if !folded {
                    return false;
                }
                let row = |at: u32| new.locate(at.into()).map(|r| r.index as u32);
                match (row(p.start), row(p.end.saturating_sub(1))) {
                    (Ok(a), Ok(b)) => (p.first, p.last) = (a, b),
                    (Err(e), _) | (_, Err(e)) => error = Some(e),
                }
            } else {
                let moved = |row: u32, after| {
                    let delta = if after { rows } else { 0 };
                    (i64::from(row) + delta).max(0) as u32
                };
                p.first = moved(p.first, first);
                p.last = moved(p.last, last);
            }
            p.first < p.last && u64::from(p.last) < new.rows
        });
        if let Some(e) = error {
            return Err(e);
        }
        self.collapsed = self.collapsed.iter().map(|&at| move_to(at)).collect();
        self.rebuild();
        Ok(())
    }
    /// Blocks folded before the analysis stay folded if they still exist.
    pub(super) fn restore_folds(&mut self, old: Self) {
        if let Some(scan) = &self.scan {
            self.collapsed = old
                .collapsed
                .into_iter()
                .filter(|at| scan.pairs.iter().any(|p| p.start == *at))
                .collect();
            self.rebuild();
        }
    }
    pub(super) fn from_tree(
        idx: &Arc<Index>,
        syntax: Syntax,
        r: &super::tree::worker::Report,
    ) -> io::Result<Self> {
        let mut pairs = Vec::new();
        let mut starts = Vec::new();
        idx.visit(0, idx.rows, |row| {
            starts.push(row.start as u32);
            Ok(())
        })?;
        let row = |b| starts.partition_point(|&v| v <= b).saturating_sub(1) as u32;
        for span in &r.folds {
            let first = row(span.start);
            let last = row(span.end.saturating_sub(1));
            if last > first {
                pairs.push(Block {
                    first,
                    last,
                    start: span.start,
                    end: span.end,
                });
            }
        }
        let mut mates = std::collections::BTreeMap::new();
        for [a, b] in &r.pairs {
            if !a.is_empty() && !b.is_empty() {
                mates.insert(a.start, (a.end, b.start));
                mates.insert(b.start, (b.end, a.start));
            }
        }
        let mut matches = mates.into_iter().peekable();
        let mut i = 0;
        let mut tokens = Vec::new();
        while i < r.colors.len() {
            if tokens.len() > 600_000 {
                return Err(io::Error::other(tr("Trop de segments de coloration")));
            }
            let start = i as u32;
            while matches.peek().is_some_and(|(k, _)| *k < start) {
                matches.next();
            }
            if let Some((_, (end, mate))) = matches.next_if(|(k, _)| *k == start) {
                tokens.push(Token {
                    start,
                    end,
                    // Tags keep their colour, brackets that of the text.
                    role: Role::Bracket(if r.colors[i] == 5 { 1 } else { 3 }),
                    target: Some(mate),
                });
                i = end as usize;
                continue;
            }
            let tint = r.colors[i];
            let after = matches.peek().map_or(r.colors.len(), |(n, _)| *n as usize);
            while i < after && r.colors[i] == tint {
                i += 1;
            }
            let role = match tint {
                1 => Role::Comment,
                2 => Role::String,
                3 => Role::Keyword,
                4 => Role::Number,
                5 => Role::Type,
                6 => Role::Function,
                7 => Role::Variable,
                8 => Role::Namespace,
                9 => Role::Invalid,
                worker::MEMBER => Role::Member,
                _ => continue,
            };
            tokens.push(Token {
                start,
                end: i as u32,
                role,
                target: None,
            });
        }
        let mut code = Self {
            pending: Some((idx.clone(), syntax)),
            ..Default::default()
        };
        code.receive(Ok(Scan { tokens, pairs }));
        Ok(code)
    }
}
