//! Numeric bins over contiguous, complete values. Each mapped run starts a new alignment.
use crate::language::tr;
use crate::say;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Kind {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
    I64,
    F32,
    F64,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::U8,
        Self::I8,
        Self::U16,
        Self::I16,
        Self::U32,
        Self::I32,
        Self::U64,
        Self::I64,
        Self::F32,
        Self::F64,
    ];
    pub fn width(self) -> usize {
        match self {
            Self::U8 | Self::I8 => 1,
            Self::U16 | Self::I16 => 2,
            Self::U32 | Self::I32 | Self::F32 => 4,
            Self::U64 | Self::I64 | Self::F64 => 8,
        }
    }
    fn signed(self) -> bool {
        matches!(self, Self::I8 | Self::I16 | Self::I32 | Self::I64)
    }
    fn limits(self) -> Option<(i128, i128)> {
        let span = 1i128 << (self.width() * 8);
        if matches!(self, Self::F32 | Self::F64) {
            None
        } else if self.signed() {
            Some((-span / 2, span / 2 - 1))
        } else {
            Some((0, span - 1))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub kind: Kind,
    pub big: bool,
    pub bins: usize,
    pub low: String,
    pub high: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self::new(Kind::U8, false)
    }
}
impl Settings {
    pub fn new(kind: Kind, big: bool) -> Self {
        let (low, high) = kind.limits().unwrap_or((-1, 1));
        Self {
            kind,
            big,
            bins: 256,
            low: low.to_string(),
            high: high.to_string(),
        }
    }
    pub fn validate(&self) -> io::Result<()> {
        self.scale().map(|_| ())
    }
    fn scale(&self) -> io::Result<Scale> {
        if !(1..=4096).contains(&self.bins) {
            return Err(io::Error::other(tr("Choisissez entre 1 et 4 096 classes")));
        }
        if let Some((min, max)) = self.kind.limits() {
            let integer = |s: &str| {
                let s = s.trim();
                let result = if let Some(hex) = s.strip_prefix("0x") {
                    i128::from_str_radix(hex, 16)
                } else {
                    s.parse::<i128>()
                };
                result
                    .ok()
                    .filter(|v| (min..=max).contains(v))
                    .ok_or_else(|| io::Error::other(say!("Entier attendu entre {min} et {max}" => "Expected an integer between {min} and {max}")))
            };
            let low = integer(&self.low)?;
            let high = integer(&self.high)?;
            if high < low || high - low + 1 < self.bins as i128 {
                return Err(io::Error::other(tr(
                    "Prévoyez au moins une valeur entière par classe",
                )));
            }
            return Ok(Scale::Integer { low, high });
        }
        let float = |s: &str| {
            let raw = s.trim().replace(',', ".");
            let value = if self.kind == Kind::F32 {
                raw.parse::<f32>().map(f64::from)
            } else {
                raw.parse::<f64>()
            };
            value
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| io::Error::other(tr("Borne flottante finie attendue")))
        };
        let low = float(&self.low)?;
        let high = float(&self.high)?;
        let mut edges = Vec::with_capacity(self.bins + 1);
        edges.push(low);
        for i in 1..self.bins {
            let t = i as f64 / self.bins as f64;
            let x = if (high - low).is_finite() {
                low + t * (high - low)
            } else {
                low * (1. - t) + high * t
            };
            edges.push(x);
        }
        edges.push(high);
        if edges.windows(2).any(|p| p[0] >= p[1]) {
            return Err(io::Error::other(tr(
                "Élargissez les bornes ou réduisez le nombre de classes",
            )));
        }
        Ok(Scale::Float(edges))
    }
}
enum Scale {
    Integer { low: i128, high: i128 },
    Float(Vec<f64>),
}

pub struct Histogram {
    pub settings: Settings,
    pub labels: Vec<String>,
    pub counts: Vec<u64>,
    pub first: Vec<Option<u64>>,
    pub accepted: u64,
    pub outside: u64,
    pub non_finite: u64,
    pub trailing_bytes: u64,
    scale: Scale,
}

impl Histogram {
    pub(super) fn new(settings: Settings) -> io::Result<Self> {
        let scale = settings.scale()?;
        let n = settings.bins;
        let labels = (0..n)
            .map(|i| match &scale {
                Scale::Integer { low, high } => {
                    let edge = |j: usize| {
                        low + (((high - low + 1) as u128 * j as u128).div_ceil(n as u128) as i128)
                    };
                    let a = edge(i);
                    let b = edge(i + 1) - 1;
                    if a == b {
                        a.to_string()
                    } else {
                        format!("{a} … {b}")
                    }
                }
                Scale::Float(edges) => {
                    let end = if i + 1 == n { ']' } else { '[' };
                    format!("[{:?} ; {:?}{end}", edges[i], edges[i + 1])
                }
            })
            .collect();
        Ok(Self {
            settings,
            labels,
            scale,
            counts: vec![0; n],
            first: vec![None; n],
            accepted: 0,
            outside: 0,
            non_finite: 0,
            trailing_bytes: 0,
        })
    }

    pub(super) fn feed(&mut self, from: u64, bytes: &[u8]) {
        let kind = self.settings.kind;
        let width = kind.width();
        let n = self.counts.len();
        let words = bytes.chunks_exact(width);
        self.trailing_bytes += words.remainder().len() as u64;
        for (i, word) in words.enumerate() {
            let mut raw = [0; 8];
            raw[..width].copy_from_slice(word);
            if self.settings.big {
                raw[..width].reverse();
            }
            let bits = u64::from_le_bytes(raw);
            let bin = match &self.scale {
                Scale::Integer { low, high } => {
                    let v = if kind.signed() {
                        let shift = 64 - width * 8;
                        ((bits << shift) as i64 >> shift) as i128
                    } else {
                        bits as i128
                    };
                    if v < *low || v > *high {
                        self.outside += 1;
                        continue;
                    }
                    // Integer arithmetic preserves all 64 bits, including the last U64 bin.
                    (((v - low) as u128 * n as u128) / (high - low + 1) as u128) as usize
                }
                Scale::Float(edges) => {
                    let v = if kind == Kind::F32 {
                        f32::from_bits(bits as u32) as f64
                    } else {
                        f64::from_bits(bits)
                    };
                    if !v.is_finite() {
                        self.non_finite += 1;
                        continue;
                    }
                    if v < edges[0] || v > edges[n] {
                        self.outside += 1;
                        continue;
                    }
                    edges[1..n].partition_point(|edge| v >= *edge)
                }
            };
            self.first[bin].get_or_insert(from + (i * width) as u64);
            self.counts[bin] += 1;
            self.accepted += 1;
        }
    }
}
