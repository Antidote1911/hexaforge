//! Pattern's packed calendar is a wire format, independent of the host's C ABI.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use jiff::{
    Timestamp,
    civil::DateTime,
    fmt::strtime,
    tz::{AmbiguousOffset, TimeZone},
};

pub(super) const PREFIX: &str = "builtin::std::time::";

fn pack(ts: Timestamp, zone: &TimeZone, big: bool) -> u128 {
    let dt = zone.to_datetime(ts);
    let mut b = [0; 16];
    b[0] = dt.second() as u8;
    b[1] = dt.minute() as u8;
    b[2] = dt.hour() as u8;
    b[3] = dt.day() as u8;
    b[4] = dt.month() as u8 - 1;
    let year = dt.year() - 1900;
    b[5..7].copy_from_slice(&year.to_le_bytes());
    b[7] = dt.weekday().to_sunday_zero_offset() as u8;
    b[8..10].copy_from_slice(&(dt.day_of_year() - 1).to_le_bytes());
    b[10] = zone.to_offset_info(ts).dst().is_dst().into();
    if big {
        b.swap(5, 6);
        b.swap(8, 9);
        u128::from_be_bytes(b)
    } else {
        u128::from_le_bytes(b)
    }
}

fn unpack(value: u128, big: bool) -> Option<(DateTime, i8)> {
    let mut b = if big {
        value.to_be_bytes()
    } else {
        value.to_le_bytes()
    };
    if big {
        b.swap(5, 6);
        b.swap(8, 9);
    }
    let year = i16::from_le_bytes([b[5], b[6]]).checked_add(1900)?;
    let dst = b[10] as i8;
    if b[4] >= 12 || b[7] > 6 || u16::from_le_bytes([b[8], b[9]]) > 365 || !(-1..=1).contains(&dst)
    {
        return None;
    }
    let dt = DateTime::new(
        year,
        b[4] as i8 + 1,
        b[3] as i8,
        b[2] as i8,
        b[1] as i8,
        b[0] as i8,
        0,
    )
    .ok()?;
    Some((dt, dst))
}

fn local_epoch(dt: DateTime, dst: i8, zone: &TimeZone) -> Option<Timestamp> {
    let local = zone.to_ambiguous_timestamp(dt);
    if dst >= 0 && matches!(local.offset(), AmbiguousOffset::Fold { .. }) {
        // The same clock reading occurs twice at the end of summer time.
        let first = local.earlier().ok()?;
        if zone.to_offset_info(first).dst().is_dst() == (dst != 0) {
            return Some(first);
        }
        return local.later().ok();
    }
    local.compatible().ok()
}

fn seconds(n: Numeric) -> Option<Timestamp> {
    let seconds = match n {
        Numeric::Int(n) => i64::try_from(n).ok()?,
        Numeric::Real(n) => n.trunc() as i64,
        Numeric::Wide(_) => return None,
    };
    Timestamp::from_second(seconds).ok()
}

impl Engine<'_, '_> {
    fn calendar(
        &mut self,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<Option<(DateTime, i8)>> {
        let n = match self.numeric(expr, parent, at)? {
            Numeric::Int(n) => n as u128,
            Numeric::Wide(n) => n,
            Numeric::Real(_) => {
                return Err(Error::new(at.line, tr("Date structurée entière attendue")));
            }
        };
        Ok(unpack(n, at.big))
    }

    pub(in super::super) fn format_time(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<String> {
        let [fmt, expr] = args else {
            return Err(Error::new(
                at.line,
                tr("Format et date structurée attendus"),
            ));
        };
        let fmt = self.pattern_string(fmt, parent, at)?;
        if fmt.len() > 1024 {
            return Err(Error::new(at.line, tr("Format de date limité à 1 Kio")));
        }
        let text = self
            .calendar(expr, parent, at)?
            .and_then(|(dt, _)| strtime::format(&fmt, dt).ok())
            .unwrap_or_else(|| "Invalid".into());
        if text.len() > 64 << 10 {
            return Err(Error::new(at.line, tr("Date formatée limitée à 64 Kio")));
        }
        self.budget.charge(at.line, text.len() + 32)?;
        Ok(text)
    }

    pub(super) fn time_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        let value = match (&name[PREFIX.len()..], args) {
            ("epoch", []) => Timestamp::now().as_second(),
            (op @ ("to_utc" | "to_local"), [expr]) => {
                let Some(ts) = seconds(self.numeric(expr, parent, at)?) else {
                    return Ok(Numeric::Int(0));
                };
                let zone = if op == "to_utc" {
                    TimeZone::UTC
                } else {
                    TimeZone::system()
                };
                return Ok(Numeric::unsigned(pack(ts, &zone, at.big)));
            }
            ("to_epoch", [expr]) => self
                .calendar(expr, parent, at)?
                .and_then(|(dt, dst)| local_epoch(dt, dst, &TimeZone::system()))
                .map_or(-1, Timestamp::as_second),
            _ => {
                return Err(Error::new(
                    at.line,
                    say!("Fonction ou arguments non pris en charge « {name} »" => "Unsupported function or arguments “{name}”"),
                ));
            }
        };
        Ok(Numeric::Int(value.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_copies_of_an_autumn_hour_round_trip() {
        let zone = TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        let mut clocks = Vec::new();
        for hour in [0, 1] {
            let ts = DateTime::new(2024, 10, 27, hour, 30, 0, 0)
                .unwrap()
                .to_zoned(TimeZone::UTC)
                .unwrap()
                .timestamp();
            for big in [true, false] {
                let (dt, dst) = unpack(pack(ts, &zone, big), big).unwrap();
                assert_eq!(dt.hour(), 2);
                assert_eq!(dst, 1 - hour);
                assert_eq!(local_epoch(dt, dst, &zone), Some(ts));
                clocks.push(dt);
            }
        }
        assert!(clocks.iter().all(|dt| *dt == clocks[0]));
    }
}
