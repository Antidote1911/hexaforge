//! Non-overlapping replacement plans are indexed in the original revision.
//! No output is published until the complete replacement has been prepared.
use crate::Matches;
use hexaforge_core::language::tr;
use hexaforge_core::{PositionMap, Snapshot, scratch::Cache};
use std::{io, ops::Range, path::Path};

pub struct Substitutions {
    positions: Matches,
    mirror: u64,
    pub before: u64,
    pub after: u64,
    pub backwards: bool,
    span: Range<u64>,
    output_len: u64,
}
impl Substitutions {
    pub fn plan(
        hits: &Matches,
        before: u64,
        after: u64,
        len: u64,
        backwards: bool,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        Self::selected(
            hits,
            before,
            after,
            len,
            backwards,
            &crate::Selection::default(),
            progress,
        )
    }
    pub fn selected(
        hits: &Matches,
        before: u64,
        after: u64,
        len: u64,
        backwards: bool,
        choice: &crate::Selection,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let (positions, mirror) = hits.disjoint(before, backwards, choice, progress)?;
        let mut plan = Self {
            positions,
            mirror,
            before,
            after,
            backwards,
            span: 0..0,
            output_len: 0,
        };
        let first = plan.original(0);
        let end = plan.original(plan.count() - 1) + before;
        if end > len {
            return Err(io::Error::other(tr("Résultat hors du document")));
        }
        plan.span = first..end;
        let removed = plan.count() * before;
        let output = plan
            .count()
            .checked_mul(after)
            .and_then(|n| (len - removed).checked_add(n))
            .ok_or_else(|| io::Error::other(tr("Taille finale hors limites")))?;
        plan.output_len = output - (len - (end - first));
        Ok(plan)
    }
    pub fn count(&self) -> u64 {
        self.positions.len()
    }
    pub fn range(&self) -> Range<u64> {
        self.span.clone()
    }
    fn original(&self, i: u64) -> u64 {
        if self.backwards {
            self.mirror - self.positions.get(self.count() - 1 - i).unwrap()
        } else {
            self.positions.get(i).unwrap()
        }
    }
    fn pair(&self, i: u64) -> (u64, u64) {
        let pos = self.original(i);
        (pos, pos - i * self.before + i * self.after)
    }
    pub fn offsets(&self, i: u64) -> Option<(u64, u64)> {
        (i < self.count()).then(|| self.pair(i))
    }
    pub fn prepare(
        &self,
        source: &Snapshot,
        value: Vec<u8>,
        cache: &Cache,
        limit: u64,
        dir: Option<&Path>,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Snapshot> {
        if self.span.end > source.len() || value.len() as u64 != self.after {
            return Err(io::Error::other(tr(
                "Substitution incompatible avec le document",
            )));
        }
        let mut check = |n| {
            if progress(n, self.count()) {
                Ok(())
            } else {
                Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Remplacement annulé"),
                ))
            }
        };
        check(0)?;
        if self.output_len == 0 {
            return Ok(Snapshot::default());
        }
        if self.span.end - self.span.start == self.count() * self.before && value.len() <= 1 << 20 {
            return Snapshot::repeated(value, self.output_len);
        }
        let mut from = self.span.start;
        if self.count() <= 8192 {
            let item = Snapshot::bytes(value);
            let mut out = Snapshot::default();
            for i in 0..self.count() {
                if i % 256 == 0 {
                    check(i)?;
                }
                let pos = self.original(i);
                out = out.concat(&source.subrange(from..pos)?)?.concat(&item)?;
                from = pos + self.before;
            }
            check(self.count())?;
            return Ok(out);
        }
        cache.generate(self.output_len, limit, dir, |out| {
            let mut buf = vec![0; 1 << 20];
            let mut buffer = 0..0;
            let mut until_check = 0;
            for i in 0..self.count() {
                let pos = self.original(i);
                if i % 4096 == 0 || until_check >= 1 << 20 {
                    check(i)?;
                    until_check = 0;
                }
                while from < pos {
                    if !buffer.contains(&from) {
                        check(i)?;
                        let n = (self.span.end - from).min(buf.len() as u64);
                        source.read(from, &mut buf[..n as usize])?;
                        buffer = from..from + n;
                    }
                    let to = pos.min(buffer.end);
                    out.write_all(
                        &buf[(from - buffer.start) as usize..(to - buffer.start) as usize],
                    )?;
                    from = to;
                }
                out.write_all(&value)?;
                until_check += self.after;
                from = pos + self.before;
            }
            check(self.count())
        })
    }
}
impl PositionMap for Substitutions {
    fn translate(&self, offset: u64, reverse: bool) -> u64 {
        let at = |i| {
            let (a, b) = self.pair(i);
            if reverse { (b, a) } else { (a, b) }
        };
        let mut lo = 0;
        let mut hi = self.count();
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if at(mid).0 <= offset {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        if lo == 0 {
            return offset;
        }
        let (from, to) = at(lo - 1);
        let (old, new) = if reverse {
            (self.after, self.before)
        } else {
            (self.before, self.after)
        };
        let d = offset - from;
        if d < old {
            to + d.min(new.saturating_sub(1))
        } else {
            to.saturating_add(d - old).saturating_add(new)
        }
    }
}
