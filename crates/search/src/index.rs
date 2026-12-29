//! An ordered index for searches that can match at every byte in a file.
//! Ranks and offsets are absolute u64 values. Within a page the distance
//! between any two starts fits in a u16.
use hexaforge_core::language::tr;
pub(super) const PAGE: usize = 1 << 16;
const WORDS: usize = PAGE / 64;
const BITMAP_BYTES: usize = WORDS * (size_of::<u64>() + size_of::<u16>());

#[derive(Debug)]
enum Data {
    Stride(u64),
    List(Box<[u16]>),
    Bitmap {
        words: Box<[u64]>,
        // Number of matches before each word. The maximum is 65536 - 64.
        before: Box<[u16]>,
    },
}

#[derive(Debug)]
struct Chunk {
    first: u64,
    last: u64,
    rank: u64,
    data: Data,
}

impl Chunk {
    fn offset(&self, i: u64) -> u64 {
        let local = match &self.data {
            Data::Stride(step) => i * step,
            Data::List(offsets) => offsets[i as usize] as u64,
            Data::Bitmap { words, before } => {
                let word = before.partition_point(|&n| n as u64 <= i) - 1;
                let mut value = words[word];
                for _ in 0..i - before[word] as u64 {
                    value &= value - 1;
                }
                word as u64 * 64 + value.trailing_zeros() as u64
            }
        };
        self.first + local
    }
    fn last_rank_at(&self, offset: u64) -> u64 {
        let d = offset.min(self.last) - self.first;
        self.rank
            + match &self.data {
                Data::Stride(step) => d / step,
                Data::List(offsets) => (offsets.partition_point(|&n| n as u64 <= d) - 1) as u64,
                Data::Bitmap { words, before } => {
                    let word = (d / 64) as usize;
                    let mask = u64::MAX >> (63 - d % 64);
                    before[word] as u64 + (words[word] & mask).count_ones() as u64 - 1
                }
            }
    }
}

#[derive(Default, Debug)]
pub struct Matches {
    chunks: Vec<Chunk>,
    len: u64,
    limit: Option<u64>,
    omitted: u64,
    /// Présent après une recherche approximative.
    pub ranking: Option<crate::Ranking>,
}
impl Matches {
    /// Build an index from ordered physical offsets and a possibly larger count.
    pub fn from_offsets(offsets: &[u64], total: u64) -> std::io::Result<Self> {
        if total < offsets.len() as u64 || offsets.windows(2).any(|w| w[0] >= w[1]) {
            return Err(std::io::Error::other(tr("Liste d’adresses incohérente")));
        }
        let mut result = Self::default();
        let mut positions = Vec::new();
        let mut rest = offsets;
        while let Some(&base) = rest.first() {
            let count = rest.partition_point(|&at| at - base < PAGE as u64);
            positions.clear();
            positions.extend(rest[..count].iter().map(|&at| (at - base) as u16));
            result.page(base, &positions);
            rest = &rest[count..];
        }
        result.omitted = total - result.len;
        Ok(result)
    }

