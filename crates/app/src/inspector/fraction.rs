use super::raw;

pub(super) fn fp24(v: u64) -> String {
    let sign = if v & (1 << 23) != 0 { "-" } else { "" };
    let e = ((v >> 16) & 127) as i32;
    let f = (v & 65535) as f32 / 65536.;
    match e {
        127 if f != 0. => "NaN".into(),
        127 => format!("{sign}∞"),
        0 => format!("{sign}{:?}", f * 2.0f32.powi(-62)),
        _ => format!("{sign}{:?}", (1. + f) * 2.0f32.powi(e - 63)),
    }
}
/// Format a binary fraction exactly using long division. The remainder is
/// always below 2^63, including for the least significant bit of an x87 value.
fn decimal(n: u128, fraction: u8) -> String {
    let mut s = (n >> fraction).to_string();
    let divisor = 1u128 << fraction;
    let mut r = n % divisor;
    if r > 0 {
        s.push('.');
        while r > 0 {
            r *= 10;
            s.push((b'0' + (r / divisor) as u8) as char);
            r %= divisor;
        }
    }
    s
}
pub(super) fn fixed(
    bytes: &[u8],
    big: bool,
    total: u8,
    fraction: u8,
    signed: bool,
) -> Option<String> {
    if !(1..=64).contains(&total) || fraction >= total {
        return None;
    }
    let v = raw(bytes, total.div_ceil(8) as usize, big)? as i128;
    let mask = (1i128 << total) - 1;
    let mut value = v & mask;
    if signed && value & (1 << (total - 1)) != 0 {
        value -= 1i128 << total;
    }
    Some(format!(
        "{}{}",
        if value < 0 { "-" } else { "" },
        decimal(value.unsigned_abs(), fraction)
    ))
}
pub(super) fn extended(data: &[u8], big: bool) -> Option<String> {
    let mut little: [u8; 10] = data.get(..10)?.try_into().ok()?;
    if big {
        little.reverse();
    }
    let sign = if little[9] & 128 != 0 { "-" } else { "" };
    let exp = (u16::from_le_bytes([little[8], little[9]]) & 0x7fff) as i32;
    let significand = raw(&little, 8, false)?;
    let explicit = significand >> 63;
    let fraction = significand & !(1 << 63);
    if exp != 0 && explicit == 0 {
        return None;
    }
    if exp == 32767 {
        return Some(if fraction == 0 {
            format!("{sign}∞")
        } else {
            "NaN".into()
        });
    }
    if significand == 0 {
        return Some(format!("{sign}0"));
    }
    let e = exp.max(1) - 16383;
    // Keep an exact hexadecimal exponent for values outside the range
    // of the compact decimal representation.
    let magnitude = match e {
        0..=63 if significand.trailing_zeros() as i32 + e >= 39 => {
            decimal(significand.into(), (63 - e) as u8)
        }
        64..=96 => ((significand as u128) << (e - 63)).to_string(),
        -24..=-1 if significand.trailing_zeros() as i32 >= -e => {
            decimal((significand >> -e).into(), 63)
        }
        _ => format!("0x{explicit}.{:016X}p{e:+}", fraction << 1),
    };
    Some(format!("{sign}{magnitude}"))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_binary_fractions_and_fp24() {
        assert_eq!(fixed(&[0x80, 0xfe], false, 16, 8, true).unwrap(), "-1.5");
        assert_eq!(fixed(&[0xfe, 0x80], true, 16, 8, false).unwrap(), "254.5");
        assert_eq!(
            fixed(&u64::MAX.to_le_bytes(), false, 64, 0, false).unwrap(),
            u64::MAX.to_string()
        );
        assert_eq!(fixed(&[255], false, 5, 4, true).unwrap(), "-0.0625");
        assert_eq!(fp24(0x3f8000), "1.5");
        assert_eq!(fp24(0x7f0001), "NaN");
        assert_eq!(fp24(0xbf0000), "-1.0");
        assert_eq!(fp24(1).parse::<f32>().unwrap(), 2.0f32.powi(-78));
    }
    #[test]
    fn x87_extended_retains_exponent_and_all_significand_bits() {
        let mut bytes = [0, 0, 0, 0, 0, 0, 0, 0xc0, 0xff, 0x3f];
        assert_eq!(extended(&bytes, false).unwrap(), "1.5");
        bytes[0] = 1;
        assert_eq!(extended(&bytes, false).unwrap(), "0x1.8000000000000002p+0");
        bytes.reverse();
        assert_eq!(extended(&bytes, true).unwrap(), "0x1.8000000000000002p+0");
        bytes = [0; 10];
        bytes[0] = 1;
        assert_eq!(
            extended(&bytes, false).unwrap(),
            "0x0.0000000000000002p-16382"
        );
        bytes[8] = 1;
        assert!(extended(&bytes, false).is_none());
    }
}
