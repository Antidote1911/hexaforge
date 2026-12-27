use super::{Kind, Value, tr};
use Kind::*;

pub(super) fn scalar(kind: Kind, a: i128, b: i128) -> Result<i128, String> {
    match kind {
        Add => a.checked_add(b),
        Sub => a.checked_sub(b),
        Mul => a.checked_mul(b),
        Div | Mod if b == 0 => return Err(tr("Division par zéro.").into()),
        Div => a.checked_div(b),
        Mod => a.checked_rem(b),
        Equal => Some((a == b) as i128),
        Greater => Some((a > b) as i128),
        Less => Some((a < b) as i128),
        LogicAnd => Some((a != 0 && b != 0) as i128),
        LogicOr => Some((a != 0 || b != 0) as i128),
        LogicNot => Some((a == 0) as i128),
        _ => return Err(tr("Opération entière attendue dans la boucle.").into()),
    }
    .ok_or_else(|| tr("Dépassement d’entier signé sur 128 bits.").into())
}

pub(super) fn statistic(kind: Kind, bytes: &[u8]) -> Result<f64, String> {
    if bytes.is_empty() {
        return Err(tr("Tampon vide").into());
    }
    if kind == Average {
        return Ok(bytes.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / bytes.len() as f64);
    }
    let mut counts = [0usize; 256];
    for &v in bytes {
        counts[v as usize] += 1;
    }
    let middle = |i| {
        let mut total = 0;
        for (v, &count) in counts.iter().enumerate() {
            total += count;
            if total > i {
                return v as f64;
            }
        }
        unreachable!()
    };
    Ok((middle((bytes.len() - 1) / 2) + middle(bytes.len() / 2)) * 0.5)
}

// Buffer bit 0 is the least significant bit of the first byte.
// A displacement of N bits always takes one pass over the buffer.
fn shift(src: &[u8], bits: u64, left: bool) -> Vec<u8> {
    let mut out = vec![0; src.len()];
    if bits >= src.len() as u64 * 8 {
        return out;
    }
    let bytes = bits as usize / 8;
    let rest = bits % 8;
    for i in 0..src.len() - bytes {
        if left {
            out[i + bytes] |= src[i] << rest;
            if rest != 0 && i + bytes + 1 < src.len() {
                out[i + bytes + 1] |= src[i] >> (8 - rest);
            }
        } else {
            out[i] |= src[i + bytes] >> rest;
            if rest != 0 && i > 0 {
                out[i - 1] |= src[i + bytes] << (8 - rest);
            }
        }
    }
    out
}

pub(super) fn bits(kind: Kind, a: &[Value]) -> Result<Vec<u8>, String> {
    let src = a[0].bytes()?;
    Ok(match kind {
        ShiftLeft | ShiftRight => shift(src, a[1].unsigned()?, kind == ShiftLeft),
        BitReverse => src.iter().rev().map(|v| v.reverse_bits()).collect(),
        BitNot => src.iter().map(|v| !v).collect(),
        _ => src
            .iter()
            .zip(a[1].bytes()?)
            .map(|(&l, &r)| match kind {
                ByteAdd => l.wrapping_add(r),
                BitAnd => l & r,
                BitOr => l | r,
                BitXor => l ^ r,
                _ => unreachable!(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Value::{Bytes, Num};

    #[test]
    fn arithmetic_and_conditions_handle_zero_signs_and_the_i128_boundaries() {
        for (op, a, b, want) in [
            (Add, 3, -4, -1),
            (Sub, 3, -4, 7),
            (Mul, 3, -4, -12),
            (Div, -13, 4, -3),
            (Mod, -13, 4, -1),
            (Equal, 4, 4, 1),
            (Less, 4, 4, 0),
            (Greater, 4, -4, 1),
            (LogicOr, 0, -1, 1),
            (LogicAnd, 3, 0, 0),
            (LogicNot, 0, 0, 1),
            (LogicNot, -1, 0, 0),
        ] {
            assert_eq!(scalar(op, a, b).unwrap(), want);
        }
        for (op, a, b) in [
            (Add, i128::MAX, 1),
            (Sub, i128::MIN, 1),
            (Mul, i128::MIN, -1),
            (Div, 1, 0),
            (Mod, 1, 0),
            (Div, i128::MIN, -1),
            (Mod, i128::MIN, -1),
        ] {
            assert!(scalar(op, a, b).is_err());
        }
    }

    #[test]
    fn byte_statistics_preserve_fractional_medians() {
        assert_eq!(statistic(Median, &[7, 4, 4, 10]).unwrap(), 5.5);
        assert_eq!(statistic(Median, &[7, 4, 4]).unwrap(), 4.);
        assert_eq!(statistic(Average, &[7, 4, 4, 10]).unwrap(), 6.25);
        assert!(statistic(Average, &[]).is_err());
        assert!(statistic(Median, &[]).is_err());
    }

    #[test]
    fn shifts_match_integer_operations_across_byte_boundaries() {
        for n in 0..=72 {
            let v = 0xFF00_80FD_1282_8309u64;
            let input = v.to_le_bytes();
            assert_eq!(
                shift(&input, n, true),
                v.checked_shl(n as u32).unwrap_or(0).to_le_bytes()
            );
            assert_eq!(
                shift(&input, n, false),
                v.checked_shr(n as u32).unwrap_or(0).to_le_bytes()
            );
        }
        assert_eq!(shift(&[1, 2], u64::MAX, false), [0, 0]);
        assert!(bits(ShiftLeft, &[Bytes(vec![1].into()), Num(-1)]).is_err());
    }

    #[test]
    fn byte_operations_zip_to_the_shorter_length_and_reverse_bits_across_the_buffer() {
        let a = [
            Bytes(vec![0x81, 0xff, 1].into()),
            Bytes(vec![0x45, 1].into()),
        ];
        for (kind, want) in [
            (ByteAdd, [0xC6, 0]),
            (BitAnd, [1, 1]),
            (BitOr, [0xC5, 0xff]),
            (BitXor, [0xC4, 0xfe]),
        ] {
            assert_eq!(bits(kind, &a).unwrap(), want);
        }
        assert_eq!(bits(BitReverse, &a).unwrap(), [0x80, 0xff, 0x81]);
        assert_eq!(bits(BitNot, &a).unwrap(), [0x7e, 0, 0xfe]);
    }
}