    pub(super) fn limited(limit: Option<u64>) -> Self {
        Self {
            limit,
            ..Default::default()
        }
    }
    /// Includes matches beyond the user-selected storage limit.
    pub fn total(&self) -> u64 {
        self.len + self.omitted
    }
    fn keep(&mut self, n: u64) -> u64 {
        let count = n.min(self.limit.unwrap_or(u64::MAX) - self.len);
        self.omitted += n - count;
        count
    }
    pub fn len(&self) -> u64 {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    /// Address of the zero-based match, in file order.
    pub fn get(&self, rank: u64) -> Option<u64> {
        if rank >= self.len {
            return None;
        }
        let c = &self.chunks[self.chunks.partition_point(|c| c.rank <= rank) - 1];
        Some(c.offset(rank - c.rank))
    }
    /// Rank and start of the last match beginning at or before offset.
    pub fn predecessor(&self, offset: u64) -> Option<(u64, u64)> {
        let index = self
            .chunks
            .partition_point(|c| c.first <= offset)
            .checked_sub(1)?;
        let c = &self.chunks[index];
        let rank = c.last_rank_at(offset);
        Some((rank, c.offset(rank - c.rank)))
    }
    pub(super) fn consecutive(&mut self, first: u64, count: u64) {
        if count > 0 {
            self.stride(first, 1, count);
        }
    }
    pub(super) fn stride(&mut self, first: u64, step: u64, count: u64) {
        let count = self.keep(count);
        if count == 0 {
            return;
        }
        self.store_stride(first, step, count);
    }
    fn store_stride(&mut self, first: u64, step: u64, count: u64) {
        let last = first + (count - 1) * step;
        if let Some(c) = self.chunks.last_mut()
            && matches!(c.data,Data::Stride(s) if s==step)
            && first - c.last == step
        {
            c.last = last;
        } else {
            self.chunks.push(Chunk {
                first,
                last,
                rank: self.len,
                data: Data::Stride(step),
            });
        }
        self.len += count;
    }
    pub(super) fn page(&mut self, base: u64, positions: &[u16]) {
        let positions = &positions[..self.keep(positions.len() as u64) as usize];
        let Some(&start) = positions.first() else {
            return;
        };
        let first = base + start as u64;
        let last = base + *positions.last().unwrap() as u64;
        let step = positions.get(1).map_or(1, |&v| v - start);
        if positions.windows(2).all(|w| w[1] - w[0] == step) {
            self.store_stride(first, step as u64, positions.len() as u64);
            return;
        }
        let data = if size_of_val(positions) <= BITMAP_BYTES {
            Data::List(positions.iter().map(|&n| n - start).collect())
        } else {
            let mut words = vec![0u64; WORDS].into_boxed_slice();
            for &n in positions {
                let d = (n - start) as usize;
                words[d / 64] |= 1 << (d % 64);
            }
            let mut count = 0;
            let before = words
                .iter()
                .map(|v| {
                    let previous = count;
                    count += v.count_ones();
                    previous as u16
                })
                .collect();
            Data::Bitmap { words, before }
        };
        self.chunks.push(Chunk {
            first,
            last,
            rank: self.len,
            data,
        });
        self.len += positions.len() as u64;
    }
}

impl Matches {
    /// Greedy non-overlap in traversal order. Reverse traversal indexes
    /// distances from the last hit to keep rank/select monotonically sorted.
    pub(super) fn disjoint(
        &self,
        width: u64,
        backwards: bool,
        choice: &crate::Selection,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> std::io::Result<(Self, u64)> {
        use std::io;
        if width == 0 || self.is_empty() || self.len() != self.total() {
            return Err(io::Error::other(tr(
                "Une liste complète de résultats est nécessaire",
            )));
        }
        let last = self.get(self.len() - 1).unwrap();
        last.checked_add(width)
            .ok_or_else(|| io::Error::other(tr("Plage hors limites")))?;
        let mut selected = Self::default();
        let mut next = 0u64;
        let mut page = Vec::new();
        let mut done = 0;
        for i in 0..self.chunks.len() {
            if !progress(done, self.len()) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Remplacement annulé"),
                ));
            }
            let n = if backwards {
                self.chunks.len() - 1 - i
            } else {
                i
            };
            let c = &self.chunks[n];
            let end = self
                .chunks
                .get(n + 1)
                .map_or(self.len(), |following| following.rank);
            let count = end - c.rank;
            done += count;
            let base = if backwards { last - c.last } else { c.first };
            if let Data::Stride(step) = c.data {
                choice.runs(c.rank..end, backwards, |run| {
                    let skip = next.saturating_sub(base).div_ceil(step).max(run.start);
                    if skip >= run.end {
                        return;
                    }
                    let first = base + skip * step;
                    let stride = width.div_ceil(step);
                    let take = (run.end - skip).div_ceil(stride);
                    let delta = if take > 1 { stride * step } else { 1 };
                    selected.stride(first, delta, take);
                    next = first + (take - 1) * delta + width;
                });
            } else {
                for j in 0..count {
                    if !choice.contains(if backwards { end - 1 - j } else { c.rank + j }) {
                        continue;
                    }
                    let p = if backwards {
                        last - c.offset(count - 1 - j)
                    } else {
                        c.offset(j)
                    };
                    if p >= next {
                        page.push((p - base) as u16);
                        next = p + width;
                    }
                }
                selected.page(base, &page);
                page.clear();
            }
        }
        if selected.is_empty() {
            return Err(io::Error::other(tr("Aucune occurrence cochée")));
        }
        Ok((selected, if backwards { last } else { 0 }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dense_and_sparse_pages_match_a_flat_index() {
        for modulus in [2, 7, 67, 283] {
            let mut index = Matches::default();
            let mut expected = Vec::new();
            for k in [0, 1, 3] {
                let base = (1 << 35) + k * PAGE as u64;
                let positions: Vec<_> = (0..=u16::MAX)
                    .filter(|i| i % modulus == 0 && i % 5 != 0)
                    .collect();
                index.page(base, &positions);
                expected.extend(positions.into_iter().map(|v| base + v as u64));
            }
            assert_eq!(index.len(), expected.len() as u64);
            for (i, &offset) in expected.iter().enumerate() {
                assert_eq!(index.get(i as u64), Some(offset));
            }
            assert_eq!(index.get(index.len()), None);
            for pos in ((1 << 35)..(1 << 35) + PAGE as u64 * 4).step_by(13) {
                let flat = expected
                    .partition_point(|&v| v <= pos)
                    .checked_sub(1)
                    .map(|i| (i as u64, expected[i]));
                assert_eq!(index.predecessor(pos), flat);
            }
        }
    }
    #[test]
    fn billions_of_equal_bytes_use_one_run() {
        let mut index = Matches::default();
        index.consecutive(0, 1 << 32);
        index.consecutive(1 << 32, 1 << 30);
        assert_eq!(index.chunks.len(), 1);
        assert_eq!(index.len(), 5 << 30);
        assert_eq!(index.get((1 << 32) + 50), Some((1 << 32) + 50));
        assert_eq!(
            index.predecessor(u64::MAX),
            Some((index.len() - 1, index.len() - 1))
        );
    }
}
