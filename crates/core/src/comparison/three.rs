//! Comparaison de trois versions aux mêmes adresses, sans réalignement.
use crate::Snapshot;
use crate::language::tr;
use std::{io, ops::Range};

pub const PAIRS: [(usize, usize); 3] = [(0, 1), (0, 2), (1, 2)];
/// Nombre de plages conservées dans chaque liste. Les totaux restent exacts.
pub const MAX_RUNS: usize = 100_000;
const BLOCK: u64 = 1 << 20;
const PAGE: usize = 4096;

/// Versions qui s’écartent des deux autres. Sans majorité, toutes sont marquées.
/// Une adresse absente de deux versions y compte comme identique.
pub fn outliers(values: [Option<u8>; 3]) -> [bool; 3] {
    majority(PAIRS.map(|(a, b)| values[a] == values[b]))
}
fn majority(same: [bool; 3]) -> [bool; 3] {
    match same {
        [true, true, true] => [false; 3],
        [true, _, _] => [false, false, true],
        [_, true, _] => [false, true, false],
        [_, _, true] => [true, false, false],
        _ => [true; 3],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<u64>,
    /// Versions marquées à au moins une adresse de la plage.
    pub outliers: [bool; 3],
}

#[derive(Default, Debug)]
pub struct Report {
    pub lengths: [u64; 3],
    /// Octets identiques pour A/B, A/C et B/C.
    pub equal: [u64; 3],
    pub different: u64,
    pub runs: Vec<Run>,
    pub run_total: u64,
    /// Plages identiques et présentes dans les trois versions.
    pub common: Vec<Range<u64>>,
    pub common_total: u64,
}
impl Report {
    pub fn len(&self) -> u64 {
        self.lengths.into_iter().max().unwrap_or(0)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    /// Part d’octets identiques, rapportée au plus grand document de la paire.
    pub fn similarity(&self, pair: usize) -> f64 {
        let (a, b) = PAIRS[pair];
        match self.lengths[a].max(self.lengths[b]) {
            0 => 100.,
            len => self.equal[pair] as f64 * 100. / len as f64,
        }
    }
}

struct Builder {
    out: Report,
    minimum: u64,
    run: Option<Run>,
    common: Option<Range<u64>>,
}
impl Builder {
    fn add(&mut self, at: u64, n: u64, marked: [bool; 3], everywhere: bool) {
        let end = at + n;
        if marked != [false; 3] {
            self.close_common();
            self.out.different += n;
            let run = self.run.get_or_insert(Run {
                range: at..at,
                outliers: [false; 3],
            });
            run.range.end = end;
            for (old, new) in run.outliers.iter_mut().zip(marked) {
                *old |= new;
            }
        } else {
            self.close_run();
            if everywhere {
                self.common.get_or_insert(at..at).end = end;
            } else {
                self.close_common();
            }
        }
    }
    fn close_run(&mut self) {
        if let Some(run) = self.run.take() {
            self.out.run_total += 1;
            if self.out.runs.len() < MAX_RUNS {
                self.out.runs.push(run);
            }
        }
    }
    fn close_common(&mut self) {
        if let Some(range) = self.common.take()
            && range.end - range.start >= self.minimum
        {
            self.out.common_total += 1;
            if self.out.common.len() < MAX_RUNS {
                self.out.common.push(range);
            }
        }
    }
}

/// `minimum` est la longueur minimale d’un bloc commun.
pub fn compare(
    sources: [&Snapshot; 3],
    minimum: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Report> {
    let mut b = Builder {
        out: Report {
            lengths: sources.map(Snapshot::len),
            ..Default::default()
        },
        minimum: minimum.max(1),
        run: None,
        common: None,
    };
    let len = b.out.len();
    let mut mapped = Vec::new();
    for s in sources {
        mapped.push(s.mapped_ranges(0..s.len())?);
    }
    // Entre deux bornes, chaque version est entièrement présente ou absente.
    let mut bounds = vec![0, len];
    bounds.extend(mapped.iter().flatten().flat_map(|r| [r.start, r.end]));
    bounds.sort_unstable();
    bounds.dedup();
    let mut buffers = [vec![], vec![], vec![]];
    for pair in bounds.windows(2) {
        let present: [bool; 3] = std::array::from_fn(|k| {
            let i = mapped[k].partition_point(|r| r.end <= pair[0]);
            mapped[k].get(i).is_some_and(|r| r.start <= pair[0])
        });
        let mut pos = pair[0];
        // Une seule version présente, ou aucune : rien à lire.
        if present.iter().filter(|&&p| p).count() < 2 {
            let marked = majority(PAIRS.map(|(x, y)| present[x] == present[y]));
            b.add(pos, pair[1] - pos, marked, false);
            continue;
        }
        while pos < pair[1] {
            if !progress(pos, len) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Comparaison interrompue"),
                ));
            }
            let n = (pair[1] - pos).min(BLOCK) as usize;
            for k in 0..3 {
                if present[k] {
                    buffers[k].resize(n, 0);
                    sources[k].read(pos, &mut buffers[k])?;
                }
            }
            for from in (0..n).step_by(PAGE) {
                let to = n.min(from + PAGE);
                page(&mut b, &buffers, present, pos, from..to);
            }
            pos += n as u64;
        }
    }
    b.close_run();
    b.close_common();
    Ok(b.out)
}

