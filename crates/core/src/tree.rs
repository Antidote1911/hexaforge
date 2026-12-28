//! Persistent piece table. Only paths to edited leaves are copied. The other
//! subtrees, including the backing files, are shared with searches and history.
use crate::language::tr;
use crate::{Cell, Unavailable, storage::Disk};
use std::{io, ops::Range, sync::Arc};
mod block;

#[derive(Clone)]
enum Source {
    Block(Arc<block::Reader>),
    Absent(Unavailable),
    File(Arc<Disk>),
    Bytes(Arc<[u8]>),
    Repeat(Arc<[u8]>),
    Cached(Arc<crate::scratch::Resident>),
}

struct Node {
    len: u64,
    height: u8,
    has_gaps: bool,
    has_file: bool,
    kind: Kind,
}

enum Kind {
    Slice(Source, u64),
    Branch(Snapshot, Snapshot),
}

/// A cheap, immutable view of one logical revision. All ranges are half-open.
#[derive(Clone, Default)]
pub struct Snapshot(Option<Arc<Node>>);

impl Snapshot {
    pub(crate) fn is_block(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|node| matches!(node.kind, Kind::Slice(Source::Block(_), _)))
    }

    /// Identité de l’arbre partagé, y compris après un rechargement à révision égale.
    pub fn same_root(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        }
    }

    pub fn len(&self) -> u64 {
        self.0.as_ref().map_or(0, |n| n.len)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
    fn height(&self) -> u8 {
        self.0.as_ref().map_or(0, |n| n.height)
    }

    pub(crate) fn file(disk: Arc<Disk>, len: u64) -> Self {
        Self::leaf(Source::File(disk), 0, len)
    }

    pub fn bytes(data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self::leaf(Source::Bytes(data.into()), 0, len)
    }

    pub(crate) fn resident(data: crate::scratch::Resident) -> Self {
        let len = data.bytes.len() as u64;
        Self::leaf(Source::Cached(Arc::new(data)), 0, len)
    }

    pub fn repeated(pattern: Vec<u8>, len: u64) -> io::Result<Self> {
        if pattern.is_empty() || pattern.len() > 1 << 20 {
            return Err(io::Error::other(tr("Motif attendu de 1 octet à 1 Mio")));
        }
        Ok(Self::leaf(Source::Repeat(pattern.into()), 0, len))
    }

    /// The phase is implicit in the first bytes of the requested span.
    pub(crate) fn period(&self, start: u64, len: u64) -> Option<u32> {
        if len == 0 || start > self.len() || len > self.len() - start {
            return None;
        }
        match &self.0.as_ref()?.kind {
            Kind::Slice(Source::Repeat(seed), _) if (seed.len() as u64) < len => {
                Some(seed.len() as u32)
            }
            Kind::Branch(l, r) if start >= l.len() => r.period(start - l.len(), len),
            Kind::Branch(l, _) => l.period(start, len),
            _ => None,
        }
    }
    fn leaf(source: Source, start: u64, len: u64) -> Self {
        Self((len != 0).then(|| {
            Arc::new(Node {
                len,
                height: 1,
                has_gaps: matches!(source, Source::Absent(_)),
                has_file: matches!(source, Source::File(_)),
                kind: Kind::Slice(source, start),
            })
        }))
    }

    fn children(&self) -> (&Self, &Self) {
        match &self.0.as_ref().unwrap().kind {
            Kind::Branch(l, r) => (l, r),
            _ => unreachable!("a tree of height >= 2 is a branch"),
        }
    }

    fn branch(l: &Self, r: &Self) -> Self {
        debug_assert!(!l.is_empty() && !r.is_empty());
        debug_assert!(l.height().abs_diff(r.height()) <= 1);
        Self(Some(Arc::new(Node {
            len: l.len() + r.len(),
            height: 1 + l.height().max(r.height()),
            has_gaps: l.has_gaps() || r.has_gaps(),
            has_file: l.has_file() || r.has_file(),
            kind: Kind::Branch(l.clone(), r.clone()),
        })))
    }

    // One subtree has grown by at most one level after a recursive join.
    fn balance(l: &Self, r: &Self) -> Self {
        if l.height() > r.height() + 1 {
            let (a, b) = l.children();
            if a.height() >= b.height() {
                Self::branch(a, &Self::branch(b, r))
            } else {
                let (x, y) = b.children();
                Self::branch(&Self::branch(a, x), &Self::branch(y, r))
            }
        } else if r.height() > l.height() + 1 {
            let (a, b) = r.children();
            if b.height() >= a.height() {
                Self::branch(&Self::branch(l, a), b)
            } else {
                let (x, y) = a.children();
                Self::branch(&Self::branch(l, x), &Self::branch(y, b))
            }
        } else {
            Self::branch(l, r)
        }
    }

    fn join(l: &Self, r: &Self) -> Self {
        if l.is_empty() {
            return r.clone();
        }
        if r.is_empty() {
            return l.clone();
        }
        if l.height() > r.height() + 1 {
            let (a, b) = l.children();
            Self::balance(a, &Self::join(b, r))
        } else if r.height() > l.height() + 1 {
            let (a, b) = r.children();
            Self::balance(&Self::join(l, a), b)
        } else {
            Self::branch(l, r)
        }
    }

    fn split(&self, pos: u64) -> (Self, Self) {
        if pos == 0 {
            return (Self::default(), self.clone());
        }
        if pos == self.len() {
            return (self.clone(), Self::default());
        }
        match &self.0.as_ref().unwrap().kind {
            Kind::Slice(src, start) => (
                Self::leaf(src.clone(), *start, pos),
                Self::leaf(src.clone(), start + pos, self.len() - pos),
            ),
            Kind::Branch(l, r) if pos < l.len() => {
                let (prefix, tail) = l.split(pos);
                (prefix, Self::join(&tail, r))
            }
            Kind::Branch(l, r) => {
                let (head, suffix) = r.split(pos - l.len());
                (Self::join(l, &head), suffix)
            }
        }
    }

    /// Return a new snapshot that shares the unmodified pieces. This operation
    /// leaves the original and the document's history untouched.
    pub fn replace(&self, range: Range<u64>, insert: Self) -> io::Result<Self> {
        if range.start > range.end
            || range.end > self.len()
            || (self.len() - (range.end - range.start))
                .checked_add(insert.len())
                .is_none()
        {
            return Err(io::Error::other(tr("Plage d’édition invalide")));
        }
        let (left, tail) = self.split(range.start);
        let (_, right) = tail.split(range.end - range.start);
        Ok(Self::join(&Self::join(&left, &insert), &right))
    }

    fn has_file(&self) -> bool {
        self.0.as_ref().is_some_and(|node| node.has_file)
    }

    /// Verify each file backing a delayed copy before using its bytes.
    pub fn check_sources(&self) -> io::Result<()> {
        use std::collections::HashSet;
        fn check(
            node: &Snapshot,
            disks: &mut HashSet<*const Disk>,
            visited: &mut HashSet<*const Node>,
        ) -> io::Result<()> {
            let Some(inner) = node.0.as_ref() else {
                return Ok(());
            };
            if !inner.has_file
                || (Arc::strong_count(inner) > 1 && !visited.insert(Arc::as_ptr(inner)))
            {
                return Ok(());
            }
            match &inner.kind {
                Kind::Slice(Source::File(disk), _) if disks.insert(Arc::as_ptr(disk)) => {
                    disk.check()
                }
                Kind::Branch(a, b) => {
                    check(a, disks, visited)?;
                    check(b, disks, visited)
                }
                _ => Ok(()),
            }
        }
        check(self, &mut HashSet::new(), &mut HashSet::new())
    }

    pub fn read(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.read_inner(offset, buf, false)
    }

    /// Sparse probes avoid replacing the editor's hot pages with unrelated samples.
    pub fn read_sample(&self, offset: u64, buf: &mut [u8]) -> io::Result<()> {
        self.read_inner(offset, buf, true)
    }

    fn read_inner(&self, offset: u64, buf: &mut [u8], sample: bool) -> io::Result<()> {
        if offset > self.len() || buf.len() as u64 > self.len() - offset {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                tr("Lecture hors du document"),
            ));
        }
        if buf.is_empty() {
            return Ok(());
        }
        match &self.0.as_ref().unwrap().kind {
            Kind::Slice(src, start) => {
                let pos = start + offset;
                match src {
                    Source::Block(reader) => reader.read(pos, buf)?,
                    Source::Absent(reason) => return Err(reason.error()),
                    Source::Bytes(data) => buf.copy_from_slice(&data[pos as usize..][..buf.len()]),
                    Source::File(disk) if sample => disk.read_sample(pos, buf)?,
                    Source::File(disk) => disk.read(pos, buf)?,
                    Source::Cached(data) => {
                        buf.copy_from_slice(&data.bytes[pos as usize..][..buf.len()])
                    }
                    Source::Repeat(seed) => {
                        if seed.len() == 1 {
                            buf.fill(seed[0]);
                            return Ok(());
                        }
                        let phase = (pos % seed.len() as u64) as usize;
                        let mut n = buf.len().min(seed.len());
                        let a = n.min(seed.len() - phase);
                        buf[..a].copy_from_slice(&seed[phase..phase + a]);
                        buf[a..n].copy_from_slice(&seed[..n - a]);
                        while n < buf.len() {
                            let extra = n.min(buf.len() - n);
                            buf.copy_within(0..extra, n);
                            n += extra;
                        }
                    }
                }
            }
            Kind::Branch(l, r) => {
                let n = l.len().saturating_sub(offset).min(buf.len() as u64) as usize;
                if n != 0 {
                    l.read_inner(offset, &mut buf[..n], sample)?;
                }
                if n < buf.len() {
                    r.read_inner(offset.saturating_sub(l.len()), &mut buf[n..], sample)?;
                }
            }
        }
        Ok(())
    }

    pub fn concat(&self, other: &Self) -> io::Result<Self> {
        self.len()
            .checked_add(other.len())
            .ok_or_else(|| io::Error::other(tr("Taille du document hors limites")))?;
        Ok(Self::join(self, other))
    }
    pub fn subrange(&self, range: Range<u64>) -> io::Result<Self> {
        if range.start > range.end || range.end > self.len() {
            return Err(io::Error::other(tr("Plage d’export invalide")));
        }
        let (_, tail) = self.split(range.start);
        Ok(tail.split(range.end - range.start).0)
    }

    pub fn slice(&self, range: Range<u64>) -> io::Result<Vec<u8>> {
        if range.start > range.end || range.end > self.len() {
            return Err(io::Error::other(tr("Plage de lecture invalide")));
        }
        let len = usize::try_from(range.end - range.start).map_err(io::Error::other)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(len).map_err(io::Error::other)?;
        bytes.resize(len, 0);
        self.read(range.start, &mut bytes)?;
        Ok(bytes)
    }
}

