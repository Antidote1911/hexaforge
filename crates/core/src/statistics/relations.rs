//! Sampled byte relationships. The file is never flattened, including across unmapped runs.
use crate::Snapshot;
use crate::language::tr;
use std::{io, ops::Range};

#[derive(Default, Clone, Copy)]
pub struct Cell {
    pub count: u64,
    pub first: u64,
}
impl Cell {
    fn record(&mut self, offset: u64) {
        if self.count == 0 {
            self.first = offset;
        }
        self.count += 1;
    }
}

pub struct Relations {
    pub pairs: Vec<Cell>,
    pub layers: Vec<Cell>,
    pub total: u64,
    pub sampled: u64,
    pub pair_count: u64,
}
fn fraction(part: u64, size: u64, count: u64) -> u64 {
    (part as u128 * size as u128 / count as u128) as u64
}
impl Relations {
    /// Count all mapped positions with limit 0, or spread a bounded set of windows
    /// over the mapped positions. Each sampled byte uses its real successor, if any.
    pub fn read(
        source: &Snapshot,
        range: Range<u64>,
        limit: u64,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let runs = source.mapped_ranges(range)?;
        let total: u64 = runs.iter().map(|r| r.end - r.start).sum();
        if total == 0 {
            return Err(io::Error::other(tr("Aucun octet lisible à analyser")));
        }
        let sampled = if limit == 0 { total } else { limit.min(total) };
        let windows = if sampled == total {
            1
        } else {
            sampled.div_ceil(256).min(4096)
        };
        let mut result = Self {
            pairs: vec![Cell::default(); 65536],
            layers: vec![Cell::default(); 65536],
            total,
            sampled,
            pair_count: 0,
        };
        let mut region = 0;
        let mut base = 0;
        let mut done = 0;
        let mut buf = vec![0; sampled.min(1 << 20) as usize + 1];
        for i in 0..windows {
            let gap = if windows == 1 {
                (total - sampled) / 2
            } else {
                fraction(i, total - sampled, windows - 1)
            };
            let mut index = done + gap;
            let until = fraction(i + 1, sampled, windows);
            while done < until {
                if !progress(done, sampled) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Analyse des paires annulée"),
                    ));
                }
                while index - base >= runs[region].end - runs[region].start {
                    base += runs[region].end - runs[region].start;
                    region += 1;
                }
                let run = &runs[region];
                let at = run.start + (index - base);
                let n = (until - done).min(run.end - at).min(1 << 20);
                let len = n as usize + usize::from(at + n < run.end);
                source.read(at, &mut buf[..len])?;
                for j in 0..n as usize {
                    let x = buf[j] as usize;
                    let row = fraction(index + j as u64, 256, total) as usize;
                    let offset = at + j as u64;
                    result.layers[row * 256 + x].record(offset);
                    if j + 1 < len {
                        let y = buf[j + 1] as usize;
                        result.pairs[y * 256 + x].record(offset);
                        result.pair_count += 1;
                    }
                }
                done += n;
                index += n;
            }
        }
        Ok(result)
    }
}