fn page(b: &mut Builder, data: &[Vec<u8>; 3], present: [bool; 3], pos: u64, r: Range<usize>) {
    let everywhere = present == [true; 3];
    let both = PAIRS.map(|(x, y)| present[x] && present[y]);
    let same: [bool; 3] = std::array::from_fn(|p| {
        both[p] && data[PAIRS[p].0][r.clone()] == data[PAIRS[p].1][r.clone()]
    });
    let len = (r.end - r.start) as u64;
    if (0..3).all(|p| same[p] || !both[p]) {
        for (count, _) in b.out.equal.iter_mut().zip(same).filter(|(_, s)| *s) {
            *count += len;
        }
        b.add(pos + r.start as u64, len, majority(same), everywhere);
        return;
    }
    let mut start = r.start;
    let mut previous = None;
    for i in r.clone() {
        let same: [bool; 3] =
            std::array::from_fn(|p| both[p] && data[PAIRS[p].0][i] == data[PAIRS[p].1][i]);
        for (count, same) in b.out.equal.iter_mut().zip(same) {
            *count += u64::from(same);
        }
        let marked = majority(same);
        if let Some(old) = previous.filter(|&old| old != marked) {
            b.add(pos + start as u64, (i - start) as u64, old, everywhere);
            start = i;
        }
        previous = Some(marked);
    }
    if let Some(old) = previous {
        b.add(pos + start as u64, (r.end - start) as u64, old, everywhere);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(files: [&[u8]; 3], minimum: u64) -> Report {
        let files = files.map(|f| Snapshot::bytes(f.to_vec()));
        compare(files.each_ref(), minimum, &mut |_, _| true).unwrap()
    }

    #[test]
    fn marks_only_the_minority_and_counts_each_pair() {
        let r = run([&[1, 2, 3, 4], &[1, 5, 3], &[1, 6, 0, 4]], 1);
        assert_eq!(r.different, 3);
        assert_eq!(r.similarity(0), 50.);
        assert_eq!(r.similarity(1), 50.);
        assert_eq!(outliers([Some(2), Some(5), Some(6)]), [true; 3]);
        assert_eq!(outliers([Some(3), Some(3), Some(0)]), [false, false, true]);
        assert_eq!(outliers([Some(4), None, Some(4)]), [false, true, false]);
        assert_eq!(outliers([None, None, Some(4)]), [false, false, true]);
        assert_eq!(r.runs.len(), 1);
        assert_eq!(r.runs[0].range, 1..4);
        assert_eq!((r.common.len(), &r.common[0]), (1, &(0..1)));
    }

    #[test]
    fn common_blocks_stop_with_the_shortest_file() {
        let files: [&[u8]; 3] = [b"abc_efff", b"abc9efffg", b"abc0efff"];
        let r = run(files, 3);
        assert_eq!(r.common, [0..3, 4..8]);
        assert_eq!(run(files, 4).common, r.common[1..]);
        assert_eq!(r.runs[1].range, 8..9);
        assert_eq!(r.runs[1].outliers, [false, true, false]);
    }

    #[test]
    fn runs_cross_pages_and_blocks_like_a_byte_by_byte_comparison() {
        let n = BLOCK as usize + 3 * PAGE + 17;
        let a = vec![7; n];
        let (mut b, mut c) = (a.clone(), a[..n - PAGE].to_vec());
        b[PAGE - 2..2 * PAGE + 3].fill(1);
        c[BLOCK as usize - 1..BLOCK as usize + 1].fill(9);
        b[BLOCK as usize] = 9;
        let r = run([&a, &b, &c], 1);
        let mut different = 0;
        let mut equal = [0; 3];
        for i in 0..n {
            let v = [a.get(i), b.get(i), c.get(i)].map(Option::<&u8>::copied);
            different += u64::from(outliers(v) != [false; 3]);
            for (p, (x, y)) in PAIRS.into_iter().enumerate() {
                equal[p] += u64::from(v[x].is_some() && v[x] == v[y]);
            }
        }
        assert_eq!((r.different, r.equal), (different, equal));
        let ranges: Vec<_> = r.runs.iter().map(|r| r.range.clone()).collect();
        let (block, end) = (BLOCK, n as u64);
        assert_eq!(
            ranges,
            [
                PAGE as u64 - 2..2 * PAGE as u64 + 3,
                block - 1..block + 1,
                end - PAGE as u64..end
            ]
        );
        assert_eq!(r.runs[1].outliers, [true, false, true]);
    }

    #[test]
    fn empty_files_gaps_and_cancellation() {
        let r = run([&[], &[], &[]], 1);
        assert!(r.is_empty() && r.runs.is_empty() && r.similarity(0) == 100.);
        let gap = Snapshot::from_regions(vec![(0, vec![0]), (1 << 40, vec![1])]).unwrap();
        let small = Snapshot::bytes(vec![0, 0]);
        let r = compare([&gap, &small, &small], 1, &mut |_, _| true).unwrap();
        // Un trou n’est pas un zéro. Hors des trois versions, il ne compte pas.
        assert_eq!(r.runs[0].range, 1..2);
        assert_eq!(r.runs[1].range, 1 << 40..(1 << 40) + 1);
        assert_eq!((r.different, r.equal[1], r.common.len()), (2, 1, 1));
        assert!(compare([&small, &small, &small], 1, &mut |_, _| false).is_err());
    }
}
