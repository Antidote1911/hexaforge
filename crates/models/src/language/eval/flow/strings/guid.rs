use super::*;
use hexaforge_core::language::tr;
use hexaforge_editor::inspector::time::guid;

fn parse(text: &str) -> Option<[u8; 16]> {
    let text = text.strip_prefix('{')?.strip_suffix('}')?;
    if text.len() != 36 || !text.is_ascii() {
        return None;
    }
    let mut bytes = [0; 16];
    let mut tail = text;
    for (i, byte) in bytes.iter_mut().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            tail = tail.strip_prefix('-')?;
        }
        let (pair, rest) = tail.split_at(2);
        if !pair.as_bytes().iter().all(u8::is_ascii_hexdigit) {
            return None;
        }
        *byte = u8::from_str_radix(pair, 16).ok()?;
        tail = rest;
    }
    Some(bytes)
}

impl Engine<'_, '_> {
    pub(in super::super) fn read_guid(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let [source, dest @ Value::Name(name)] = args else {
            return Err(Error::new(
                at.line,
                tr("StringToGUID attend une chaîne et un GUID local"),
            ));
        };
        let bytes = parse(&self.string_value(source, parent, at)?.string());
        if let Some(index) = self.string_scope(name) {
            let item = &self.locals[index].strings[name];
            if item.capacity != Some(16)
                || item.units.wide
                || index < self.protected_scopes
                || self.recorded[item.slot].fixed
            {
                return Err(Error::new(
                    at.line,
                    tr("Tampon modifiable de seize octets attendu"),
                ));
            }
            let Some(mut bytes) = bytes else {
                return Ok(-1);
            };
            if !at.big {
                bytes[..4].reverse();
                bytes[4..6].reverse();
                bytes[6..8].reverse();
            }
            let value = Units {
                wide: false,
                data: bytes.into_iter().map(u16::from).collect(),
            };
            self.write_prefix(dest, value, at)?;
            return Ok(0);
        }
        let target = self.formatted_target(dest, Format::Guid, at)?;
        Ok(self.store_converted(
            target,
            bytes.map(|b| Numeric::unsigned(u128::from_be_bytes(b))),
        ))
    }

    pub(super) fn local_guid(&self, name: &str, at: Place) -> Result<Units> {
        let bad = || Error::new(at.line, tr("GUID ou tableau de seize octets attendu"));
        let (bytes, big) = if let Some(scope) = self.string_scope(name) {
            let item = &self.locals[scope].strings[name];
            if item.capacity != Some(16) || item.units.wide {
                return Err(bad());
            }
            (std::array::from_fn(|i| item.units.data[i] as u8), at.big)
        } else {
            let i = self.local_scope(name).ok_or_else(bad)?;
            let var = &self.locals[i].numbers[name];
            if !matches!(
                scalar(self.resolve(&var.ty, at.line)?, self.request.language),
                Some(Scalar::Format(Format::Guid))
            ) {
                return Err(bad());
            }
            let value = match self.current_value(var) {
                Numeric::Int(n) => n as u128,
                Numeric::Wide(n) => n,
                _ => return Err(bad()),
            };
            (value.to_be_bytes(), true)
        };
        let id = guid(&bytes, big).ok_or_else(bad)?;
        Ok(Units::from_str(&format!("{{{id}}}"), false))
    }
}
