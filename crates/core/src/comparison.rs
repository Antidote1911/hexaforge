//! Comparaison incrémentale de deux plages. Les adresses restent propres à chaque source.
pub mod merge;
pub mod relocate;
pub mod three;
use crate::Snapshot;
use crate::language::tr;
use crate::say;
use similar::{Algorithm, DiffTag, capture_diff_slices};
use std::{io, ops::Range};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Equal,
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub a: Range<u64>,
    pub b: Range<u64>,
    pub kind: Kind,
}

#[derive(Default, Debug)]
pub struct Report {
    pub rows: Vec<Row>,
    pub differences: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub myers: bool,
    pub window: usize,
    pub ignore_case: bool,
    pub max_rows: usize,
    pub min_match: usize,
    pub quick_match: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            myers: true,
            window: 1024,
            ignore_case: false,
            max_rows: 250_000,
            min_match: 1,
            quick_match: 32,
        }
    }
}

struct Builder {
    out: Report,
    a: u64,
    b: u64,
    options: Options,
}
impl Builder {
    fn emit(&mut self, n: u64, m: u64, equal: bool) -> io::Result<()> {
        if n == 0 && m == 0 {
            return Ok(());
        }
        let kind = match (equal, n, m) {
            (true, _, _) => Kind::Equal,
            (_, 0, _) => Kind::Added,
            (_, _, 0) => Kind::Removed,
            _ => Kind::Changed,
        };
        let row = Row {
            a: self.a..self.a + n,
            b: self.b..self.b + m,
            kind,
        };
        self.a += n;
        self.b += m;
        if let Some(last) = self.out.rows.last_mut()
            && (last.kind == kind || (self.options.myers && last.kind != Kind::Equal && !equal))
        {
            last.a.end = self.a;
            last.b.end = self.b;
            if last.kind != kind {
                last.kind = Kind::Changed;
            }
            return Ok(());
        }
        let i = self.out.rows.len();
        if i >= self.options.max_rows {
            return Err(io::Error::other(say!(
                "Limite de {i} lignes dépassée. Réduisez les plages ou augmentez la limite." => "Limit of {i} rows exceeded. Reduce the ranges or raise the limit."
            )));
        }
        if !equal {
            self.out.differences.push(i);
        }
        self.out.rows.push(row);
        Ok(())
    }

    fn positional(&mut self, a: &[u8], b: &[u8]) -> io::Result<()> {
        let mut start = 0;
        let mut equal = a[0] == b[0];
        for (i, (&x, &y)) in a.iter().zip(b).enumerate() {
            if (x == y) != equal {
                let n = (i - start) as u64;
                self.emit(n, n, equal)?;
                start = i;
                equal = !equal;
            }
        }
        self.emit((a.len() - start) as u64, (b.len() - start) as u64, equal)
    }

    fn aligned(&mut self, a: &[u8], b: &[u8], more: bool) -> io::Result<()> {
        // Valider directement un décalage simple lorsqu’une longue suite coïncide.
        let threshold = self.options.quick_match;
        if threshold >= self.options.min_match && threshold <= a.len().min(b.len()) {
            let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
            let (left, right) = (&a[prefix..], &b[prefix..]);
            if threshold <= left.len().min(right.len()) {
                for shift in 1..=left.len().max(right.len()) - threshold {
                    let ins = right.get(shift..shift + threshold) == Some(&left[..threshold]);
                    let del = left.get(shift..shift + threshold) == Some(&right[..threshold]);
                    if ins || del {
                        let (x, y) = if ins { (0, shift) } else { (shift, 0) };
                        let matched = left[x..]
                            .iter()
                            .zip(&right[y..])
                            .take_while(|(x, y)| x == y)
                            .count();
                        self.emit(prefix as u64, prefix as u64, true)?;
                        self.emit(x as u64, y as u64, false)?;
                        return self.emit(matched as u64, matched as u64, true);
                    }
                }
            }
        }
        let ops = capture_diff_slices(Algorithm::Myers, a, b);
        // Une insertion peut repousser un suffixe dans la fenêtre suivante.
        // Reprendre à la dernière correspondance évite une fausse suppression.
        let stop = if more {
            ops.iter()
                .rposition(|op| {
                    let (tag, x, y) = op.as_tag_tuple();
                    tag == DiffTag::Equal
                        && x.len() >= self.options.min_match
                        && x.end.max(y.end) >= a.len().max(b.len()) / 2
                })
                .map_or(ops.len(), |i| i + 1)
        } else {
            ops.len()
        };
        for op in &ops[..stop] {
            let (tag, x, y) = op.as_tag_tuple();
            let equal = tag == DiffTag::Equal
                && (x.len() >= self.options.min_match
                    || (x.start == 0 && y.start == 0)
                    || (x.end == a.len() && y.end == b.len()));
            self.emit(x.len() as u64, y.len() as u64, equal)?;
        }
        Ok(())
    }
}

