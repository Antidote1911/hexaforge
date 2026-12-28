//! Simultaneous search for exact and masked byte signatures.
use aho_corasick::{AhoCorasick, AhoCorasickKind};
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use std::{io, ops::Range};

const CHUNK: usize = 256 * 1024;
const MAX_ROWS: usize = 100_000;
const MAX_DATA: usize = 8 << 20;
pub const MAX_PATTERNS: usize = 4096;

pub struct Hit {
    pub id: usize,
    pub start: u64,
    pub data: Vec<u8>,
}
#[derive(Default)]
pub struct Found {
    pub hits: Vec<Hit>,
    pub truncated: bool,
}
struct Anchors {
    matcher: AhoCorasick,
    origins: Vec<(usize, usize)>,
    longest: usize,
}
impl Anchors {
    fn new(patterns: &[(&[u8], &[u8])]) -> io::Result<Self> {
        if patterns.is_empty() || patterns.len() > MAX_PATTERNS {
            return Err(io::Error::other(tr(
                "Entre 1 et 4 096 motifs sont nécessaires",
            )));
        }
        let mut anchors = Vec::new();
        let mut origins = Vec::new();
        let mut longest = 0;
        for (index, &(values, masks)) in patterns.iter().enumerate() {
            if values.is_empty()
                || values.len() > 2048
                || values.len() != masks.len()
                || masks
                    .iter()
                    .zip(values)
                    .any(|(&m, &v)| !matches!(m, 0 | 15 | 240 | 255) || v & !m != 0)
            {
                return Err(io::Error::other(tr(
                    "Valeurs ou masques de signature invalides",
                )));
            }
            longest = longest.max(values.len());
            // Use one longest exact substring as an anchor. Verify the whole pattern at each candidate.
            let mut best = 0..0;
            let mut start = 0;
            for (i, &mask) in masks.iter().enumerate() {
                if mask != 255 {
                    start = i + 1;
                } else if i + 1 - start > best.len() {
                    best = start..i + 1;
                }
            }
            if !best.is_empty() {
                origins.push((index, best.start));
                anchors.push(values[best].to_vec());
            } else {
                let Some(i) = masks.iter().position(|&m| m != 0) else {
                    return Err(io::Error::other(tr(
                        "Un motif doit contenir au moins un chiffre connu",
                    )));
                };
                for b in 0..=u8::MAX {
                    if b & masks[i] == values[i] {
                        origins.push((index, i));
                        anchors.push(vec![b]);
                    }
                }
            }
        }
        let matcher = AhoCorasick::builder()
            .kind(Some(AhoCorasickKind::ContiguousNFA))
            .build(anchors)
            .map_err(io::Error::other)?;
        Ok(Self {
            matcher,
            origins,
            longest,
        })
    }
}
pub fn search(
    source: &Snapshot,
    range: Range<u64>,
    patterns: &[(&[u8], &[u8])],
    alignment: u64,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Found> {
    super::check(source, &range, 1, alignment)?;
    let total = range.end - range.start;
    let mut tick = |n| {
        if progress(n, total) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Recherche interrompue"),
            ))
        }
    };
    tick(0)?;
    let a = Anchors::new(patterns)?;
    let mut found = Found::default();
    let mut memory = 0;
    let mut buf = vec![0; CHUNK + a.longest - 1];
    source.check_sources()?;
    'scan: for span in source.mapped_ranges(range.clone())? {
        let mut pos = span.start;
        while pos < span.end {
            tick(pos - range.start)?;
            let n = (span.end - pos).min(buf.len() as u64) as usize;
            source.read(pos, &mut buf[..n])?;
            for (count, hit) in a.matcher.find_overlapping_iter(&buf[..n]).enumerate() {
                if count.is_multiple_of(8192) {
                    tick(pos - range.start)?;
                }
                let (id, shift) = a.origins[hit.pattern().as_usize()];
                let Some(start) = hit.start().checked_sub(shift) else {
                    continue;
                };
                if start >= CHUNK || !(pos + start as u64).is_multiple_of(alignment) {
                    continue;
                }
                let (bytes, masks) = patterns[id];
                let Some(data) = buf[..n].get(start..start + bytes.len()) else {
                    continue;
                };
                if !data
                    .iter()
                    .zip(bytes)
                    .zip(masks)
                    .all(|((&b, &v), &m)| b & m == v)
                {
                    continue;
                }
                if found.hits.len() >= MAX_ROWS || memory + data.len() > MAX_DATA {
                    found.truncated = true;
                    break 'scan;
                }
                memory += data.len();
                found.hits.push(Hit {
                    id,
                    start: pos + start as u64,
                    data: data.to_vec(),
                });
            }
            pos += n.min(CHUNK) as u64;
        }
    }
    source.check_sources()?;
    found.hits.sort_unstable_by_key(|r| (r.start, r.id));
    tick(total)?;
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anchors_overlap_across_chunks_with_duplicate_patterns_and_nibble_masks() -> io::Result<()> {
        let mut bytes = vec![0u8; CHUNK + 6];
        bytes[CHUNK - 2..CHUNK + 4].copy_from_slice(b"ABABAB");
        let s = Snapshot::bytes(bytes);
        let list = [
            (&b"ABA"[..], &[255; 3][..]),
            (b"ABA", &[255; 3]),
            (&[0x40, 0x02], &[0xF0, 0x0F]),
            (&[0, 66, 65], &[0, 255, 255]),
        ];
        let f = search(&s, 0..s.len(), &list, 1, |_, _| true)?;
        assert_eq!(
            f.hits.iter().map(|h| h.id).collect::<Vec<_>>(),
            [0, 1, 2, 3, 0, 1, 2, 3, 2]
        );
        assert!(f.hits[..4].iter().all(|h| h.start == CHUNK as u64 - 2));
        let aligned = search(&s, 1..s.len(), &list, 4, |_, _| true)?;
        assert_eq!(aligned.hits.len(), 4);
        assert!(aligned.hits.iter().all(|h| h.start == CHUNK as u64));
        Ok(())
    }
    #[test]
    fn gaps_high_addresses_bounds_and_cancellation() -> io::Result<()> {
        let at = 5u64 << 30;
        let s = Snapshot::from_regions(vec![(0, b"xx".to_vec()), (at, b"xxxx".to_vec())])?;
        let p = [(&b"xxx"[..], &[255; 3][..])];
        let f = search(&s, 0..s.len(), &p, 1, |_, _| true)?;
        assert_eq!(
            f.hits.iter().map(|h| h.start).collect::<Vec<_>>(),
            [at, at + 1]
        );
        assert!(search(&s, 0..at + 2, &p, 1, |_, _| true)?.hits.is_empty());
        assert!(
            matches!(search(&s,0..s.len(),&p,1,|_,_|false),Err(e) if e.kind()==io::ErrorKind::Interrupted)
        );
        let dense = Snapshot::repeated(vec![b'x'], at)?;
        let f = search(&dense, 0..at, &p, 1, |_, _| true)?;
        assert!(f.truncated && f.hits.len() == MAX_ROWS);
        Ok(())
    }
}
