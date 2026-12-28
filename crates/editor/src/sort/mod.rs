//! Tri stable. La lecture des clés et la production des octets utilisent la même révision.
mod binary;
mod lines;
mod number;
pub use binary::{Binary, KeyType};
pub use lines::{Delimited, Lines};

use crate::text::Encoding;
use hexaforge_core::language::tr;
use hexaforge_core::{Document, PositionMap, Snapshot, scratch::Cache};
use std::{
    cmp::Ordering,
    io::{self, Write},
    ops::Range,
    path::Path,
    sync::Arc,
};

const MAX_ROWS: usize = 500_000;
const MAX_KEY: usize = 4 << 20;
const MAX_KEYS: usize = 64 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    Records(Binary),
    Text(Lines),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub mode: Mode,
    pub descending: bool,
}
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;
fn check(progress: Progress<'_>, done: u64, total: u64) -> io::Result<()> {
    if progress(done, total) {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Interrupted, tr("Tri annulé")))
    }
}

enum Key {
    Int(i128),
    Float(f64),
    Bytes(Vec<u8>),
    Text(String),
    Number(Option<number::Number>),
}
impl Key {
    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Int(a), Self::Int(b)) => a.cmp(b),
            (Self::Float(a), Self::Float(b)) => a.total_cmp(b),
            (Self::Bytes(a), Self::Bytes(b)) => a.cmp(b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Number(a), Self::Number(b)) => a.cmp(b),
            _ => unreachable!("Toutes les clés ont le type choisi"),
        }
    }
    fn preview(&self) -> String {
        match self {
            Self::Int(v) => v.to_string(),
            Self::Float(v) => v.to_string(),
            Self::Bytes(b) => b
                .iter()
                .take(24)
                .map(|v| format!("{v:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            Self::Text(s) => s.chars().take(60).flat_map(char::escape_debug).collect(),
            Self::Number(n) => n
                .as_ref()
                .map_or_else(|| tr("Sans nombre").into(), number::Number::display),
        }
    }
    fn size(&self) -> usize {
        match self {
            Self::Bytes(b) => b.capacity(),
            Self::Text(s) => s.capacity(),
            Self::Number(Some(n)) => n.size(),
            _ => 0,
        }
    }
}
struct Item {
    data: Range<u64>,
    key: Key,
}
#[derive(Default)]
struct Rows {
    items: Vec<Item>,
    endings: Vec<Range<u64>>,
    key_bytes: usize,
}
impl Rows {
    fn push(&mut self, data: Range<u64>, key: Key) -> io::Result<()> {
        self.key_bytes += key.size();
        if self.key_bytes > MAX_KEYS {
            return Err(io::Error::other(tr(
                "Les clés de tri dépassent 64 Mio. Réduisez la sélection.",
            )));
        }
        self.items.push(Item { data, key });
        Ok(())
    }
}

struct Piece {
    from: Range<u64>,
    to: u64,
}
impl Piece {
    fn len(&self) -> u64 {
        self.from.end - self.from.start
    }
}
struct Order {
    scope: Range<u64>,
    end: u64,
    pieces: Vec<Piece>,
    by_source: Vec<usize>,
}
impl Order {
    fn append(&mut self, r: Range<u64>) {
        if r.is_empty() {
            return;
        }
        let at = self.end;
        self.end += r.end - r.start;
        if let Some(p) = self.pieces.last_mut()
            && p.from.end == r.start
        {
            p.from.end = r.end;
        } else {
            self.pieces.push(Piece { from: r, to: at });
        }
    }
}
impl PositionMap for Order {
    fn translate(&self, offset: u64, reverse: bool) -> u64 {
        if offset < self.scope.start {
            return offset;
        }
        if reverse {
            if offset >= self.end {
                return self.scope.end + (offset - self.end);
            }
            let i = self.pieces.partition_point(|p| p.to <= offset);
            let p = &self.pieces[i - 1];
            p.from.start + (offset - p.to)
        } else {
            if offset >= self.scope.end {
                return self.end + (offset - self.scope.end);
            }
            let i = self
                .by_source
                .partition_point(|&j| self.pieces[j].from.end <= offset);
            self.by_source.get(i).map_or(self.end, |&j| {
                let p = &self.pieces[j];
                p.to + offset.saturating_sub(p.from.start)
            })
        }
    }
}

pub struct Plan {
    source: Snapshot,
    order: Arc<Order>,
    pub total: usize,
    pub removed: usize,
    pub preview: Vec<(u64, String)>,
}
impl Plan {
    pub fn prepare(
        source: Snapshot,
        mut scope: Range<u64>,
        settings: Settings,
        progress: Progress<'_>,
    ) -> io::Result<Self> {
        if scope.is_empty()
            || scope.end > source.len()
            || source.subrange(scope.clone())?.has_gaps()
        {
            return Err(io::Error::other(tr(
                "Choisissez une plage continue non vide",
            )));
        }
        source.check_sources()?;
        let (mut rows, dedup) = match settings.mode {
            Mode::Records(records) => (records.collect(&source, scope.clone(), progress)?, false),
            Mode::Text(ref lines) => (lines.collect(&source, &mut scope, progress)?, lines.dedup),
        };
        let total = rows.endings.len().max(rows.items.len());
        check(progress, 0, 1)?;
        rows.items.sort_by(|a, b| {
            let order = a.key.compare(&b.key);
            if settings.descending {
                order.reverse()
            } else {
                order
            }
        });
        if dedup {
            rows.items.dedup_by(|a, b| a.key.compare(&b.key).is_eq());
        }
        let count = rows.items.len();
        let preview = rows
            .items
            .iter()
            .take(4)
            .map(|r| (r.data.start, r.key.preview()))
            .collect();
        let mut order = Order {
            end: scope.start,
            scope,
            pieces: Vec::new(),
            by_source: Vec::new(),
        };
        for (i, item) in rows.items.into_iter().enumerate() {
            if i % 4096 == 0 {
                check(progress, i as u64, count as u64)?
            }
            order.append(item.data);
            // Les séparateurs restent à leur rang. La dernière terminaison reste
            // celle du fichier d'origine, y compris si elle est absente.
            if let Some(ending) = if i + 1 == count {
                rows.endings.last()
            } else {
                rows.endings.get(i)
            } {
                order.append(ending.clone());
            }
        }
        order.by_source = (0..order.pieces.len()).collect();
        order
            .by_source
            .sort_unstable_by_key(|&j| order.pieces[j].from.start);
        source.check_sources()?;
        check(progress, 1, 1)?;
        Ok(Self {
            source,
            order: Arc::new(order),
            total,
            removed: total - count,
            preview,
        })
    }
    pub fn size(&self) -> u64 {
        self.order.end - self.order.scope.start
    }
    pub fn before(&self) -> u64 {
        self.order.scope.end - self.order.scope.start
    }
    pub fn changed(&self) -> bool {
        self.size() != self.before() || self.order.pieces.iter().any(|p| p.to != p.from.start)
    }
    pub fn stage(
        &self,
        cache: &Cache,
        limit: u64,
        dir: Option<&Path>,
        progress: Progress<'_>,
    ) -> io::Result<Prepared> {
        self.source.check_sources()?;
        let size = self.size();
        let block = cache.generate(size, limit, dir, |out| {
            let mut out = io::BufWriter::with_capacity(64 << 10, out);
            let mut buffer = vec![0; size.min(256 << 10) as usize];
            let mut next = 0;
            for p in &self.order.pieces {
                let mut pos = 0;
                while pos < p.len() {
                    let done = p.to - self.order.scope.start + pos;
                    if done >= next {
                        check(progress, done, size)?;
                        next = done.saturating_add(64 << 10);
                    }
                    let n = (p.len() - pos).min(buffer.len() as u64) as usize;
                    self.source.read(p.from.start + pos, &mut buffer[..n])?;
                    out.write_all(&buffer[..n])?;
                    pos += n as u64;
                }
            }
            out.flush()?;
            check(progress, size, size)
        })?;
        self.source.check_sources()?;
        Ok(Prepared {
            source: self.source.clone(),
            order: self.order.clone(),
            block,
            count: self.total - self.removed,
            removed: self.removed,
        })
    }
}
pub struct Prepared {
    source: Snapshot,
    order: Arc<Order>,
    block: Snapshot,
    pub count: usize,
    pub removed: usize,
}
impl Prepared {
    pub fn apply(self, doc: &mut Document) -> io::Result<Range<u64>> {
        if !doc.snapshot().same_root(&self.source) {
            return Err(io::Error::other(tr("Le document a changé pendant le tri")));
        }
        self.source.check_sources()?;
        let r = self.order.scope.start..self.order.end;
        doc.replace_mapped(
            self.order.scope.clone(),
            self.block,
            tr("Tri"),
            Some(self.order),
        )?;
        Ok(r)
    }
}
#[cfg(test)]
mod tests;
