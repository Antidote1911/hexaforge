use chrono::{DateTime, NaiveDate, NaiveTime, TimeDelta, Utc};

pub fn datetime(seconds: i64, nanos: u32, fmt: &str) -> Option<String> {
    let d = DateTime::<Utc>::from_timestamp(seconds, nanos)?;
    Some(d.format(fmt).to_string())
}
pub fn dos_date(v: u16) -> Option<String> {
    Some(decode_dos_date(v)?.to_string())
}
pub fn decode_dos_date(v: u16) -> Option<NaiveDate> {
    NaiveDate::from_ymd_opt(
        1980 + (v >> 9) as i32,
        ((v >> 5) & 15) as u32,
        (v & 31) as u32,
    )
}
pub fn dos_time(v: u16) -> Option<String> {
    Some(decode_dos_time(v)?.to_string())
}
pub fn decode_dos_time(v: u16) -> Option<NaiveTime> {
    NaiveTime::from_hms_opt(
        (v >> 11) as u32,
        ((v >> 5) & 63) as u32,
        ((v & 31) * 2) as u32,
    )
}
pub const FILETIME_EPOCH_SECONDS: i64 = 11_644_473_600;

pub fn filetime(v: u64, fmt: &str) -> Option<String> {
    Some(decode_filetime(v)?.format(fmt).to_string())
}
pub fn decode_filetime(v: u64) -> Option<chrono::NaiveDateTime> {
    let secs = (v / 10_000_000) as i64 - FILETIME_EPOCH_SECONDS;
    Some(DateTime::from_timestamp(secs, ((v % 10_000_000) * 100) as u32)?.naive_utc())
}
pub fn ole(v: f64, fmt: &str) -> Option<String> {
    Some(decode_ole(v)?.and_utc().format(fmt).to_string())
}
pub fn decode_ole(v: f64) -> Option<chrono::NaiveDateTime> {
    if !v.is_finite() || v <= -657435. || v >= 2958466. {
        return None;
    }
    let fraction = (v.fract().abs() * 86_400_000.).round() as i64;
    let base = NaiveDate::from_ymd_opt(1899, 12, 30)?.and_hms_opt(0, 0, 0)?;
    base.checked_add_signed(TimeDelta::days(v.trunc() as i64))?
        .checked_add_signed(TimeDelta::milliseconds(fraction))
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
