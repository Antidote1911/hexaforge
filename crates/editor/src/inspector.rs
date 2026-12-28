pub mod instruction;
pub mod time;

use half::f16;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Bits,
    Hex,
    Uint(usize),
    Int(usize),
    Float(usize),
    Text,
}

use Kind::*;

/// Exact integers and the original floating-point precision for numeric views.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Number {
    Integer(i128),
    Single(f32),
    Double(f64),
}

impl std::fmt::Display for Number {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Integer(v) => write!(f, "{v}"),
            Self::Single(v) => write!(f, "{v:?}"),
            Self::Double(v) => write!(f, "{v:?}"),
        }
    }
}

pub const TYPES: &[(&str, Kind)] = &[
    ("Binaire", Bits),
    ("Hex", Hex),
    ("UInt8", Uint(1)),
    ("Int8", Int(1)),
    ("UInt16", Uint(2)),
    ("Int16", Int(2)),
    ("UInt32", Uint(4)),
    ("Int32", Int(4)),
    ("UInt64", Uint(8)),
    ("Int64", Int(8)),
    ("Float16", Float(2)),
    ("Float32", Float(4)),
    ("Float64", Float(8)),
    ("UTF-8", Text),
];

impl Kind {
    pub fn width(self, data: &[u8]) -> usize {
        match self {
            Bits => 1,
            Hex => data.len().min(4),
            Uint(n) | Int(n) | Float(n) => n,
            Text => data
                .iter()
                .take(24)
                .take_while(|&&v| v >= 32 && v != 127)
                .count(),
        }
    }

    fn raw(self, data: &[u8], big: bool) -> Option<u64> {
        let width = self.width(data);
        if !(1..=8).contains(&width) {
            return None;
        }
        let data = data.get(..width)?;
        let mut buf = [0; 8];
        buf[..width].copy_from_slice(data);
        if big {
            buf[..width].reverse();
        }
        Some(u64::from_le_bytes(buf))
    }

    pub fn number(self, data: &[u8], big: bool) -> Option<Number> {
        let v = self.raw(data, big)?;
        Some(match self {
            Uint(_) => Number::Integer(v.into()),
            Int(width) => {
                let shift = (8 - width) * 8;
                Number::Integer((((v << shift) as i64) >> shift).into())
            }
            Float(2) => Number::Single(f16::from_bits(v as u16).to_f32()),
            Float(4) => Number::Single(f32::from_bits(v as u32)),
            Float(8) => Number::Double(f64::from_bits(v)),
            _ => return None,
        })
    }

    pub fn decode(self, data: &[u8], big: bool) -> Option<String> {
        Some(match self {
            Bits => format!("{:08b}", self.raw(data, big)?),
            Hex => format!("0x{:0n$X}", self.raw(data, big)?, n = 2 * self.width(data)),
            Text => {
                let width = self.width(data);
                if width == 0 {
                    return None;
                }
                std::str::from_utf8(&data[..width]).ok()?.to_owned()
            }
            _ => self.number(data, big)?.to_string(),
        })
    }

    pub fn encode(self, value: &str, width: usize, big: bool) -> io::Result<Vec<u8>> {
        let invalid = || io::Error::other(tr("Valeur invalide ou hors limites pour ce type"));
        if self == Text {
            return (value.len() == width)
                .then(|| value.as_bytes().to_vec())
                .ok_or_else(|| io::Error::other(say!("Le texte doit occuper {width} octets" => "The text must occupy {width} bytes")));
        }
        if !(1..=8).contains(&width) || self.width(&[0; 8][..width]) != width {
            return Err(invalid());
        }
        let s = value.trim();
        let v = match self {
            Bits => u8::from_str_radix(s, 2).map_err(|_| invalid())? as u64,
            Hex => u64::from_str_radix(s.trim_start_matches("0x"), 16).map_err(|_| invalid())?,
            Uint(_) => crate::number(s).map_err(|_| invalid())?,
            Int(_) => {
                let signed = if let Some(v) = s.strip_prefix('-') {
                    -i128::from(crate::number(v)?)
                } else {
                    i128::from(crate::number(s)?)
                };
                let i = i64::try_from(signed).map_err(|_| invalid())?;
                let shift = 64 - width * 8;
                if (i << shift) >> shift != i {
                    return Err(invalid());
                }
                i as u64
            }
            Float(2) => s.parse::<f16>().map_err(|_| invalid())?.to_bits() as u64,
            Float(4) => s.parse::<f32>().map_err(|_| invalid())?.to_bits() as u64,
            Float(8) => s.parse::<f64>().map_err(|_| invalid())?.to_bits(),
            _ => return Err(invalid()),
        };
        if !matches!(self, Int(_)) && width < 8 && v >= (1u64 << (width * 8)) {
            return Err(invalid());
        }
        let mut out = v.to_le_bytes()[..width].to_vec();
        if big {
            out.reverse();
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endian_truncation_and_range_checks() {
        let data = &[0xde, 0xad, 0xbe, 0xef];
        assert_eq!(Hex.decode(data, true).as_deref(), Some("0xDEADBEEF"));
        assert_eq!(Hex.decode(data, false).as_deref(), Some("0xEFBEADDE"));
        assert_eq!(Int(1).decode(&[255], false).as_deref(), Some("-1"));
        assert!(Int(8).decode(data, true).is_none());
        assert!(Uint(1).encode("256", 1, false).is_err());
        assert!(Int(1).encode("-129", 1, true).is_err());
        for &(name, kind) in TYPES {
            for big in [true, false] {
                let b = b"ABCDEFGH";
                let v = kind.decode(b, big).unwrap();
                assert_eq!(
                    kind.encode(&v, kind.width(b), big).unwrap(),
                    b[..kind.width(b)],
                    "{name}"
                );
            }
        }
    }
}
