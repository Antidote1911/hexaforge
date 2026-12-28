mod expressions;
use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use unicode_general_category::get_general_category;

fn bad_arguments(name: &str, at: Place) -> Error {
    Error::new(
        at.line,
        say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
    )
}

fn letter(unit: u16, wide: bool, upper: bool) -> u16 {
    // Character functions return exactly one code unit. Preserve surrogates
    // and case mappings that would expand to multiple units.
    if !wide && unit > 127 {
        return unit;
    }
    let Some(c) = char::from_u32(unit.into()) else {
        return unit;
    };
    let mapped = if upper {
        let mut chars = c.to_uppercase();
        chars.next().filter(|_| chars.next().is_none())
    } else {
        let mut chars = c.to_lowercase();
        chars.next().filter(|_| chars.next().is_none())
    };
    mapped
        .and_then(|c| u16::try_from(c as u32).ok())
        .unwrap_or(unit)
}

fn character(name: &str, x: i128) -> i128 {
    let wide = name.ends_with('W');
    let unit = if wide { x as u16 } else { u16::from(x as u8) };
    let base = name.trim_end_matches('W');
    if matches!(base, "ToUpper" | "ToLower") {
        return i128::from(letter(unit, wide, base == "ToUpper"));
    }
    let Some(c) = char::from_u32(unit.into()) else {
        return 0;
    };
    if !wide && !c.is_ascii() {
        return 0;
    }
    let class = get_general_category(c).abbreviation().as_bytes()[0];
    i128::from(match base {
        "IsCharAlpha" => class == b'L',
        "IsCharNum" => class == b'N',
        "IsCharAlphaNum" => matches!(class, b'L' | b'N'),
        "IsCharPunct" => class == b'P',
        "IsCharSymbol" => class == b'S',
        "IsCharWhitespace" => c.is_whitespace(),
        _ => unreachable!(),
    })
}

// Linear-time search on raw code units, including non-Unicode data.
fn find(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    let mut prefix = vec![0; needle.len()];
    let mut matched = 0;
    for i in 1..needle.len() {
        while matched > 0 && needle[i] != needle[matched] {
            matched = prefix[matched - 1];
        }
        if needle[i] == needle[matched] {
            matched += 1;
        }
        prefix[i] = matched;
    }
    matched = 0;
    for (i, &unit) in haystack.iter().enumerate() {
        while matched > 0 && unit != needle[matched] {
            matched = prefix[matched - 1];
        }
        if needle[matched] == unit {
            matched += 1;
        }
        if matched == needle.len() {
            return Some(i + 1 - matched);
        }
    }
    None
}

fn binary_number(s: Units) -> i128 {
    let mut value = 0u64;
    let mut count = 0;
    for &c in &s.data[..s.len()] {
        if c == 32 {
            continue;
        }
        if !matches!(c, 48 | 49) || count == 64 {
            return 0;
        }
        value = (value << 1) | u64::from(c - 48);
        count += 1;
    }
    i128::from(value as i64)
}

fn path_part(name: &str, mut path: Units, include: bool, extension: Option<Units>) -> Units {
    let data = &mut path.data;
    let base = data
        .iter()
        .rposition(|&n| n == 47 || n == 92)
        .map_or(0, |i| i + 1);
    let dot = data[base..]
        .iter()
        .rposition(|&n| n == 46)
        .map_or(data.len(), |i| base + i);
    match name.trim_end_matches('W') {
        "FileNameGetBase" => {
            if !include {
                data.truncate(dot);
            }
            data.drain(..base);
        }
        "FileNameGetExtension" => {
            data.drain(..dot);
        }
        "FileNameGetPath" => data.truncate(if include {
            base
        } else {
            base.saturating_sub(1)
        }),
        "FileNameSetExtension" => {
            let ext = extension.unwrap();
            data.truncate(dot);
            if !ext.data.is_empty() && ext.data[0] != 46 {
                data.push(46);
            }
            data.extend(ext.data);
        }
        _ => unreachable!(),
    }
    path
}