impl Snapshot {
    /// A sparse address space. Gaps have a logical length and no stored bytes.
    pub fn from_regions(mut regions: Vec<(u64, Vec<u8>)>) -> io::Result<Self> {
        regions.sort_by_key(|r| r.0);
        let mut tree = Self::default();
        for (start, bytes) in regions {
            if bytes.is_empty() {
                continue;
            }
            if start < tree.len() || start.checked_add(bytes.len() as u64).is_none() {
                return Err(io::Error::other(tr(
                    "Régions superposées ou adresse hors limites",
                )));
            }
            if start != tree.len() {
                tree = Self::join(
                    &tree,
                    &Self::unavailable(Unavailable::Gap, start - tree.len()),
                );
            }
            tree = Self::join(&tree, &Self::bytes(bytes));
        }
        Ok(tree)
    }
    pub fn unavailable(reason: Unavailable, len: u64) -> Self {
        Self::leaf(Source::Absent(reason), 0, len)
    }

    /// Visible window only. Strict reads and exports still fail on unavailable data.
    pub fn inspect(&self, range: Range<u64>) -> io::Result<Vec<Cell>> {
        let n = range
            .end
            .checked_sub(range.start)
            .filter(|_| range.end <= self.len())
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| io::Error::other(tr("Fenêtre hors limites")))?;
        let mut out = Vec::new();
        out.try_reserve_exact(n).map_err(io::Error::other)?;
        let mut buf = vec![0; n.min(65536)];
        self.inspect_into(range.start, n, &mut out, &mut buf);
        Ok(out)
    }
    fn inspect_into(&self, offset: u64, len: usize, out: &mut Vec<Cell>, buf: &mut [u8]) {
        if len == 0 {
            return;
        }
        match &self.0.as_ref().unwrap().kind {
            Kind::Branch(l, r) => {
                let left = l.len().saturating_sub(offset).min(len as u64) as usize;
                l.inspect_into(offset, left, out, buf);
                r.inspect_into(offset.saturating_sub(l.len()), len - left, out, buf);
            }
            Kind::Slice(Source::Absent(reason), _) => {
                out.resize(out.len() + len, Cell::Unavailable(*reason))
            }
            Kind::Slice(src, start) => {
                let mut done = 0;
                while done < len {
                    let n = (len - done).min(buf.len());
                    let at = offset + done as u64;
                    match self.read(at, &mut buf[..n]) {
                        Ok(()) => out.extend(buf[..n].iter().copied().map(Cell::Byte)),
                        Err(_) => {
                            if let Source::File(disk) = src {
                                disk.inspect(start + at, &mut buf[..n], out);
                            } else if let Source::Block(reader) = src {
                                reader.inspect(start + at, &mut buf[..n], out);
                            } else {
                                out.resize(
                                    out.len() + n,
                                    Cell::Unavailable(Unavailable::ReadError),
                                );
                            }
                        }
                    }
                    done += n;
                }
            }
        }
    }
    pub fn has_gaps(&self) -> bool {
        self.0.as_ref().is_some_and(|n| n.has_gaps)
    }
    /// Maximal contiguous runs intersecting the requested window.
    pub fn mapped_ranges(&self, range: Range<u64>) -> io::Result<Vec<Range<u64>>> {
        if range.start > range.end || range.end > self.len() {
            return Err(io::Error::other(tr("Plage de lecture invalide")));
        }
        let mut out = Vec::new();
        self.collect_ranges(0, &range, &mut out);
        Ok(out)
    }
    fn collect_ranges(&self, base: u64, range: &Range<u64>, out: &mut Vec<Range<u64>>) {
        let clipped = base.max(range.start)..(base + self.len()).min(range.end);
        if clipped.is_empty() {
            return;
        }
        if !self.has_gaps() {
            if let Some(last) = out.last_mut()
                && last.end == clipped.start
            {
                last.end = clipped.end;
            } else {
                out.push(clipped);
            }
        } else if let Kind::Branch(left, right) = &self.0.as_ref().unwrap().kind {
            left.collect_ranges(base, range, out);
            right.collect_ranges(base + left.len(), range, out);
        }
    }

    /// Stop at the first unreadable address, including when a value straddles a gap.
    pub fn preview(&self, start: u64, limit: u64) -> io::Result<Vec<u8>> {
        let end = start.saturating_add(limit).min(self.len());
        if !self.has_gaps() {
            return self.slice(start..end);
        }
        match self.mapped_ranges(start..end)?.first() {
            Some(r) if r.start == start => self.slice(r.clone()),
            _ => Ok(vec![]),
        }
    }
    pub fn window(&self, range: Range<u64>) -> io::Result<Vec<Option<u8>>> {
        if !self.has_gaps() {
            return Ok(self.slice(range)?.into_iter().map(Some).collect());
        }
        let runs = self.mapped_ranges(range.clone())?;
        let n = usize::try_from(range.end - range.start).map_err(io::Error::other)?;
        let mut values = Vec::new();
        values.try_reserve_exact(n).map_err(io::Error::other)?;
        values.resize(n, None);
        for r in runs {
            let i = (r.start - range.start) as usize;
            for (dst, byte) in values[i..].iter_mut().zip(self.slice(r)?) {
                *dst = Some(byte);
            }
        }
        Ok(values)
    }
}
