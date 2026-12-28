use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl Engine<'_, '_> {
    pub(super) fn parse_flags(&mut self, text: &str, at: Place) -> Result<i128> {
        let mut bits = 0u64;
        for term in text.split('|') {
            self.tick(at)?;
            let name = term.trim();
            // The tree prints remaining, unnamed bits in hexadecimal.
            let value = self
                .program
                .constants
                .get(name)
                .and_then(|v| u64::try_from(*v).ok())
                .or_else(|| u64::from_str_radix(name.strip_prefix("0x")?, 16).ok())
                .ok_or_else(|| {
                    Error::data(
                        at.line,
                        say!("Drapeau inconnu · {name}" => "Unknown flag · {name}"),
                    )
                })?;
            bits |= value;
        }
        Ok(i128::from(bits as i64))
    }

    pub(super) fn enum_string(
        &mut self,
        expr: &Value,
        flags: bool,
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let path = self.object_path(expr, parent, at)?;
        let bad = || {
            Error::new(
                at.line,
                tr("Une variable ou une constante d’énumération est attendue"),
            )
        };
        let value = if let Some(i) = self.local_scope(&path) {
            self.current_value(&self.locals[i].numbers[&path])
                .integer(at.line)?
        } else if let Some(value) = self.field_value(&path, at.line)? {
            value
        } else if self.program.constants.contains_key(&path) {
            return Ok(Units::from_str(&path, false));
        } else {
            return Err(bad());
        };
        let ty = self
            .local_type(&path)
            .or_else(|| self.objects.get(&path).map(|v| v.ty.as_str()))
            .ok_or_else(bad)?;
        let ty = self.resolve(ty, at.line)?;
        let Some(Definition::Enum { repr, names }) = self.program.types.get(ty) else {
            return Err(bad());
        };
        if !flags {
            return Ok(Units::from_str(
                names.get(&value).map_or("", String::as_str),
                false,
            ));
        }
        let Some(Scalar::Num(Kind::Uint(n) | Kind::Int(n))) =
            scalar(self.resolve(repr, at.line)?, self.request.language)
        else {
            return Err(bad());
        };
        if n > 8 || names.len() > 128 {
            return Err(Error::new(
                at.line,
                tr("Drapeaux limités à 64 bits et 128 entrées"),
            ));
        }
        let mask = u64::MAX >> (64 - 8 * n);
        let text = self.flag_text(names, value as u64 & mask, mask, at.line)?;
        Ok(Units::from_str(&text, false))
    }
}
