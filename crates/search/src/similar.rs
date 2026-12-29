//! Recherche approximative : même longueur, avec une part d’octets différents.
use crate::{BLOCK, Matches, Options, aligned, blocks, check, index::PAGE, scan_masked};
use hexaforge_core::{Snapshot, language::tr};
use std::{
    cell::{Cell, RefCell},
    collections::BinaryHeap,
    io,
    ops::Range,
};

/// Nombre de résultats classés. La liste par adresse reste complète.
pub const RANKED: usize = 4096;

/// Meilleurs résultats d’une recherche approximative, du plus proche au moins
/// proche, puis par adresse.
#[derive(Debug, Default)]
pub struct Ranking {
    /// Octets imposés par le motif. Les jokers complets ne comptent pas.
    pub compared: usize,
    /// Adresse et nombre d’octets différents.
    pub best: Vec<(u64, usize)>,
}
impl Ranking {
    pub fn percent(&self, errors: usize) -> f64 {
        if self.compared == 0 {
            return 100.;
        }
        (self.compared - errors) as f64 * 100. / self.compared as f64
    }
}

fn canceled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, tr("Recherche annulée"))
}

/// Un octet partiellement masqué compte comme un octet, identique ou différent.
pub fn scan_similar(
    source: &Snapshot,
    range: Range<u64>,
    values: &[u8],
    masks: &[u8],
    percent: u8,
    options: impl Into<Options>,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Matches> {
    let options = options.into();
    let width = values.len();
    check(source, &range, width, options.alignment)?;
    let checks: Vec<_> = masks
        .iter()
        .enumerate()
        .filter(|(_, m)| **m != 0)
        .map(|(i, &m)| (i, m, values[i] & m))
        .collect();
    let compared = checks.len();
    let allowed = compared * (100 - usize::from(percent.min(100))) / 100;
    if allowed == 0 {
        let mut hits = scan_masked(source, range, values, masks, options, progress)?;
        let best = (0..hits.len().min(RANKED as u64))
            .filter_map(|i| Some((hits.get(i)?, 0)))
            .collect();
        hits.ranking = Some(Ranking { compared, best });
        return Ok(hits);
    }
    let exact = compared == width && masks.iter().all(|&m| m == 255);
    let mut best = BinaryHeap::new();
    let mut page = Vec::new();
    // Un long motif rend un seul bloc coûteux : l’annulation y est aussi suivie.
    let progress = RefCell::new(progress);
    let last = Cell::new((0, 1));
    let stopped = Cell::new(false);
    let mut work = 0;
    let mut hits = blocks(
        source,
        range,
        width,
        options,
        |n, total| {
            last.set((n, total));
            !stopped.get() && (progress.borrow_mut())(n, total)
        },
        |pos, bytes, starts, left, hits| {
            let mut i = aligned(pos, options.alignment);
            let mut base = 0;
            while i < starts as u64 && !stopped.get() {
                let at = i as usize;
                let start = at + left;
                let window = &bytes[start..start + width];
                // Abandonner dès que le seuil est hors d’atteinte.
                let mut errors = 0;
                let mut seen = 0;
                if exact {
                    for (a, b) in window.iter().zip(values) {
                        seen += 1;
                        errors += usize::from(a != b);
                        if errors > allowed {
                            break;
                        }
                    }
                } else {
                    for &(k, mask, value) in &checks {
                        seen += 1;
                        errors += usize::from(window[k] & mask != value);
                        if errors > allowed {
                            break;
                        }
                    }
                }
                work += seen;
                if work > 1 << 26 {
                    work = 0;
                    let (n, total) = last.get();
                    let part = (total - n).min(BLOCK).min(i);
                    stopped.set(!(progress.borrow_mut())(n + part, total));
                }
                if errors <= allowed
                    && options.whole_word.is_none_or(|encoding| {
                        encoding.boundaries(&bytes[..start], &bytes[start + width..])
                    })
                {
                    if at - base >= PAGE {
                        hits.page(pos + base as u64, &page);
                        page.clear();
                        base = at / PAGE * PAGE;
                    }
                    page.push((at - base) as u16);
                    let found = (errors, pos + i);
                    if best.len() < RANKED {
                        best.push(found);
                    } else if let Some(mut worst) = best.peek_mut()
                        && found < *worst
                    {
                        *worst = found;
                    }
                }
                i = i.saturating_add(options.alignment);
            }
            hits.page(pos + base as u64, &page);
            page.clear();
        },
    )?;
    if stopped.get() {
        return Err(canceled());
    }
    hits.ranking = Some(Ranking {
        compared,
        best: best
            .into_sorted_vec()
            .into_iter()
            .map(|(errors, at)| (at, errors))
            .collect(),
    });
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn find(data: &[u8], values: &[u8], masks: &[u8], percent: u8, options: Options) -> Matches {
        let source = Snapshot::bytes(data.to_vec());
        scan_similar(
            &source,
            0..source.len(),
            values,
            masks,
            percent,
            options,
            |_, _| true,
        )
        .unwrap()
    }
    fn offsets(m: &Matches) -> Vec<u64> {
        (0..m.len()).map(|i| m.get(i).unwrap()).collect()
    }

    #[test]
    fn threshold_ignores_wildcards_and_ranks_by_score() {
        let masks = [255, 0, 255, 255];
        let r = find(b"ABXD__ABCD", b"A\0CD", &masks, 66, 1.into());
        assert_eq!(offsets(&r), [0, 6]);
        let ranking = r.ranking.unwrap();
        assert_eq!(
            (ranking.compared, &ranking.best[..]),
            (3, &[(6, 0), (0, 1)][..])
        );
        assert_eq!(ranking.percent(0), 100.);
        assert_eq!(
            offsets(&find(b"ABXD__ABCD", b"A\0CD", &masks, 67, 1.into())),
            [6]
        );
    }

    #[test]
    fn overlaps_alignment_and_limits_match_the_exact_search() {
        assert_eq!(
            offsets(&find(b"AAAB", b"AA", &[255; 2], 50, 1.into())),
            [0, 1, 2]
        );
        assert_eq!(
            offsets(&find(b"AAAB", b"AA", &[255; 2], 50, 2.into())),
            [0, 2]
        );
        let limit = Options {
            limit: Some(1),
            ..1.into()
        };
        let r = find(b"AAAB", b"AA", &[255; 2], 50, limit);
        assert_eq!((r.len(), r.total()), (1, 3));
    }

    #[test]
    fn a_later_better_match_survives_a_full_ranking_across_blocks() {
        let at = BLOCK as usize - 1;
        let mut data = vec![1; at + 5000];
        data[at + 1] = 2;
        let r = find(&data, &[1, 2], &[255; 2], 50, 1.into());
        assert_eq!(r.len(), at as u64 + 5000 - 2);
        let ranking = r.ranking.unwrap();
        assert_eq!(ranking.best.len(), RANKED);
        assert_eq!(ranking.best[0], (at as u64, 0));
        assert_eq!(ranking.best[1], (0, 1));
    }

    #[test]
    fn a_long_pattern_can_be_canceled_inside_one_block() {
        let source = Snapshot::bytes(vec![0; 600_000]);
        let mut calls = 0;
        let error = scan_similar(
            &source,
            0..600_000,
            &[0; 1 << 18],
            &[255; 1 << 18],
            50,
            1,
            |_, _| {
                calls += 1;
                calls < 3
            },
        )
        .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        assert_eq!(calls, 3);
    }
}
