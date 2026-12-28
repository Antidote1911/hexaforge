//! Keep both coordinate systems while a script edits the working copy.
//! Only the touched ranges are compared, even for an insertion at byte zero
//! in a multi-gigabyte document.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::{Document, PositionMap};
use std::io;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Change {
    pub before: Range<u64>,
    pub after: Range<u64>,
}

#[derive(Default)]
pub(super) struct Tracker {
    // Sorted, disjoint ranges in the original and the current snapshot.
    spans: Vec<Change>,
    // Size changes in execution order preserve positions inside merged spans.
    pub moves: Movements,
}

#[derive(Default)]
pub(super) struct Movements(Vec<Change>);

impl Change {
    fn translate(&self, offset: u64, reverse: bool) -> u64 {
        let (from, to) = if reverse {
            (&self.after, &self.before)
        } else {
            (&self.before, &self.after)
        };
        if offset >= from.end {
            to.end.saturating_add(offset - from.end)
        } else if offset >= from.start {
            offset.min(to.end.saturating_sub(1).max(to.start))
        } else {
            offset
        }
    }

    // The host stores local offsets, whereas tracked edits have file offsets.
    // The selection end is exclusive and must stay put on insertion there.
    fn adjust_view(&self, view: &mut crate::language::EditorState, base: u64, len: u64) {
        let translate = |p: u64| {
            self.translate(base.saturating_add(p), false)
                .saturating_sub(base)
                .min(len)
        };
        view.cursor = translate(view.cursor);
        view.selection = view.selection.take().and_then(|r| {
            let start = translate(r.start);
            let end = if base.saturating_add(r.end) <= self.before.start {
                r.end
            } else if base.saturating_add(r.end) < self.before.end {
                r.end.min(self.after.end - base)
            } else {
                translate(r.end)
            };
            (start < end).then_some(start..end)
        });
        for mark in &mut view.bookmarks {
            mark.position = if mark.moving {
                view.cursor
            } else {
                translate(mark.position).min(len.saturating_sub(1))
            };
        }
    }
}

impl PositionMap for Movements {
    fn translate(&self, mut offset: u64, reverse: bool) -> u64 {
        for i in 0..self.0.len() {
            let change = &self.0[if reverse { self.0.len() - 1 - i } else { i }];
            offset = change.translate(offset, reverse);
        }
        offset
    }
}

impl Tracker {
    // The splice has already been validated and applied to the snapshot.
    pub(super) fn record(
        &mut self,
        r: Range<u64>,
        added: u64,
        view: &mut crate::language::EditorState,
        window: &Range<u64>,
    ) {
        let removed = r.end - r.start;
        if removed != added {
            let change = Change {
                before: r.clone(),
                after: r.start..r.start + added,
            };
            change.adjust_view(view, window.start, window.end - window.start);
            self.moves.0.push(change);
        }
        let lo = self.spans.partition_point(|c| c.after.end < r.start);
        let hi = self.spans.partition_point(|c| c.after.start <= r.end);
        let change = if lo == hi {
            let old = if lo == 0 {
                r.start
            } else {
                let left = &self.spans[lo - 1];
                left.before.end + (r.start - left.after.end)
            };
            Change {
                before: old..old + removed,
                after: r.start..r.start + added,
            }
        } else {
            let first = &self.spans[lo];
            let last = &self.spans[hi - 1];
            let begin = first.before.start - first.after.start.saturating_sub(r.start);
            let end = last.before.end + r.end.saturating_sub(last.after.end);
            Change {
                before: begin..end,
                after: first.after.start.min(r.start)..last.after.end.max(r.end) - removed + added,
            }
        };
        if removed != added {
            for c in &mut self.spans[hi..] {
                c.after.start = c.after.start - removed + added;
                c.after.end = c.after.end - removed + added;
            }
        }
        self.spans.splice(lo..hi, [change]);
    }

    pub(super) fn preview(
        &self,
        before: &Snapshot,
        after: &Snapshot,
        budget: &mut Budget<'_>,
    ) -> Result<Vec<Change>> {
        let mut rows = Vec::new();
        let err = |e: io::Error| Error::new(1, e.to_string());
        for c in &self.spans {
            let old = c.before.end - c.before.start;
            let new = c.after.end - c.after.start;
            budget.check(1, budget.total)?;
            if old == new
                && before.slice(c.before.clone()).map_err(err)?
                    == after.slice(c.after.clone()).map_err(err)?
            {
                continue;
            }
            // Keep each byte independently visible, including pure deletions.
            let chunk = |r: &Range<u64>, n: u64, i: u64| {
                let start = r.start + n.min(i);
                start..start.saturating_add(8).min(r.end)
            };
            for i in (0..old.max(new)).step_by(8) {
                rows.push(Change {
                    before: chunk(&c.before, old, i),
                    after: chunk(&c.after, new, i),
                });
            }
        }
        Ok(rows)
    }
}

impl Outcome {
    /// Apply all approved rows in one undoable edit, preserving untouched gaps.
    pub fn apply(&self, doc: &mut Document, label: &'static str) -> io::Result<()> {
        if !self.original.same_root(doc.snapshot()) {
            return Err(io::Error::other(tr("La cible du script a changé")));
        }
        let (Some(first), Some(last)) = (self.changes.first(), self.changes.last()) else {
            return Ok(());
        };
        self.original.check_sources()?;
        let data = self.snapshot.subrange(first.after.start..last.after.end)?;
        let map = if self.moves.0.is_empty() {
            None
        } else {
            if !doc.capabilities().resize {
                return Err(io::Error::other(tr(
                    "Cette source ne peut pas changer de taille",
                )));
            }
            Some(self.moves.clone() as Arc<dyn PositionMap>)
        };
        doc.replace_mapped(first.before.start..last.before.end, data, label, map)
    }
}
