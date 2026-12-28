use super::{Key, MAX_KEY, MAX_ROWS, Progress, Range, Rows, Snapshot, check, io};
use crate::inspector::Kind;
use hexaforge_core::language::tr;
use hexaforge_core::say;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyType {
    Numeric(Kind),
    String {
        wide: bool,
        terminated: bool,
        units: usize,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Binary {
    pub size: u64,
    pub offset: u64,
    pub key: KeyType,
    pub big: bool,
}
impl Binary {
    fn width(self) -> io::Result<usize> {
        let width = match self.key {
            KeyType::Numeric(Kind::Uint(n) | Kind::Int(n)) if matches!(n, 1 | 2 | 4 | 8) => n,
            KeyType::Numeric(Kind::Float(n)) if matches!(n, 2 | 4 | 8) => n,
            KeyType::Numeric(_) => return Err(io::Error::other(tr("Type numérique invalide"))),
            KeyType::String {
                wide,
                terminated,
                units,
            } => {
                let unit = if wide { 2 } else { 1 };
                if terminated {
                    unit
                } else {
                    units.saturating_mul(unit)
                }
            }
        };
        if width == 0 || width > MAX_KEY || self.size.saturating_sub(self.offset) < width as u64 {
            return Err(io::Error::other(tr(
                "La clé doit tenir dans l’enregistrement et mesurer de 1 octet à 4 Mio",
            )));
        }
        Ok(width)
    }
    fn key(self, source: &Snapshot, at: u64, width: usize) -> io::Result<Key> {
        let from = at + self.offset;
        match self.key {
            KeyType::Numeric(kind) => {
                let mut raw = [0; 8];
                source.read(from, &mut raw[..width])?;
                if self.big {
                    raw[..width].reverse()
                }
                let v = u64::from_le_bytes(raw);
                Ok(match kind {
                    Kind::Uint(_) => Key::Int(v as i128),
                    Kind::Int(_) => {
                        let shift = 64 - width * 8;
                        Key::Int(((v << shift) as i64 >> shift) as i128)
                    }
                    Kind::Float(2) => Key::Float(half::f16::from_bits(v as u16).to_f64()),
                    Kind::Float(4) => Key::Float(f32::from_bits(v as u32) as f64),
                    Kind::Float(8) => Key::Float(f64::from_bits(v)),
                    _ => unreachable!(),
                })
            }
            KeyType::String {
                wide, terminated, ..
            } => {
                let mut bytes = if terminated {
                    let mut data = Vec::new();
                    let limit = (self.size - self.offset).min((MAX_KEY + width) as u64) as usize
                        / width
                        * width;
                    loop {
                        let old = data.len();
                        if old == limit {
                            return Err(io::Error::other(say!(
                                "Clé sans zéro terminal dans l’enregistrement à 0x{at:X} ou supérieure à 4 Mio" => "Key without a null terminator in the record at 0x{at:X} or larger than 4 MiB"
                            )));
                        }
                        data.resize((old + 4096).min(limit), 0);
                        source.read(from + old as u64, &mut data[old..])?;
                        if let Some(i) = data[old..]
                            .chunks_exact(width)
                            .position(|s| s.iter().all(|&b| b == 0))
                        {
                            data.truncate(old + i * width);
                            data.shrink_to_fit();
                            break data;
                        }
                    }
                } else {
                    source.slice(from..from + width as u64)?
                };
                if wide && !self.big {
                    for pair in bytes.as_chunks_mut::<2>().0 {
                        pair.swap(0, 1)
                    }
                }
                Ok(Key::Bytes(bytes))
            }
        }
    }
    pub(super) fn collect(
        self,
        source: &Snapshot,
        scope: Range<u64>,
        progress: Progress<'_>,
    ) -> io::Result<Rows> {
        let width = self.width()?;
        let size = scope.end - scope.start;
        if !size.is_multiple_of(self.size) {
            return Err(io::Error::other(say!(
                "La plage finit par un enregistrement incomplet de {} octet(s)" => "The range ends with an incomplete record ({} B)",
                size % self.size
            )));
        }
        let count = size / self.size;
        if count > MAX_ROWS as u64 {
            return Err(io::Error::other(tr(
                "Limite de 500 000 enregistrements par tri",
            )));
        }
        let mut rows = Rows::default();
        for i in 0..count {
            let at = scope.start + i * self.size;
            if i % 1024 == 0
                || width >= 4096
                || matches!(
                    self.key,
                    KeyType::String {
                        terminated: true,
                        ..
                    }
                )
            {
                check(progress, i, count)?;
            }
            rows.push(at..at + self.size, self.key(source, at, width)?)?;
        }
        Ok(rows)
    }
}
