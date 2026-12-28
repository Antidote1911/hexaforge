use super::*;
use hexaforge_core::language::tr;

const LIMIT: usize = 512 * 1024;

fn regex_match(
    units: Units,
    pattern: &str,
    start: usize,
) -> std::result::Result<Option<(usize, usize)>, regex::Error> {
    if units.wide {
        let regex = regex::RegexBuilder::new(pattern)
            .size_limit(LIMIT)
            .dfa_size_limit(LIMIT)
            .build()?;
        let text = units.string();
        let mut offset = 0;
        let mut n = 0;
        for c in text.chars() {
            if n >= start {
                break;
            }
            n += c.len_utf16();
            offset += c.len_utf8();
        }
        if n != start {
            return Ok(None);
        }
        Ok(regex.find_at(&text, offset).map(|m| {
            (
                text[..m.start()].encode_utf16().count(),
                m.as_str().encode_utf16().count(),
            )
        }))
    } else {
        let regex = regex::bytes::RegexBuilder::new(pattern)
            .unicode(false)
            .size_limit(LIMIT)
            .dfa_size_limit(LIMIT)
            .build()?;
        let bytes: Vec<u8> = units.data.into_iter().map(|n| n as u8).collect();
        if start > bytes.len() {
            return Ok(None);
        }
        Ok(regex.find_at(&bytes, start).map(|m| (m.start(), m.len())))
    }
}

impl Engine<'_, '_> {
    pub(super) fn regex_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let search = name.starts_with("RegExSearch");
        let wide = name.ends_with('W');
        if !(if search { 3..=4 } else { 2..=2 }).contains(&args.len()) {
            return Err(bad_arguments(name, at));
        }
        let input = self.string_value(&args[0], parent, at)?.convert(wide);
        let expr = self.string_value(&args[1], parent, at)?.string();
        let output = if search {
            let Value::Name(key) = &args[2] else {
                return Err(bad_arguments(name, at));
            };
            let (i, key) = self.target(key).ok_or_else(|| {
                Error::new(
                    at.line,
                    tr("Variable entière locale attendue pour la taille"),
                )
            })?;
            let local = &self.locals[i].numbers[&key];
            if i < self.protected_scopes || local.fixed || (self.writing && i == 0 && key == "this")
            {
                return Err(Error::new(
                    at.line,
                    tr("Taille de correspondance protégée en écriture"),
                ));
            }
            Some((i, key))
        } else {
            None
        };
        let at_unit = match args.get(3) {
            Some(n) => {
                usize::try_from(self.value(n, parent, at)?).map_err(|_| bad_arguments(name, at))?
            }
            None => 0,
        };
        let pattern = if search {
            expr
        } else {
            format!(r"\A(?:{expr})\z")
        };
        self.budget
            .charge(at.line, 1024 + pattern.len() * 16 + input.data.len() * 4)?;
        let found = regex_match(input, &pattern, at_unit);
        self.budget
            .check(at.line, at.pos.saturating_sub(self.base(at)))?;
        let Some((i, key)) = output else {
            return Ok(found.map_or(-1, |m| i128::from(m.is_some())));
        };
        let (index, len) = match found {
            Ok(Some((n, len))) => (n as i128, len as i128),
            Ok(None) => (-1, 0),
            Err(_) => (-2, 0),
        };
        let size = self.cast(&self.locals[i].numbers[&key].ty, len, at.line)?;
        let local = self.locals[i].numbers.get_mut(&key).unwrap();
        local.value = Numeric::Int(size);
        self.recorded[local.slot].value = size;
        Ok(index)
    }
}
