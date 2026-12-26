use std::{collections::BTreeSet, ops::Range};

/// Selection by rank in a fixed result set. Selecting all costs constant space.
#[derive(Clone, Debug)]
pub struct Selection {
    default: bool,
    flipped: BTreeSet<u64>,
}
impl Default for Selection {
    fn default() -> Self {
        Self {
            default: true,
            flipped: BTreeSet::new(),
        }
    }
}
impl Selection {
    pub fn all(&mut self, include: bool) {
        self.default = include;
        self.flipped.clear();
    }
    pub fn invert(&mut self) {
        self.default = !self.default;
    }
    pub fn contains(&self, rank: u64) -> bool {
        self.default ^ self.flipped.contains(&rank)
    }
    pub fn toggle(&mut self, rank: u64) {
        if !self.flipped.remove(&rank) {
            self.flipped.insert(rank);
        }
    }
    pub fn count(&self, len: u64) -> u64 {
        let n = if self.flipped.last().is_some_and(|r| *r >= len) {
            self.flipped.range(..len).count()
        } else {
            self.flipped.len()
        } as u64;
        if self.default { len - n } else { n }
    }
    pub(crate) fn runs(&self, range: Range<u64>, reverse: bool, mut visit: impl FnMut(Range<u64>)) {
        let len = range.end - range.start;
        let mut start = 0;
        let mut next = |rank: u64| {
            if self.default {
                if start < rank {
                    visit(start..rank);
                }
            } else {
                visit(rank..rank + 1);
            }
            start = rank + 1;
        };
        let ranks = self.flipped.range(range.clone());
        if reverse {
            for rank in ranks.rev() {
                next(range.end - 1 - rank);
            }
        } else {
            for rank in ranks {
                next(rank - range.start);
            }
        }
        if self.default && start < len {
            visit(start..len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Matches, Substitutions};
    #[test]
    fn rank_selection_across_lists_bitmaps_and_strides_matches_naive_planner() {
        let mut hits = Matches::default();
        hits.stride(17, 2, 109);
        hits.page(65536, &[3, 7, 9, 13, 16, 19, 21]);
        hits.page(
            131072,
            &(0..65535).filter(|i| i % 4 != 3).collect::<Vec<_>>(),
        );
        for width in [1, 3, 7, 64] {
            for reverse in [true, false] {
                let mut selection = Selection::default();
                for i in [0, 2, 5, 10, 109, 113, 114, 115, 116, 999, hits.len() - 1] {
                    selection.toggle(i);
                }
                for _ in 0..2 {
                    let mut expected = Vec::new();
                    for j in 0..hits.len() {
                        let i = if reverse { hits.len() - j - 1 } else { j };
                        if selection.contains(i) {
                            let offset = hits.get(i).unwrap();
                            if expected
                                .last()
                                .is_none_or(|&prev| offset.abs_diff(prev) >= width)
                            {
                                expected.push(offset);
                            }
                        }
                    }
                    if reverse {
                        expected.reverse();
                    }
                    let plan = Substitutions::selected(
                        &hits,
                        width,
                        2,
                        300000,
                        reverse,
                        &selection,
                        |_, _| true,
                    )
                    .unwrap();
                    assert_eq!(plan.count(), expected.len() as u64);
                    for (i, p) in expected.iter().enumerate() {
                        assert_eq!(plan.offsets(i as u64).unwrap().0, *p);
                    }
                    selection.invert();
                }
            }
        }
    }
    #[test]
    fn sparse_choices_do_not_expand_billions_of_repeated_matches() {
        let mut hits = Matches::default();
        let count = 5u64 << 30;
        hits.stride(0, 1, count);
        let mut selection = Selection::default();
        selection.toggle(42);
        selection.toggle(1u64 << 32);
        let run = |s: &Selection| Substitutions::selected(&hits, 1, 1, count, true, s, |_, _| true);
        assert_eq!(run(&selection).unwrap().count(), count - 2);
        selection.invert();
        let plan = run(&selection).unwrap();
        assert_eq!(plan.offsets(0), Some((42, 42)));
        assert_eq!(plan.offsets(1), Some((1u64 << 32, 1u64 << 32)));
        selection.all(false);
        assert!(run(&selection).is_err());
    }
}
