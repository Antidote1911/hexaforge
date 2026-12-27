use super::{Row, raw};
use chrono::{
    DateTime, Utc,
    format::{Item, StrftimeItems},
};

pub use hexaforge_editor::inspector::time::guid;
use hexaforge_editor::inspector::time::{datetime, dos_date, dos_time, filetime, ole};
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
