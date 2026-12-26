use super::Sample;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Null,
    Control,
    Space,
    Digit,
    Letter,
    Symbol,
    Extended,
}
impl Category {
    pub const ALL: [Self; 7] = [
        Self::Null,
        Self::Control,
        Self::Space,
        Self::Digit,
        Self::Letter,
        Self::Symbol,
        Self::Extended,
    ];
    pub fn of(byte: u8) -> Self {
        match byte {
            0 => Self::Null,
            1..=31 | 127 => Self::Control,
            32 => Self::Space,
            48..=57 => Self::Digit,
            65..=90 | 97..=122 => Self::Letter,
            33..=126 => Self::Symbol,
            _ => Self::Extended,
        }
    }
}

pub struct Profile {
    pub counts: [u64; 7],
    pub printable: u64,
    pub min: usize,
    pub max: usize,
    pub turns: Vec<Turn>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Turn {
    pub index: usize,
    pub peak: bool,
}

impl Profile {
    pub(super) fn new(counts: &[u64; 256], blocks: &[Sample]) -> Self {
        let mut categories = [0; 7];
        for (i, &n) in counts.iter().enumerate() {
            categories[Category::of(i as u8) as usize] += n;
        }
        let mut min = 0;
        let mut max = 0;
        for (i, b) in blocks.iter().enumerate() {
            if b.entropy < blocks[min].entropy {
                min = i;
            }
            if b.entropy > blocks[max].entropy {
                max = i;
            }
        }
        // A plateau contributes one marker. Do not compare samples across a hole.
        let mut ranked = [Vec::new(), Vec::new()];
        let mut start = 0;
        while start < blocks.len() {
            let h = blocks[start].entropy;
            let mut end = start + 1;
            while end < blocks.len()
                && blocks[end - 1].range.end == blocks[end].range.start
                && (blocks[end].entropy - h).abs() < 1e-10
            {
                end += 1;
            }
            if start != 0
                && end < blocks.len()
                && blocks[start - 1].range.end == blocks[start].range.start
                && blocks[end - 1].range.end == blocks[end].range.start
            {
                let left = h - blocks[start - 1].entropy;
                let right = h - blocks[end].entropy;
                if left * right > 0. {
                    let peak = left > 0.;
                    let prominence = left.abs().min(right.abs());
                    let turns = &mut ranked[peak as usize];
                    let pos = turns.partition_point(|(p, _)| *p >= prominence);
                    if pos < 6 {
                        turns.insert(
                            pos,
                            (
                                prominence,
                                Turn {
                                    index: (start + end - 1) / 2,
                                    peak,
                                },
                            ),
                        );
                        turns.truncate(6);
                    }
                }
            }
            start = end;
        }
        let mut turns: Vec<_> = ranked.into_iter().flatten().map(|(_, m)| m).collect();
        turns.sort_by_key(|m| m.index);
        Self {
            counts: categories,
            printable: counts[32..=126].iter().sum(),
            min,
            max,
            turns,
        }
    }
}
