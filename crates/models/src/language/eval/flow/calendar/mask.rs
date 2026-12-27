//! Only the documented 010 tokens are directives. In particular '%' in a
//! user mask is always literal. The same token stream drives both directions.
use chrono::{
    NaiveDate, NaiveDateTime, NaiveTime, Timelike,
    format::{Parsed, StrftimeItems, parse_and_remainder},
};
use std::fmt::Write as _;

enum Part<'a> {
    Literal(&'a str),
    Directive(&'static str),
    Millis(bool),
}

pub(super) struct Mask<'a> {
    parts: Vec<Part<'a>>,
    clock12: bool,
}

impl<'a> Mask<'a> {
    pub(super) fn new(mut text: &'a str) -> Option<Self> {
        use Part::*;
        let mut parts = Vec::new();
        let mut quoted = false;
        let mut clock12 = false;
        while !text.is_empty() {
            if let Some(tail) = text.strip_prefix("''") {
                parts.push(Literal("'"));
                text = tail;
                continue;
            }
            if let Some(tail) = text.strip_prefix('\'') {
                quoted = !quoted;
                text = tail;
                continue;
            }
            if !quoted
                && let Some((token, spec)) = [
                    ("yyyy", "%Y"),
                    ("yy", "%y"),
                    ("MMMM", "%B"),
                    ("MMM", "%b"),
                    ("MM", "%m"),
                    ("M", "%-m"),
                    ("dddd", "%A"),
                    ("ddd", "%a"),
                    ("dd", "%d"),
                    ("d", "%-d"),
                    ("hh", "%H"),
                    ("h", "%-H"),
                    ("mm", "%M"),
                    ("m", "%-M"),
                    ("ss", "%S"),
                    ("s", "%-S"),
                    ("AP", "%p"),
                    ("ap", "%P"),
                    ("zzz", ""),
                    ("z", ""),
                ]
                .into_iter()
                .find(|(t, _)| text.starts_with(t))
            {
                clock12 |= matches!(token, "AP" | "ap");
                parts.push(if spec.is_empty() {
                    Millis(token == "zzz")
                } else {
                    Directive(spec)
                });
                text = &text[token.len()..];
                continue;
            }
            let (literal, tail) = text.split_at(text.chars().next()?.len_utf8());
            parts.push(Literal(literal));
            text = tail;
        }
        (!quoted).then_some(Self { parts, clock12 })
    }

    fn spec(&self, spec: &'static str) -> &'static str {
        match (self.clock12, spec) {
            (true, "%H") => "%I",
            (true, "%-H") => "%-I",
            _ => spec,
        }
    }

    pub(super) fn format(&self, dt: NaiveDateTime) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Literal(text) => out.push_str(text),
                Part::Directive(spec) => write!(out, "{}", dt.format(self.spec(spec))).unwrap(),
                Part::Millis(padded) => {
                    let width = if *padded { 3 } else { 1 };
                    write!(out, "{:0width$}", dt.nanosecond() / 1_000_000).unwrap();
                }
            }
        }
        out
    }

    pub(super) fn parse(&self, mut text: &str, time_only: bool) -> Option<NaiveDateTime> {
        let mut p = Parsed::new();
        for part in &self.parts {
            match part {
                Part::Literal(literal) => text = text.strip_prefix(literal)?,
                Part::Millis(padded) => {
                    let digits = text.bytes().take(3).take_while(u8::is_ascii_digit).count();
                    if digits == 0 || (*padded && digits != 3) {
                        return None;
                    }
                    p.set_nanosecond(text[..digits].parse::<i64>().ok()? * 1_000_000)
                        .ok()?;
                    text = &text[digits..];
                }
                Part::Directive(spec) => {
                    let spec = self.spec(spec);
                    let width = match spec {
                        "%Y" => 4,
                        "%y" | "%m" | "%d" | "%H" | "%I" | "%M" | "%S" => 2,
                        _ => 0,
                    };
                    if width > 0 && !text.as_bytes().get(..width)?.iter().all(u8::is_ascii_digit) {
                        return None;
                    }
                    text = parse_and_remainder(&mut p, text, StrftimeItems::new(spec)).ok()?;
                }
            }
        }
        if !text.is_empty() || p.second() == Some(60) {
            return None;
        }
        let date = if time_only {
            NaiveDate::from_ymd_opt(1970, 1, 1)?
        } else {
            p.to_naive_date().ok()?
        };
        let time = if p.hour_div_12().is_none()
            && p.hour_mod_12().is_none()
            && p.minute().is_none()
            && p.second().is_none()
            && p.nanosecond().is_none()
        {
            if time_only {
                return None;
            }
            NaiveTime::MIN
        } else {
            if p.minute().is_none() {
                p.set_minute(0).ok()?;
            }
            if p.second().is_none() {
                p.set_second(0).ok()?;
            }
            p.to_naive_time().ok()?
        };
        Some(date.and_time(time))
    }
}
