//! File identification over a stream of mapped bytes, in address order.
mod crc;
use crate::Snapshot;
pub use crc::{Crc, PROFILES};
use digest::DynDigest;
use std::{io, ops::Range};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sum {
    pub input_bits: u8,
    pub output_bits: u8,
    pub big: bool,
    pub fold: bool,
    pub initial: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Algorithm {
    Sum(Sum),
    Crc(Crc),
    Adler32,
    Md2,
    Md4,
    Md5,
    Sha1,
    Sha256,
    Sha384,
    Sha512,
    Ripemd160,
    Tiger,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Value {
    Number(u64, u8),
    Digest(Box<[u8]>),
}
impl Value {
    pub fn format(&self, decimal: bool) -> String {
        match self {
            Self::Number(n, _) if decimal => n.to_string(),
            Self::Number(n, bits) => format!("{n:0width$X}", width = usize::from(bits.div_ceil(4))),
            Self::Digest(bytes) => {
                use std::fmt::Write;
                let mut out = String::with_capacity(bytes.len() * 2);
                for b in bytes {
                    write!(out, "{b:02x}").unwrap();
                }
                out
            }
        }
    }
}

struct Addition {
    params: Sum,
    total: u128,
    pending: [u8; 8],
    used: usize,
}
impl Addition {
    fn new(params: Sum) -> io::Result<Self> {
        if ![params.input_bits, params.output_bits]
            .iter()
            .all(|n| (8..=64).contains(n) && n % 8 == 0)
        {
            return Err(io::Error::other(
                "La largeur de la somme doit être comprise entre 1 et 8 octets",
            ));
        }
        Ok(Self {
            params,
            total: params.initial.into(),
            pending: [0; 8],
            used: 0,
        })
    }
    fn add(&mut self, data: &[u8]) {
        let mut bytes = [0; 8];
        bytes[..data.len()].copy_from_slice(data);
        let n = if self.params.big {
            u64::from_be_bytes(bytes) >> (64 - self.params.input_bits)
        } else {
            u64::from_le_bytes(bytes)
        };
        self.total += u128::from(n);
    }
    fn update(&mut self, mut data: &[u8]) {
        let width = usize::from(self.params.input_bits / 8);
        if self.used > 0 {
            let n = data.len().min(width - self.used);
            self.pending[self.used..self.used + n].copy_from_slice(&data[..n]);
            self.used += n;
            if self.used < width {
                return;
            }
            let word = self.pending;
            self.add(&word[..width]);
            self.used = 0;
            data = &data[n..];
        }
        if width == 1 {
            self.total += data.iter().map(|&b| u64::from(b)).sum::<u64>() as u128;
            return;
        }
        let mut chunks = data.chunks_exact(width);
        for chunk in &mut chunks {
            self.add(chunk);
        }
        self.used = chunks.remainder().len();
        self.pending[..self.used].copy_from_slice(chunks.remainder());
    }
    fn finish(mut self) -> u64 {
        if self.used != 0 {
            let word = self.pending;
            self.add(&word[..self.used]);
        }
        let width = self.params.output_bits;
        let mask = (1u128 << width) - 1;
        if self.params.fold {
            while self.total > mask {
                self.total = (self.total & mask) + (self.total >> width);
            }
        }
        (self.total & mask) as u64
    }
}

enum State {
    Sum(Addition),
    Crc(crc::Register),
    Standard(crc32fast::Hasher),
    Adler(adler2::Adler32),
    Hash(Box<dyn DynDigest>),
}
impl State {
    fn new(algorithm: Algorithm) -> io::Result<Self> {
        use Algorithm::*;
        Ok(match algorithm {
            Sum(params) => Self::Sum(Addition::new(params)?),
            Crc(self::Crc::ISO) => Self::Standard(crc32fast::Hasher::new()),
            Crc(params) => Self::Crc(crc::Register::new(params)?),
            Adler32 => Self::Adler(adler2::Adler32::new()),
            Md2 => Self::Hash(Box::<md2::Md2>::default()),
            Md4 => Self::Hash(Box::<md4::Md4>::default()),
            Md5 => Self::Hash(Box::<md5::Md5>::default()),
            Sha1 => Self::Hash(Box::<sha1::Sha1>::default()),
            Sha256 => Self::Hash(Box::<sha2::Sha256>::default()),
            Sha384 => Self::Hash(Box::<sha2::Sha384>::default()),
            Sha512 => Self::Hash(Box::<sha2::Sha512>::default()),
            Ripemd160 => Self::Hash(Box::<ripemd::Ripemd160>::default()),
            Tiger => Self::Hash(Box::<tiger::Tiger>::default()),
        })
    }
    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::Sum(s) => s.update(bytes),
            Self::Crc(c) => c.update(bytes),
            Self::Standard(c) => c.update(bytes),
            Self::Adler(a) => a.write_slice(bytes),
            Self::Hash(h) => h.update(bytes),
        }
    }
    fn finish(self) -> Value {
        match self {
            Self::Sum(s) => {
                let bits = s.params.output_bits;
                Value::Number(s.finish(), bits)
            }
            Self::Crc(c) => {
                let bits = c.width();
                Value::Number(c.finish(), bits)
            }
            Self::Standard(c) => Value::Number(c.finalize().into(), 32),
            Self::Adler(a) => Value::Number(a.checksum().into(), 32),
            Self::Hash(h) => Value::Digest(h.finalize()),
        }
    }
}
#[derive(Debug)]
pub struct Report {
    pub bytes: u64,
    pub values: Vec<Value>,
}

