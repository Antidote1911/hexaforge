//! Streaming frequency and entropy analysis of one immutable range.
pub mod histogram;
pub mod profile;
pub mod relations;
use crate::Snapshot;
use crate::language::tr;
use histogram::{Histogram, Settings};
use profile::Profile;
use std::{io, ops::Range};

pub struct Statistics {
    pub range: Range<u64>,
    pub total: u64,
    pub counts: [u64; 256],
    pub first: [Option<u64>; 256],
    pub entropy: f64,
    pub block_size: u64,
    pub blocks: Vec<Sample>,
    pub histogram: Option<Histogram>,
    pub profile: Profile,
}
pub struct Sample {
    pub range: Range<u64>,
    pub entropy: f64,
    pub zeroes: u64,
    pub printable: u64,
}
fn entropy(counts: &[u64; 256], total: u64) -> f64 {
    let mut h = 0.;
    for count in counts.iter().copied().filter(|n| *n != 0) {
        let p = count as f64 / total as f64;
        h -= p * p.log2();
    }
    h.clamp(0., 8.)
}

impl Statistics {
    pub fn read(
        source: &Snapshot,
        range: Range<u64>,
        requested: u64,
        max_blocks: u64,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        Self::read_with(
            source,
            range,
            requested,
            max_blocks,
            Settings::default(),
            progress,
        )
    }

    pub fn read_with(
        source: &Snapshot,
        range: Range<u64>,
        requested: u64,
        max_blocks: u64,
        settings: Settings,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let mut histogram = if settings == Settings::default() {
            None
        } else {
            Some(Histogram::new(settings)?)
        };
        let runs = source.mapped_ranges(range.clone())?;
        let total: u64 = runs.iter().map(|r| r.end - r.start).sum();
        if total == 0 {
            return Err(io::Error::other(tr("Aucun octet lisible à analyser")));
        }
        if !(1..=262144).contains(&max_blocks) || runs.len() as u64 > max_blocks {
            return Err(io::Error::other(tr(
                "Limite de blocs incompatible avec les régions de la source",
            )));
        }
        // Each separate region can contribute one short tail. No sample
        // ever includes artificial zeroes from an unmapped interval.
        let min = total.div_ceil(max_blocks - runs.len() as u64 + 1);
        let block_size = if requested == 0 {
            total
                .div_ceil(512)
                .checked_next_power_of_two()
                .unwrap_or(u64::MAX)
                .max(64)
                .max(min)
        } else {
            requested.max(min)
        };
        let mut counts = [0u64; 256];
        let mut first = [None; 256];
        let mut blocks = Vec::new();
        let mut buf = vec![0; total.min(1 << 20) as usize];
        let mut done = 0;
        for r in runs {
            let mut from = r.start;
            let mut block_start = from;
            let mut local = [0u64; 256];
            while from < r.end {
                if !progress(done, total) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Analyse annulée"),
                    ));
                }
                let n = (r.end - from).min(buf.len() as u64) as usize;
                source.read(from, &mut buf[..n])?;
                // Full chunks are multiples of every supported value width.
                if let Some(histogram) = &mut histogram {
                    histogram.feed(from, &buf[..n]);
                }
                let mut i = 0;
                while i < n {
                    let left = block_size - (from - block_start);
                    let amount = left.min((n - i) as u64) as usize;
                    let bytes = &buf[i..i + amount];
                    if amount >= 128 && bytes.iter().all(|b| *b == bytes[0]) {
                        let k = bytes[0] as usize;
                        first[k].get_or_insert(from);
                        local[k] += amount as u64;
                    } else {
                        for (j, &b) in bytes.iter().enumerate() {
                            let k = b as usize;
                            first[k].get_or_insert(from + j as u64);
                            local[k] += 1;
                        }
                    }
                    i += amount;
                    from += amount as u64;
                    done += amount as u64;
                    if from == r.end || from - block_start == block_size {
                        if blocks.len() % 256 == 0 && !progress(done, total) {
                            return Err(io::Error::new(
                                io::ErrorKind::Interrupted,
                                tr("Analyse annulée"),
                            ));
                        }
                        let h = entropy(&local, from - block_start);
                        blocks.push(Sample {
                            range: block_start..from,
                            entropy: h,
                            zeroes: local[0],
                            printable: local[32..=126].iter().sum(),
                        });
                        for (total, part) in counts.iter_mut().zip(local.iter()) {
                            *total += part;
                        }
                        local.fill(0);
                        block_start = from;
                    }
                }
            }
        }
        Ok(Self {
            range,
            total,
            counts,
            first,
            entropy: entropy(&counts, total),
            block_size,
            profile: Profile::new(&counts, &blocks),
            blocks,
            histogram,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn yes(_: u64, _: u64) -> bool {
        true
    }
    #[test]
    fn exact_frequencies_and_entropy_across_buffer_edges() -> io::Result<()> {
        let mut data = vec![0; 1 << 20];
        data.extend(0..=255);
        data.push(50);
        let source = Snapshot::bytes(data);
        let stats = Statistics::read(&source, 0..source.len(), 1 << 20, 16, yes)?;
        assert_eq!(stats.blocks.len(), 2);
        assert_eq!(stats.blocks[0].entropy, 0.);
        assert_eq!(stats.first[255], Some((1 << 20) + 255));
        assert_eq!(stats.counts[50], 2);
        let tail = Statistics::read(&source, 1 << 20..(1 << 20) + 256, 128, 2, yes)?;
        assert_eq!(tail.entropy, 8.);
        assert_eq!(tail.blocks[0].entropy, 7.);
        assert_eq!(tail.blocks[0].printable, 95);
        let odd = Statistics::read(&source, 1..source.len(), 130001, 50, yes)?;
        assert_eq!(odd.counts[0], 1 << 20);
        assert_eq!(odd.blocks.last().unwrap().range.end, source.len());
        assert_eq!(odd.blocks.iter().map(|b| b.zeroes).sum::<u64>(), 1 << 20);
        assert!(Statistics::read(&source, 0..source.len(), 3, 1024, |_, _| false).is_err());
        Ok(())
    }
    #[test]
    fn mapped_spans_above_fifty_three_bits_keep_exact_offsets_and_skip_holes() -> io::Result<()> {
        let base = 1u64 << 54;
        let s = Snapshot::from_regions(vec![(3, vec![0; 34]), (base, vec![0xff; 34])])?;
        let stats = Statistics::read(&s, 0..s.len(), 4, 3, yes)?;
        assert_eq!(stats.total, 68);
        assert_eq!(stats.entropy, 1.);
        assert_eq!(stats.first[255], Some(base));
        assert!(stats.blocks.len() <= 3);
        assert!(stats.blocks.iter().all(|s| s.entropy == 0.));
        assert!(Statistics::read(&s, 37..base, 0, 20, yes).is_err());
        assert!(Statistics::read(&s, 0..s.len(), 0, 1, yes).is_err());
        Ok(())
    }
}
