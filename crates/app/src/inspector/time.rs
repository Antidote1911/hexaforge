use super::{Row, raw};
use chrono::{
    DateTime, NaiveDate, NaiveTime, TimeDelta, Utc,
    format::{Item, StrftimeItems},
};

fn datetime(seconds: i64, nanos: u32, fmt: &str) -> Option<String> {
    let d = DateTime::<Utc>::from_timestamp(seconds, nanos)?;
    Some(d.format(fmt).to_string())
}
fn dos_date(v: u16) -> Option<String> {
    let d = NaiveDate::from_ymd_opt(
        1980 + (v >> 9) as i32,
        ((v >> 5) & 15) as u32,
        (v & 31) as u32,
    )?;
    Some(d.to_string())
}
fn dos_time(v: u16) -> Option<String> {
    let t = NaiveTime::from_hms_opt(
        (v >> 11) as u32,
        ((v >> 5) & 63) as u32,
        ((v & 31) * 2) as u32,
    )?;
    Some(t.to_string())
}
fn filetime(v: u64, fmt: &str) -> Option<String> {
    let secs = (v / 10_000_000) as i64 - 11_644_473_600;
    datetime(secs, ((v % 10_000_000) * 100) as u32, fmt)
}
fn ole(v: f64, fmt: &str) -> Option<String> {
    if !v.is_finite() || v <= -657435. || v >= 2958466. {
        return None;
    }
    let fraction = (v.fract().abs() * 86_400_000.).round() as i64;
    let base = NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    let value = base
        .checked_add_signed(TimeDelta::days(v.trunc() as i64))?
        .checked_add_signed(TimeDelta::milliseconds(fraction))?;
    Some(value.and_utc().format(fmt).to_string())
}
pub fn guid(data: &[u8], big: bool) -> Option<String> {
    let mut b: [u8; 16] = data.get(..16)?.try_into().ok()?;
    if !big {
        b[..4].reverse();
        b[4..6].reverse();
        b[6..8].reverse();
    }
    let mut s = String::new();
    use std::fmt::Write as _;
    for (i, v) in b.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            s.push('-');
        }
        write!(s, "{v:02X}").ok()?;
    }
    Some(s)
}
pub fn valid(fmt: &str) -> bool {
    use std::fmt::Write as _;
    fmt.len() <= 96
        && !StrftimeItems::new(fmt).any(|item| matches!(item, Item::Error))
        && write!(String::new(), "{}", DateTime::<Utc>::UNIX_EPOCH.format(fmt)).is_ok()
}
pub fn rows(data: &[u8], big: bool, format: &str) -> Vec<Row> {
    let fmt = if format.is_empty() || !valid(format) {
        "%Y-%m-%d %H:%M:%S%.f"
    } else {
        format
    };
    let short = raw(data, 2, big).map(|v| v as u16);
    let word = raw(data, 4, big);
    let long = raw(data, 8, big);
    vec![
        Row::new("Date DOS", 2, short.and_then(dos_date)),
        Row::new("Heure DOS", 2, short.and_then(dos_time)),
        Row::new(
            "DOS",
            4,
            word.and_then(|v| {
                Some(format!(
                    "{} {}",
                    dos_date((v >> 16) as u16)?,
                    dos_time(v as u16)?
                ))
            }),
        ),
        Row::new(
            "Unix 32",
            4,
            word.and_then(|v| datetime(v as i32 as i64, 0, fmt)),
        ),
        Row::new("Unix 64", 8, long.and_then(|v| datetime(v as i64, 0, fmt))),
        Row::new("FILETIME", 8, long.and_then(|v| filetime(v, fmt))),
        Row::new("OLETIME", 8, long.and_then(|v| ole(f64::from_bits(v), fmt))),
    ]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn epoch_dates_leap_days_and_mixed_endian_identifiers() {
        assert_eq!(
            dos_date((44 << 9) | (2 << 5) | 29).as_deref(),
            Some("2024-02-29")
        );
        assert!(dos_date((43 << 9) | (2 << 5) | 29).is_none());
        assert_eq!(
            dos_time((23 << 11) | (59 << 5) | 29).as_deref(),
            Some("23:59:58")
        );
        assert!(dos_time(31).is_none());
        assert_eq!(
            filetime(116444736000000001, "%s.%f").as_deref(),
            Some("0.000000100")
        );
        assert_eq!(ole(-1.25, "%F %T").as_deref(), Some("1899-12-29 06:00:00"));
        assert!(ole(f64::NAN, "%F").is_none());
        assert!(!valid("%Q"));
        assert_eq!(
            guid(&(0..16).collect::<Vec<_>>(), false).as_deref(),
            Some("03020100-0504-0706-0809-0A0B0C0D0E0F")
        );
        assert!(guid(&[0; 15], true).is_none());
        let signed = rows(&[255; 8], true, "%s");
        assert_eq!(signed[3].value.as_deref(), Some("-1"));
        assert_eq!(signed[4].value.as_deref(), Some("-1"));
    }
}