fn included(
    source: &Snapshot,
    range: Range<u64>,
    excluded: &[Range<u64>],
) -> io::Result<Vec<Range<u64>>> {
    if range.start > range.end
        || range.end > source.len()
        || excluded.iter().any(|r| r.start > r.end)
    {
        return Err(io::Error::other("Plage de calcul invalide"));
    }
    let mut skip = excluded.to_vec();
    skip.sort_unstable_by_key(|r| r.start);
    let mut parts = Vec::new();
    let mut i = 0;
    for segment in source.mapped_ranges(range)? {
        let mut at = segment.start;
        while i < skip.len() && skip[i].start < segment.end {
            let r = &skip[i];
            if r.start > at {
                parts.push(at..r.start);
            }
            at = at.max(r.end);
            if at >= segment.end {
                break;
            }
            i += 1;
        }
        if at < segment.end {
            parts.push(at..segment.end);
        }
    }
    Ok(parts)
}

pub fn calculate(
    source: &Snapshot,
    range: Range<u64>,
    excluded: &[Range<u64>],
    algorithms: &[Algorithm],
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Report> {
    if algorithms.is_empty() {
        return Err(io::Error::other("Choisissez au moins un calcul"));
    }
    let mut states = algorithms
        .iter()
        .copied()
        .map(State::new)
        .collect::<io::Result<Vec<_>>>()?;
    let parts = included(source, range, excluded)?;
    let total = parts.iter().map(|r| r.end - r.start).sum::<u64>();
    let mut bytes = 0;
    let mut buf = vec![0; total.min(128 << 10) as usize];
    let interrupted = || io::Error::new(io::ErrorKind::Interrupted, "Calcul interrompu");
    source.check_sources()?;
    for part in parts {
        let mut at = part.start;
        while at < part.end {
            if !progress(bytes, total) {
                return Err(interrupted());
            }
            let n = (part.end - at).min(buf.len() as u64);
            source.read(at, &mut buf[..n as usize])?;
            for state in &mut states {
                state.update(&buf[..n as usize]);
            }
            bytes += n;
            at += n;
        }
    }
    if !progress(total, total) {
        return Err(interrupted());
    }
    source.check_sources()?;
    Ok(Report {
        bytes,
        values: states.into_iter().map(State::finish).collect(),
    })
}