impl Engine<'_, '_> {
    pub(super) fn inspect_text(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || bad_arguments(name, at);
        if name.starts_with("IsChar") || name.starts_with("To") {
            let [value] = args else {
                return Err(bad());
            };
            return Ok(character(name, self.calculate(value, parent, at)?));
        }
        if name.starts_with("RegEx") {
            return self.regex_call(name, args, parent, at);
        }
        if name == "BinaryStrToInt" {
            let [s] = args else {
                return Err(bad());
            };
            return Ok(binary_number(self.string_value(s, parent, at)?));
        }
        if name == "EnumStringToFlags" {
            let [s] = args else {
                return Err(bad());
            };
            let text = self.string_value(s, parent, at)?.string();
            return self.parse_flags(&text, at);
        }
        if name == "StringToGUID" {
            return self.read_guid(args, parent, at);
        }
        if name == "SScanf" {
            return self.scan_text(args, parent, at);
        }
        if name.starts_with("Convert") {
            return self.convert_characters(name, args, parent, at);
        }
        let wide = name.starts_with('W');
        let op = name.trim_start_matches('W');
        let bounded = matches!(op, "Strncmp" | "Strnicmp" | "Memcmp");
        if args.len() != if bounded { 3 } else { 2 } {
            return Err(bad());
        }
        let a = self.string_value(&args[0], parent, at)?;
        if op == "Strchr" {
            let a = a.convert(wide);
            let unit = self.calculate(&args[1], parent, at)?;
            let unit = if wide { unit as u16 } else { unit as u8 as u16 };
            return Ok(a
                .data
                .iter()
                .position(|&c| c == unit)
                .map_or(-1, |i| i as i128));
        }
        let b = self.string_value(&args[1], parent, at)?;
        let n = if bounded {
            usize::try_from(self.value(&args[2], parent, at)?).map_err(|_| bad())?
        } else {
            usize::MAX
        };
        if op == "Memcmp" {
            if a.wide != wide || b.wide != wide || n > a.data.len() || n > b.data.len() {
                return Err(Error::new(
                    at.line,
                    tr("Comparaison hors des limites du tampon"),
                ));
            }
            return Ok(a.data[..n].cmp(&b.data[..n]) as i128);
        }
        let mut a = a.convert(wide);
        let mut b = b.convert(wide);
        if op == "Strstr" {
            self.budget
                .charge(at.line, b.data.len() * size_of::<usize>())?;
            return Ok(find(&a.data, &b.data).map_or(-1, |i| i as i128));
        }
        a.data.truncate(n);
        b.data.truncate(n);
        if matches!(op, "Stricmp" | "Strnicmp") {
            for unit in a.data.iter_mut().chain(&mut b.data) {
                *unit = letter(*unit, wide, false);
            }
        }
        Ok(a.data.cmp(&b.data) as i128)
    }

    pub(super) fn transform_text(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let bad = || bad_arguments(name, at);
        match name {
            "ConvertString" => self.convert_string(args, parent, at),
            "EnumFlagsToString" | "EnumToString" => {
                let [value] = args else {
                    return Err(bad());
                };
                self.enum_string(value, name == "EnumFlagsToString", parent, at)
            }
            "StringToUTF8" | "WStringToUTF8" => {
                let [s] = args else {
                    return Err(bad());
                };
                Ok(self.string_value(s, parent, at)?.convert(false))
            }
            "IntToBinaryStr" => {
                if !(1..=3).contains(&args.len()) {
                    return Err(bad());
                }
                let value = self.calculate(&args[0], parent, at)? as u64;
                let minimum = match args.get(1) {
                    None => 0,
                    Some(n) => self.value(n, parent, at)?,
                };
                if minimum > 8 {
                    return Err(Error::new(at.line, tr("Huit groupes binaires au maximum")));
                }
                let spaces = match args.get(2) {
                    None => true,
                    Some(s) => self.calculate(s, parent, at)? != 0,
                };
                let groups = (64 - value.leading_zeros())
                    .div_ceil(8)
                    .max(1)
                    .max(minimum as u32);
                let bytes = value.to_be_bytes();
                let binary = bytes[8 - groups as usize..]
                    .iter()
                    .map(|b| format!("{b:08b}"))
                    .collect::<Vec<_>>()
                    .join(if spaces { " " } else { "" });
                Ok(Units::from_str(&binary, false))
            }
            n if n.starts_with("FileName") => {
                let wide = name.ends_with('W');
                let operation = name.trim_end_matches('W');
                let valid = match operation {
                    "FileNameSetExtension" => args.len() == 2,
                    "FileNameGetExtension" => args.len() == 1,
                    _ => (1..=2).contains(&args.len()),
                };
                if !valid {
                    return Err(bad());
                }
                let path = self.string_value(&args[0], parent, at)?.convert(wide);
                let (include, ext) = match args.get(1) {
                    None => (true, None),
                    Some(e) if operation == "FileNameSetExtension" => {
                        (true, Some(self.string_value(e, parent, at)?.convert(wide)))
                    }
                    Some(e) => (self.calculate(e, parent, at)? != 0, None),
                };
                Ok(path_part(name, path, include, ext))
            }
            _ => {
                let remove = name.ends_with("Del");
                if !(2..=3).contains(&args.len()) || (remove && args.len() != 3) {
                    return Err(bad());
                }
                let mut s = self
                    .string_value(&args[0], parent, at)?
                    .convert(name.starts_with('W'));
                let start = self.value(&args[1], parent, at)?.min(s.data.len() as u64) as usize;
                let count = match args.get(2) {
                    None => -1,
                    Some(n) => self.calculate(n, parent, at)?,
                };
                let end = if count == -1 && !remove {
                    s.data.len()
                } else {
                    start
                        .saturating_add(usize::try_from(count).map_err(|_| bad())?)
                        .min(s.data.len())
                };
                if remove {
                    s.data.drain(start..end);
                } else {
                    s.data.truncate(end);
                    s.data.drain(..start);
                }
                Ok(s)
            }
        }
    }
}
