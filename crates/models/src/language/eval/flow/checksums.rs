//! 010 checksum calls delegate to the same streaming engine as the panel.
//! Identifiers are private to the interpreter, like CHARSET_*.
use super::*;
use crate::language::string::Units;
use hexaforge_core::checksum::{self, Algorithm, Crc, Sum};
use hexaforge_core::say;
use std::ops::Range;

const fn sum(input_bits: u8, output_bits: u8, big: bool) -> Algorithm {
    Algorithm::Sum(Sum {
        input_bits,
        output_bits,
        big,
        fold: false,
        initial: 0,
    })
}

const ALGORITHMS: &[(&str, Algorithm)] = &[
    ("BYTE", sum(8, 64, false)),
    ("SHORT_LE", sum(16, 64, false)),
    ("SHORT_BE", sum(16, 64, true)),
    ("INT_LE", sum(32, 64, false)),
    ("INT_BE", sum(32, 64, true)),
    ("INT64_LE", sum(64, 64, false)),
    ("INT64_BE", sum(64, 64, true)),
    ("SUM8", sum(8, 8, false)),
    ("SUM16", sum(8, 16, false)),
    ("SUM32", sum(8, 32, false)),
    ("SUM64", sum(8, 64, false)),
    ("CRC16", Algorithm::Crc(Crc::ARC)),
    ("CRCCCITT", Algorithm::Crc(Crc::CCITT)),
    ("CRC32", Algorithm::Crc(Crc::ISO)),
    ("ADLER32", Algorithm::Adler32),
    ("MD2", Algorithm::Md2),
    ("MD4", Algorithm::Md4),
    ("MD5", Algorithm::Md5),
    ("RIPEMD160", Algorithm::Ripemd160),
    ("SHA1", Algorithm::Sha1),
    ("SHA256", Algorithm::Sha256),
    ("SHA384", Algorithm::Sha384),
    ("SHA512", Algorithm::Sha512),
    ("TIGER", Algorithm::Tiger),
];

pub(in super::super) fn constant(name: &str) -> Option<i128> {
    let name = name.strip_prefix("CHECKSUM_")?;
    ALGORITHMS
        .iter()
        .position(|(id, _)| *id == name)
        .map(|i| i as i128)
}

fn exclusions(text: &str, base: u64) -> Option<Vec<Range<u64>>> {
    if text.trim().is_empty() {
        return Some(vec![]);
    }
    let address = |s: &str| base.checked_add(hexaforge_editor::number(s.trim()).ok()?);
    text.split(',')
        .map(|piece| {
            let (a, b) = piece.split_once("..").unwrap_or((piece, piece));
            let (first, last) = (address(a)?, address(b)?);
            if first > last {
                return None;
            }
            Some(first..last.checked_add(1)?)
        })
        .collect()
}

impl Engine<'_, '_> {
    pub(super) fn checksum_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let simple = name == "Checksum";
        let array = name.starts_with("ChecksumAlgArray");
        if !(if simple {
            1..=5
        } else if array {
            4..=7
        } else {
            2..=7
        })
        .contains(&args.len())
        {
            return Err(bad());
        }
        let id = self.calculate(&args[0], parent, at)?;
        let Some(&(_, mut algorithm)) = usize::try_from(id).ok().and_then(|i| ALGORITHMS.get(i))
        else {
            return Ok(-1);
        };
        if simple
            && !matches!(
                algorithm,
                Algorithm::Sum(_) | Algorithm::Crc(_) | Algorithm::Adler32
            )
        {
            return Ok(-1);
        }
        let rest = &args[if simple { 1 } else { 2 }..];
        let (source, range, base) = if array {
            let buffer = self.byte_buffer(&rest[0], parent, at)?;
            let n = self.value(&rest[1], parent, at)?;
            match buffer {
                binary::Buffer::Local(data) => {
                    if n > data.len() as u64 {
                        return Ok(-1);
                    }
                    self.budget.charge(at.line, n as usize)?;
                    let bytes = data.into_iter().take(n as usize).map(|v| v as u8).collect();
                    (Snapshot::bytes(bytes), 0..n, 0)
                }
                binary::Buffer::Mapped(source, r) => {
                    if n > r.end - r.start {
                        return Ok(-1);
                    }
                    (source, r.start..r.start + n, r.start)
                }
            }
        } else {
            let mut offsets = [0; 2];
            for (dst, expr) in offsets.iter_mut().zip(rest) {
                *dst = self.value(expr, parent, at)?;
            }
            let Ok(range) = self.tool_range(offsets[0], offsets[1], at) else {
                return Ok(-1);
            };
            (self.source.clone(), range, self.request.range.start)
        };
        let skipped = if !simple && let Some(expr) = rest.get(2) {
            let text = self.string_value(expr, parent, at)?.string();
            self.budget.charge(at.line, text.len() * 32)?;
            let Some(ranges) = exclusions(&text, base) else {
                return Ok(-1);
            };
            ranges
        } else {
            Vec::new()
        };
        let mut custom = [-1; 2];
        for (dst, expr) in custom
            .iter_mut()
            .zip(rest.iter().skip(if simple { 2 } else { 3 }))
        {
            *dst = self.calculate(expr, parent, at)?;
        }
        if let Algorithm::Crc(ref mut crc) = algorithm {
            for (dst, value) in [&mut crc.polynomial, &mut crc.initial]
                .into_iter()
                .zip(custom)
            {
                if value != -1 {
                    let Ok(n) = u64::try_from(value) else {
                        return Ok(-1);
                    };
                    *dst = n;
                }
            }
            if crc.validate().is_err() {
                return Ok(-1);
            }
        }
        self.budget.charge(
            at.line,
            512 + (range.end - range.start).min(128 << 10) as usize,
        )?;
        let mut report = self.budget.operation(at.line, |progress| {
            checksum::calculate(&source, range, &skipped, &[algorithm], progress)
        })?;
        let value = report.values.pop().unwrap();
        if simple {
            return Ok(match value {
                checksum::Value::Number(n, _) => (n as i64).into(),
                _ => -1,
            });
        }
        let dest = &args[1];
        if name.ends_with("Str") {
            let Value::Name(key) = dest else {
                return Err(bad());
            };
            let scope = self.string_scope(key).ok_or_else(bad)?;
            let text = value.format(false).to_ascii_uppercase();
            let units = Units::from_str(&text, false);
            self.assign_checksum_string(scope, key, units, at)?;
            Ok(text.len() as i128)
        } else {
            let bytes = match value {
                checksum::Value::Digest(bytes) => bytes.into_vec(),
                checksum::Value::Number(n, width) => {
                    n.to_be_bytes()[8 - usize::from(width.div_ceil(8))..].to_vec()
                }
            };
            let count = bytes.len();
            self.write_prefix(
                dest,
                Units {
                    wide: false,
                    data: bytes.into_iter().map(u16::from).collect(),
                },
                at,
            )?;
            Ok(count as i128)
        }
    }
}
