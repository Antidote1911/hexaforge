use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl Engine<'_, '_> {
    pub(in super::super) fn write_prefix(
        &mut self,
        destination: &Value,
        src: Units,
        at: Place,
    ) -> Result<()> {
        let bad = || {
            Error::new(
                at.line,
                tr("Tampon local de largeur et de taille compatibles attendu"),
            )
        };
        let Value::Name(key) = destination else {
            return Err(bad());
        };
        let i = self.string_scope(key).ok_or_else(bad)?;
        let variable = &self.locals[i].strings[key];
        let (slot, capacity) = (variable.slot, variable.capacity);
        if i < self.protected_scopes || self.recorded[slot].fixed {
            return Err(Error::new(at.line, tr("Tampon protégé en écriture")));
        }
        if capacity.is_none() || variable.units.wide != src.wide {
            return Err(bad());
        }
        let mut units = variable.units.clone();
        units
            .data
            .get_mut(..src.data.len())
            .ok_or_else(bad)?
            .copy_from_slice(&src.data);
        let value = self.store_string(units, capacity, slot, at.line)?;
        self.locals[i].strings.get_mut(key).unwrap().units = value;
        Ok(())
    }

    // All writes go through a local variable, never a field of the input.
    // Evaluate the source first to support overlap and commit in one step.
    pub(in super::super) fn write_buffer(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let destination = if name == "ConvertDataToBytes" {
            args.split_last()
        } else {
            args.split_first()
        };
        let Some((Value::Name(key), rest)) = destination else {
            return Err(bad());
        };
        let i = self
            .string_scope(key)
            .ok_or_else(|| Error::new(at.line, tr("Tampon local modifiable attendu")))?;
        let variable = &self.locals[i].strings[key];
        let (slot, capacity, wide) = (variable.slot, variable.capacity, variable.units.wide);
        if i < self.protected_scopes || self.recorded[slot].fixed {
            return Err(Error::new(at.line, tr("Tampon protégé en écriture")));
        }
        if wide != (name.starts_with('W') || name == "TextReadLineW") {
            return Err(Error::new(
                at.line,
                tr("Largeur de caractère incompatible avec le tampon"),
            ));
        }
        let op = name.trim_start_matches('W');
        let mut count = 0;
        let bound = || Error::new(at.line, tr("Opération hors des limites du tampon"));
        let number = |engine: &mut Self, v: &Value| {
            usize::try_from(engine.value(v, parent, at)?).map_err(|_| bound())
        };
        let mut data = match (op, rest) {
            ("ConvertDataToBytes", [value]) if capacity.is_some() => {
                let (kind, n) = self.typed_numeric(value, parent, at, false)?;
                let bytes = n.encode(kind, at.big, at.line)?;
                count = bytes.len() as i128;
                let mut dst = self.locals[i].strings[key].units.clone();
                let out = dst.data.get_mut(..bytes.len()).ok_or_else(bound)?;
                for (unit, byte) in out.iter_mut().zip(bytes) {
                    *unit = byte.into();
                }
                dst
            }
            ("TextReadLine" | "TextReadLineW", [row, max, options @ ..]) if options.len() <= 1 => {
                let row = self.calculate(row, parent, at)?;
                let max = number(self, max)?;
                let include = match options.first() {
                    Some(arg) => self.calculate(arg, parent, at)? != 0,
                    None => true,
                };
                let data = self.text_read(row, max, include, wide, at)?;
                count = data.data.len() as i128;
                data
            }
            ("Strcpy" | "Strcat", [s]) | ("Strncpy", [s, _]) => {
                let mut src = self.string_value(s, parent, at)?.convert(wide);
                if op == "Strncpy" {
                    src.data.truncate(number(self, &rest[1])?);
                }
                if op == "Strcat" {
                    let mut dst = self.locals[i].strings[key].units.clone().convert(wide);
                    dst.data.extend(src.data);
                    dst
                } else {
                    src
                }
            }
            ("SPrintf", [_, ..]) => {
                let value = self.format_string(rest, parent, at)?.convert(false);
                count = value.len() as i128;
                value
            }
            ("ReadBytes", [position, n]) => {
                let loc = self.read_location(position, parent, at)?;
                let n = number(self, n)?;
                let mut dst = self.locals[i].strings[key].units.clone();
                let out = dst.data.get_mut(..n).ok_or_else(bound)?;
                let bytes = self.bytes(loc, n as u64)?;
                for (unit, b) in out.iter_mut().zip(bytes) {
                    *unit = b.into();
                }
                dst
            }
            ("Memset", [value, n]) => {
                let c = self.calculate(value, parent, at)?;
                let n = number(self, n)?;
                let mut dst = self.locals[i].strings[key].units.clone();
                dst.data.get_mut(..n).ok_or_else(bound)?.fill(if wide {
                    c as u16
                } else {
                    c as u8 as u16
                });
                dst
            }
            ("Memcpy", [src, n, offsets @ ..]) if offsets.len() <= 2 => {
                let src = self.string_value(src, parent, at)?;
                if src.wide != wide {
                    return Err(bad());
                }
                let n = number(self, n)?;
                let to = offsets
                    .first()
                    .map(|v| number(self, v))
                    .transpose()?
                    .unwrap_or_default();
                let from = offsets
                    .get(1)
                    .map(|v| number(self, v))
                    .transpose()?
                    .unwrap_or_default();
                let mut dst = self.locals[i].strings[key].units.clone();
                let input = src
                    .data
                    .get(from..)
                    .and_then(|s| s.get(..n))
                    .ok_or_else(bound)?;
                dst.data
                    .get_mut(to..)
                    .and_then(|s| s.get_mut(..n))
                    .ok_or_else(bound)?
                    .copy_from_slice(input);
                dst
            }
            _ => return Err(bad()),
        };
        if capacity.is_none()
            && matches!(
                op,
                "Memcpy" | "Memset" | "ReadBytes" | "TextReadLine" | "TextReadLineW"
            )
        {
            // Dynamic strings must keep their allocation after a raw copy,
            // including any bytes beyond an embedded NUL.
            if data.data.last() != Some(&0) {
                data.data.push(0);
            }
            let limit = self.budget.limits.value_bytes.min(65536) / data.width();
            if data.data.len() > limit + 1 {
                return Err(bound());
            }
            self.budget.charge(at.line, data.data.len() * 10 + 2)?;
            self.recorded[slot].text = Some(format!("{:?}", data.string()));
        } else {
            data = self.store_string(data, capacity, slot, at.line)?;
        }
        self.locals[i].strings.get_mut(key).unwrap().units = data;
        Ok(count)
    }
}

impl Engine<'_, '_> {
    pub(in super::super) fn assign_checksum_string(
        &mut self,
        scope: usize,
        key: &str,
        mut units: Units,
        at: Place,
    ) -> Result<()> {
        let var = &self.locals[scope].strings[key];
        if var.units.wide {
            return Err(Error::new(
                at.line,
                tr("Chaîne étroite attendue pour l’empreinte"),
            ));
        }
        if var.capacity.is_some() {
            units.data.push(0);
            self.write_prefix(&Value::Name(key.to_owned()), units, at)
        } else {
            self.assign_string(scope, key, &Value::Literal(units), "", at)
        }
    }
}
