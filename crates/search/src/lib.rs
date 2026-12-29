//! Literal, masked and fixed-width predicate search over immutable revisions, including overlapping matches.
pub mod catalog;
pub use hexaforge_core::ebcdic;
mod index;
mod replace;
mod selection;
mod similar;
pub use replace::Substitutions;
pub use selection::Selection;
pub use similar::{RANKED, Ranking, scan_similar};
mod word;
pub use word::Encoding;
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub alignment: u64,
    pub limit: Option<u64>,
    pub whole_word: Option<Encoding>,
}
impl From<u64> for Options {
    fn from(alignment: u64) -> Self {
        Self {
            alignment,
            limit: None,
            whole_word: None,
        }
    }
}
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
pub use index::Matches;
use index::PAGE;
use memchr::memmem::Finder;
use std::{io, ops::Range};
const BLOCK: u64 = 1 << 20;

/// Length of the smallest shift that can produce an overlapping match.
fn period(pattern: &[u8]) -> usize {
    let mut border = vec![0; pattern.len()];
    let mut n = 0;
    for i in 1..pattern.len() {
        while n != 0 && pattern[i] != pattern[n] {
            n = border[n - 1];
        }
        if pattern[i] == pattern[n] {
            n += 1;
        }
        border[i] = n;
    }
    pattern.len() - n
}

pub fn scan(
    source: &Snapshot,
    range: Range<u64>,
    needle: &[u8],
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Matches> {
    literal(source, range, needle, None, &mut progress)
}
fn literal(
    source: &Snapshot,
    range: Range<u64>,
    needle: &[u8],
    limit: Option<u64>,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Matches> {
    if needle.is_empty() || needle.len() as u64 > BLOCK {
        return Err(io::Error::other(tr(
            "Saisissez un motif de 1 octet à 1 Mio",
        )));
    }
    if range.start > range.end || range.end > source.len() {
        return Err(io::Error::other(tr("Zone de recherche invalide")));
    }
    let find = Finder::new(needle);
    let shift = period(needle);
    let mut page = Vec::new();
    blocks(
        source,
        range,
        needle.len(),
        Options { limit, ..1.into() },
        &mut progress,
        |pos, bytes, starts, _, hits| {
            // Unallocated regions of disk images often consist of identical bytes.
            // Count them directly, including runs spanning the 4 GiB boundary.
            if uniform(bytes) {
                if shift == 1 && bytes[0] == needle[0] {
                    hits.consecutive(pos, starts as u64);
                }
            } else {
                let mut i = 0;
                let mut previous = None;
                let mut base = 0;
                while i < starts {
                    // In a periodic run only the new suffix needs to be checked.
                    let continued = shift < needle.len()
                        && previous == Some(i)
                        && bytes[i + needle.len() - shift..i + needle.len()]
                            == needle[needle.len() - shift..];
                    if !continued {
                        let Some(delta) = find.find(&bytes[i..]) else {
                            break;
                        };
                        i += delta;
                    }
                    if i - base >= PAGE {
                        hits.page(pos + base as u64, &page);
                        page.clear();
                        base = i / PAGE * PAGE;
                    }
                    page.push((i - base) as u16);
                    i += shift;
                    previous = Some(i);
                }
                hits.page(pos + base as u64, &page);
                page.clear();
            }
        },
    )
}

fn blocks(
    source: &Snapshot,
    range: Range<u64>,
    width: usize,
    options: Options,
    mut progress: impl FnMut(u64, u64) -> bool,
    mut visit: impl FnMut(u64, &[u8], usize, usize, &mut Matches),
) -> io::Result<Matches> {
    let mut hits = Matches::limited(options.limit);
    let padding = width - 1;
    let halo = if options.whole_word.is_some() { 4 } else { 0 };
    let mut buf = vec![0; BLOCK as usize + padding + 2 * halo];

    let runs = source.mapped_ranges(
        range.start.saturating_sub(halo as u64)
            ..range.end.saturating_add(halo as u64).min(source.len()),
    )?;
    let total = runs
        .iter()
        .map(|r| {
            r.end
                .min(range.end)
                .saturating_sub(r.start.max(range.start))
        })
        .sum::<u64>();
    let mut done = 0;
    for mapped in runs {
        let run = mapped.start.max(range.start)..mapped.end.min(range.end);
        if run.is_empty() {
            continue;
        }
        if run.end - run.start < width as u64 {
            done += run.end - run.start;
            continue;
        }
        let mut pos = run.start;
        while pos < run.end {
            if !progress(done + (pos - run.start), total) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Recherche annulée"),
                ));
            }
            // Every possible start belongs to just one block. The extra bytes
            // allow a match to finish in the next block without duplicate results.
            let n = (run.end - pos).min(BLOCK + padding as u64) as usize;
            let left = (pos - mapped.start).min(halo as u64) as usize;
            let right = (mapped.end - pos - n as u64).min(halo as u64) as usize;
            let bytes = &mut buf[..left + n + right];
            source.read(pos - left as u64, bytes)?;
            let starts = n.saturating_sub(padding);
            if starts == 0 {
                break;
            }
            visit(pos, bytes, starts, left, &mut hits);
            pos += starts as u64;
            if starts < BLOCK as usize {
                break;
            }
        }
        done += run.end - run.start;
    }
    Ok(hits)
}

