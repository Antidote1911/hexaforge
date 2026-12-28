//! Civil dates used by the 010 API. GetCurrent* follows the workstation clock.
//! Stored timestamps use the same UTC convention as the inspector.
mod mask;

use super::*;
use crate::language::string::Units;
use chrono::{DateTime, Datelike, NaiveDate, NaiveDateTime, NaiveTime, Timelike};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::inspector::time as inspector;
use mask::Mask;

fn encoding(name: &str) -> Format {
    match name {
        "DosDateToString" | "StringToDosDate" | "GetCurrentDate" | "GetDefaultDateFormat" => {
            Format::Date
        }
        "DosTimeToString" | "StringToDosTime" | "GetCurrentTime" | "GetDefaultTimeFormat" => {
            Format::Time
        }
        "FileTimeToString" | "StringToFileTime" => Format::File,
        "OleTimeToString" | "StringToOleTime" => Format::Ole,
        "TimeTToString" | "StringToTimeT" => Format::Unix,
        _ => Format::Unix64,
    }
}

fn default_mask(kind: Format) -> &'static str {
    match kind {
        Format::Date => "MM/dd/yyyy",
        Format::Time => "hh:mm:ss",
        _ => "MM/dd/yyyy hh:mm:ss",
    }
}

fn decode(kind: Format, n: Numeric) -> Option<NaiveDateTime> {
    let v = match n {
        Numeric::Int(v) => v,
        _ if kind == Format::Ole => return inspector::decode_ole(n.float()),
        _ => return None,
    };
    Some(match kind {
        Format::Date => inspector::decode_dos_date(v.try_into().ok()?)?.and_time(NaiveTime::MIN),
        Format::Time => NaiveDate::from_ymd_opt(1970, 1, 1)?
            .and_time(inspector::decode_dos_time(v.try_into().ok()?)?),
        Format::Unix => DateTime::from_timestamp(i32::try_from(v).ok()?.into(), 0)?.naive_utc(),
        Format::Unix64 => DateTime::from_timestamp(v.try_into().ok()?, 0)?.naive_utc(),
        Format::File => inspector::decode_filetime(v.try_into().ok()?)?,
        Format::Ole => inspector::decode_ole(n.float())?,
        Format::Guid => return None,
    })
}

fn encode(kind: Format, dt: NaiveDateTime) -> Option<Numeric> {
    let epoch = dt.and_utc();
    let seconds = epoch.timestamp();
    Some(Numeric::Int(match kind {
        Format::Date if (1980..=2107).contains(&dt.year()) => {
            (((dt.year() - 1980) as u32) << 9 | dt.month() << 5 | dt.day()).into()
        }
        Format::Time => (dt.hour() << 11 | dt.minute() << 5 | (dt.second() / 2)).into(),
        Format::Unix => i32::try_from(seconds).ok()?.into(),
        Format::Unix64 => seconds.into(),
        Format::File => {
            let ticks = i128::from(seconds + inspector::FILETIME_EPOCH_SECONDS) * 10_000_000
                + i128::from(dt.nanosecond() / 100);
            u64::try_from(ticks).ok()?.into()
        }
        Format::Ole if (100..=9999).contains(&dt.year()) => {
            let day = (dt.date() - NaiveDate::from_ymd_opt(1899, 12, 30)?).num_days();
            let fraction = (dt.time() - NaiveTime::MIN).num_milliseconds() as f64 / 86_400_000.;
            return Some(Numeric::Real(
                day as f64 + if day < 0 { -fraction } else { fraction },
            ));
        }
        _ => return None,
    }))
}

impl Engine<'_, '_> {
    fn calendar_mask(
        &mut self,
        kind: Format,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<String> {
        let text = match args {
            [] => default_mask(kind).to_owned(),
            [expr] => self.string_value(expr, parent, at)?.string(),
            _ => return Err(Error::new(at.line, tr("Un seul format de date attendu"))),
        };
        if text.len() > 1024 {
            return Err(Error::new(at.line, tr("Format de date trop long")));
        }
        self.budget.charge(at.line, 32 * text.len())?;
        Ok(text)
    }

    pub(super) fn format_calendar(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let kind = encoding(name);
        if name.starts_with("GetDefault") && args.is_empty() {
            return Ok(Units::from_str(default_mask(kind), false));
        }
        let (dt, rest) = if name.starts_with("GetCurrent") {
            let now = jiff::Zoned::now();
            let local = now.timestamp().as_millisecond() + i64::from(now.offset().seconds()) * 1000;
            (
                DateTime::from_timestamp_millis(local).map(|d| d.naive_utc()),
                args,
            )
        } else if let [value, rest @ ..] = args
            && !name.starts_with("GetDefault")
        {
            (decode(kind, self.numeric(value, parent, at)?), rest)
        } else {
            return Err(Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            ));
        };
        let dt = dt.ok_or_else(|| {
            Error::data(
                at.line,
                say!("Date invalide pour {name}" => "Invalid date for {name}"),
            )
        })?;
        let mask = self.calendar_mask(kind, rest, parent, at)?;
        let mask =
            Mask::new(&mask).ok_or_else(|| Error::new(at.line, tr("Format de date incomplet")))?;
        Ok(Units::from_str(&mask.format(dt), false))
    }

    pub(super) fn parse_calendar(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let [source, dest, rest @ ..] = args else {
            return Err(Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            ));
        };
        let kind = encoding(name);
        let text = self.string_value(source, parent, at)?.string();
        let target = self.formatted_target(dest, kind, at)?;
        let mask = self.calendar_mask(kind, rest, parent, at)?;
        let value = Mask::new(&mask)
            .and_then(|mask| mask.parse(&text, kind == Format::Time))
            .and_then(|dt| encode(kind, dt));
        Ok(self.store_converted(target, value))
    }
}