struct Input<'a> {
    source: &'a Snapshot,
    end: u64,
    runs: std::vec::IntoIter<Range<u64>>,
    buf: Vec<u8>,
}
impl<'a> Input<'a> {
    fn new(source: &'a Snapshot, range: Range<u64>) -> io::Result<Self> {
        Ok(Self {
            source,
            end: range.end,
            runs: source.mapped_ranges(range)?.into_iter(),
            buf: Vec::new(),
        })
    }

    fn run(&mut self, pos: u64) -> (bool, u64) {
        while let Some(r) = self.runs.as_slice().first() {
            if pos < r.start {
                return (false, r.start - pos);
            }
            if pos < r.end {
                return (true, r.end - pos);
            }
            self.runs.next();
        }
        (false, self.end - pos)
    }

    fn read(&mut self, pos: u64, len: u64, ignore_case: bool) -> io::Result<&[u8]> {
        self.buf.resize(len as usize, 0);
        self.source.read(pos, &mut self.buf)?;
        if ignore_case {
            self.buf.make_ascii_lowercase();
        }
        Ok(&self.buf)
    }
}

/// Les trous sont distincts de 00 et ne servent jamais d'ancrage à Myers.
/// Les bornes de chaque ligne sont absolues et sa borne de fin est exclue.
pub fn compare(
    a: (&Snapshot, Range<u64>),
    b: (&Snapshot, Range<u64>),
    options: Options,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Report> {
    if !(64..=8192).contains(&options.window)
        || !(1..=options.window).contains(&options.min_match)
        || options.quick_match > options.window
        || !(1..=1_000_000).contains(&options.max_rows)
    {
        return Err(io::Error::other(tr("Paramètres de comparaison invalides")));
    }
    let mut builder = Builder {
        out: Report::default(),
        a: a.1.start,
        b: b.1.start,
        options,
    };
    let mut left = Input::new(a.0, a.1)?;
    let mut right = Input::new(b.0, b.1)?;
    let total = (left.end - builder.a) as u128 + (right.end - builder.b) as u128;
    loop {
        let (x, y) = (builder.a, builder.b);
        let (l, r) = (left.end - x, right.end - y);
        let done = total - l as u128 - r as u128;
        if !progress(
            (10000 * done).checked_div(total).unwrap_or(10000) as u64,
            10000,
        ) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Comparaison interrompue"),
            ));
        }
        if l == 0 || r == 0 {
            builder.emit(l, r, false)?;
            return Ok(builder.out);
        }
        let (ma, na) = left.run(x);
        let (mb, nb) = right.run(y);
        if !ma || !mb {
            let n = na.min(nb);
            builder.emit(n, n, ma == mb)?;
            continue;
        }
        let (n, m) = if options.myers {
            let cap = options.window as u64;
            (na.min(cap), nb.min(cap))
        } else {
            let n = na.min(nb).min(1 << 20);
            (n, n)
        };
        let a = left.read(x, n, options.ignore_case)?;
        let b = right.read(y, m, options.ignore_case)?;
        if a == b {
            builder.emit(n, m, true)?;
        } else if options.myers {
            builder.aligned(a, b, na > n || nb > m)?;
        } else {
            builder.positional(a, b)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;
    fn diff(a: &[u8], b: &[u8], opts: Options) -> Report {
        compare(
            (&Snapshot::bytes(a.to_vec()), 0..a.len() as u64),
            (&Snapshot::bytes(b.to_vec()), 0..b.len() as u64),
            opts,
            &mut |_, _| true,
        )
        .unwrap()
    }
    #[test]
    fn realignment_thresholds_control_short_anchors() {
        for quick_match in [0, 4, 32] {
            let opts = Options {
                quick_match,
                min_match: 3,
                ..Default::default()
            };
            let out = diff(b"beforeXaaYafter", b"before#aa!after", opts);
            assert_eq!(out.differences, [1]);
            assert_eq!(out.rows[1].a, 6..10);
            let out = diff(b"beforexxxxafter", b"beforeafter", opts);
            assert_eq!(out.rows[1].kind, Removed);
            assert_eq!(out.rows[1].a, 6..10);
        }
    }
    #[test]
    fn unrelated_ranges_and_case() {
        let s = Snapshot::bytes(b"abc-De--AbCXY!".to_vec());
        let opts = Options {
            myers: false,
            ignore_case: true,
            ..Default::default()
        };
        let out = compare((&s, 0..5), (&s, 8..14), opts, &mut |_, _| true).unwrap();
        assert_eq!(out.differences, [1, 2]);
        assert_eq!(
            out.rows,
            [
                Row {
                    a: 0..3,
                    b: 8..11,
                    kind: Equal
                },
                Row {
                    a: 3..5,
                    b: 11..13,
                    kind: Changed
                },
                Row {
                    a: 5..5,
                    b: 13..14,
                    kind: Added
                }
            ]
        );
        assert_eq!(diff(b"xyz", b"", opts).rows[0].kind, Removed);
        assert!(diff(b"", b"", opts).rows.is_empty());
    }
    #[test]
    fn insertion_across_windows_and_reverse() {
        let a: Vec<_> = (0..=255).collect();
        let mut b = a.clone();
        b.splice(55..55, b"suffix".iter().copied());
        let opts = Options {
            window: 64,
            ..Default::default()
        };
        let out = diff(&a, &b, opts);
        assert_eq!(out.differences, [1]);
        assert_eq!(
            out.rows[1],
            Row {
                a: 55..55,
                b: 55..61,
                kind: Added
            }
        );
        assert_eq!(
            diff(&b, &a, opts).rows[1],
            Row {
                a: 55..61,
                b: 55..55,
                kind: Removed
            }
        );
    }
    #[test]
    fn skips_huge_holes_without_matching_zero() {
        let end = u64::MAX - 1;
        let a = Snapshot::from_regions(vec![(end, vec![42])]).unwrap();
        let b = Snapshot::from_regions(vec![(1, vec![0]), (end, vec![42])]).unwrap();
        let mut calls = 0;
        let out = compare(
            (&a, 0..a.len()),
            (&b, 0..b.len()),
            Options::default(),
            &mut |_, _| {
                calls += 1;
                calls < 10
            },
        )
        .unwrap();
        assert_eq!(out.differences, [1]);
        assert_eq!(out.rows[1].a, 1..2);
        assert_eq!(out.rows[2].b, 2..u64::MAX);
    }
    #[test]
    fn invalid_scope_cancellation_and_row_limit() {
        let s = Snapshot::bytes(vec![0, 1, 2, 3, 4, 0, 2, 2, 2, 4]);
        let run = |range, limit, go| {
            compare(
                (&s, range),
                (&s, 5..10),
                Options {
                    myers: false,
                    max_rows: limit,
                    ..Default::default()
                },
                &mut |_, _| go,
            )
        };
        assert!(run(0..20, 10, true).is_err());
        assert_eq!(
            run(0..5, 10, false).unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
        assert!(run(0..5, 2, true).is_err());
    }
    #[test]
    fn applying_edits_in_reverse_rebuilds_every_target() {
        let mut state = 1u32;
        let mut random = || {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            (state >> 29) as u8
        };
        for len in 0..155 {
            let a: Vec<_> = (0..len).map(|_| random()).collect();
            let b: Vec<_> = (0..(len * 7 % 183)).map(|_| random()).collect();
            for myers in [false, true] {
                let out = diff(
                    &a,
                    &b,
                    Options {
                        myers,
                        window: 64,
                        ..Default::default()
                    },
                );
                let mut rebuilt = a.clone();
                let mut end = (a.len() as u64, b.len() as u64);
                for r in out.rows.iter().rev() {
                    assert_eq!((r.a.end, r.b.end), end);
                    end = (r.a.start, r.b.start);
                    if r.kind != Equal {
                        rebuilt.splice(
                            r.a.start as usize..r.a.end as usize,
                            b[r.b.start as usize..r.b.end as usize].iter().copied(),
                        );
                    }
                }
                assert_eq!(end, (0, 0));
                assert_eq!(rebuilt, b);
            }
        }
    }
}