fn uniform(bytes: &[u8]) -> bool {
    let repeated = [bytes[0]; 4096];
    bytes
        .chunks(repeated.len())
        .all(|s| s == &repeated[..s.len()])
}
fn check(source: &Snapshot, range: &Range<u64>, width: usize, alignment: u64) -> io::Result<()> {
    if !(1..=BLOCK as usize).contains(&width)
        || alignment == 0
        || range.start > range.end
        || range.end > source.len()
    {
        return Err(io::Error::other(tr(
            "Taille, alignement ou plage de recherche invalide",
        )));
    }
    Ok(())
}
fn aligned(pos: u64, alignment: u64) -> u64 {
    (alignment - pos % alignment) % alignment
}

/// Alignment is relative to physical address zero, including inside a selection.
pub fn scan_by(
    source: &Snapshot,
    range: Range<u64>,
    width: usize,
    options: impl Into<Options>,
    test: impl Fn(&[u8]) -> bool,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Matches> {
    let options = options.into();
    let alignment = options.alignment;
    check(source, &range, width, alignment)?;
    let mut page = Vec::new();
    blocks(
        source,
        range,
        width,
        options,
        progress,
        |pos, bytes, starts, left, hits| {
            let first = aligned(pos, alignment);
            if first >= starts as u64 {
                return;
            }
            if options.whole_word.is_none() && uniform(bytes) {
                if test(&bytes[..width]) {
                    hits.stride(
                        pos + first,
                        alignment,
                        (starts as u64 - first).div_ceil(alignment),
                    );
                }
                return;
            }
            let mut i = first;
            let mut base = 0;
            while i < starts as u64 {
                let at = i as usize;
                let start = at + left;
                if test(&bytes[start..start + width])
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
                }
                i = i.saturating_add(alignment);
            }
            hits.page(pos + base as u64, &page);
            page.clear();
        },
    )
}

/// Bits set in the mask must equal the corresponding pattern bits.
pub fn scan_masked(
    source: &Snapshot,
    range: Range<u64>,
    values: &[u8],
    masks: &[u8],
    options: impl Into<Options>,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Matches> {
    let options = options.into();
    let alignment = options.alignment;
    check(source, &range, values.len(), alignment)?;
    if values.len() != masks.len() {
        return Err(io::Error::other(tr("Masque de longueur incorrecte")));
    }
    if options.whole_word.is_none() && alignment == 1 && masks.iter().all(|&m| m == 255) {
        return literal(source, range, values, options.limit, progress);
    }
    if masks.iter().all(|&m| m == 0) {
        if options.whole_word.is_some() {
            return scan_by(source, range, values.len(), options, |_| true, progress);
        }
        let mut hits = Matches::limited(options.limit);
        for r in source.mapped_ranges(range.clone())? {
            if !progress(r.start - range.start, range.end - range.start) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let n = (r.end - r.start).saturating_sub(values.len() as u64 - 1);
            let first = aligned(r.start, alignment);
            if first < n {
                hits.stride(r.start + first, alignment, (n - first).div_ceil(alignment));
            }
        }
        return Ok(hits);
    }
    let checks: Vec<_> = masks
        .iter()
        .enumerate()
        .filter(|(_, m)| **m != 0)
        .map(|(i, &m)| (i, m, values[i] & m))
        .collect();
    let anchor = checks
        .iter()
        .max_by_key(|(_, m, _)| m.count_ones())
        .copied()
        .unwrap();
    scan_by(
        source,
        range,
        values.len(),
        options,
        |window| {
            window[anchor.0] & anchor.1 == anchor.2
                && checks.iter().all(|&(i, m, v)| window[i] & m == v)
        },
        progress,
    )
}

/// Find the nearest byte of a different value in the same contiguous region.
pub fn different(
    source: &Snapshot,
    at: u64,
    back: bool,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Option<u64>> {
    if source.is_empty() || at > source.len() || !back && at == source.len() {
        return Ok(None);
    }
    let start = at.min(source.len() - 1);
    let Some(run) = source
        .mapped_ranges(0..source.len())?
        .into_iter()
        .find(|r| r.contains(&start))
    else {
        return Err(io::Error::other(tr("Adresse non mappée")));
    };
    let mut value = [0];
    source.read(start, &mut value)?;
    let total = if back {
        start - run.start
    } else {
        run.end - start - 1
    };
    let mut data = vec![0; total.min(BLOCK) as usize];
    let mut done = 0;
    while done < total {
        if !progress(done, total) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Déplacement annulé"),
            ));
        }
        let n = (total - done).min(BLOCK);
        let pos = if back {
            start - done - n
        } else {
            start + 1 + done
        };
        let block = &mut data[..n as usize];
        source.read(pos, block)?;
        let test = |&v: &u8| v != value[0];
        let index = if back {
            block.iter().rposition(test)
        } else {
            block.iter().position(test)
        };
        if let Some(i) = index {
            return Ok(Some(pos + i as u64));
        }
        done += n;
    }
    Ok(None)
}
