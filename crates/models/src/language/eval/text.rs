use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::text::{Decoder, Encoding};

impl Engine<'_, '_> {
    // A Pattern char always occupies a byte. Only an unsized array scans
    // for an aligned terminator in the encoding of the model.
    fn pattern_text(&mut self, field: &mut Field, at: Place, count: Option<u64>) -> Result<()> {
        let cap = self.budget.limits.value_bytes.min(65536) as u64;
        let encoding = self.program.pragmas.encoding.unwrap_or(Encoding::Utf8);
        let width = match encoding {
            Encoding::Utf16Le | Encoding::Utf16Be => 2,
            Encoding::Utf32Le | Encoding::Utf32Be => 4,
            _ => 1,
        };
        let bytes = if let Some(n) = count {
            if n > cap {
                return Err(Error::new(at.line, tr("Chaîne trop longue")));
            }
            self.bytes(at, n)?
        } else {
            let mut bytes = Vec::new();
            loop {
                let offset = bytes.len() as u64;
                if offset + width > self.program.pragmas.array {
                    return Err(Error::new(
                        at.line,
                        tr("Nombre d’éléments supérieur à array_limit"),
                    ));
                }
                if offset.is_multiple_of(256) {
                    self.budget
                        .check(at.line, at.pos.saturating_sub(self.base(at)) + offset)?;
                }
                let pos = self.checked(at, offset)?;
                let unit = self.bytes(Place { pos, ..at }, width)?;
                let last = unit.iter().all(|&b| b == 0);
                if !last && offset + width > cap {
                    return Err(Error::new(
                        at.line,
                        tr("Chaîne sans terminaison dans la limite autorisée"),
                    ));
                }
                bytes.extend_from_slice(&unit);
                if last {
                    break;
                }
            }
            bytes
        };
        field.range.end = at.pos + bytes.len() as u64;
        self.budget
            .charge(at.line, 10 * bytes.len() + 96 + field.path.len())?;
        let source = Snapshot::bytes(bytes);
        let failure = |e: std::io::Error| Error::new(at.line, e.to_string());
        let mut decoder = Decoder::new(&source, 0..source.len(), encoding).map_err(failure)?;
        let mut text = String::new();
        while let Some(c) = decoder.display_char().map_err(failure)? {
            if c == '\0' {
                break;
            }
            text.push(c);
        }
        field.value = format!("{text:?}");
        field.color = [186, 214, 138];
        Ok(())
    }

    pub(super) fn text(
        &mut self,
        f: &mut Field,
        at: Place,
        count: Option<u64>,
        wide: bool,
        single: bool,
    ) -> Result<()> {
        if self.request.language == Language::Pattern {
            return self.pattern_text(f, at, count);
        }
        let cap = self.budget.limits.value_bytes.min(65536) as u64;
        let width = if wide { 2 } else { 1 };
        let decode = |bytes: &[u8]| match (wide, at.big) {
            (false, _) => u16::from(bytes[0]),
            (true, true) => u16::from_be_bytes([bytes[0], bytes[1]]),
            (true, false) => u16::from_le_bytes([bytes[0], bytes[1]]),
        };
        let mut units = Units {
            wide,
            data: Vec::new(),
        };
        if let Some(n) = count {
            if n > cap / width {
                return Err(Error::new(at.line, tr("Chaîne trop longue")));
            }
            let bytes = self.bytes(at, n * width)?;
            units
                .data
                .extend(bytes.chunks_exact(width as usize).map(decode));
        } else {
            // Read only through the terminator. A mapped document can have a
            // gap immediately after it, even inside a nominally valid range.
            for i in 0..=cap / width {
                if i.is_multiple_of(256) {
                    self.budget
                        .check(at.line, at.pos.saturating_sub(self.base(at)) + i * width)?;
                }
                let pos = self.checked(at, i * width)?;
                let v = decode(&self.bytes(Place { pos, ..at }, width)?);
                if v != 0 && i == cap / width {
                    return Err(Error::new(
                        at.line,
                        tr("Chaîne sans terminaison dans la limite autorisée"),
                    ));
                }
                units.data.push(v);
                if v == 0 {
                    break;
                }
            }
        }
        f.range.end += units.data.len() as u64 * width;
        self.budget
            .charge(at.line, 10 * units.data.len() + 96 + f.path.len())?;
        f.value = format!("{:?}", units.string());
        f.color = [186, 214, 138];
        if single {
            let v = i128::from(units.data[0]);
            f.integer = Some(v);
            self.values.insert(f.path.clone(), v);
        } else {
            self.strings.insert(f.path.clone(), units);
        }
        Ok(())
    }
}

impl Engine<'_, '_> {
    pub(super) fn read_location(
        &mut self,
        offset: &Value,
        parent: &str,
        at: Place,
    ) -> Result<Place> {
        let relative = self.value(offset, parent, at)?;
        let at = self.current_place(at);
        let pos = self
            .base(at)
            .checked_add(relative)
            .filter(|&p| p >= at.lower && p <= at.upper)
            .ok_or_else(|| Error::new(at.line, tr("Adresse de lecture hors limites")))?;
        Ok(Place { pos, ..at })
    }

    /// The length variants include the terminating unit when it was actually
    /// read. The other functions return just the text, without advancing FTell.
    pub(super) fn read_text(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let line = name.ends_with("Line");
        let wide = name.starts_with("ReadW");
        let length = name.ends_with("Length");
        if args.is_empty() || args.len() > if name == "ReadLine" { 3 } else { 2 } {
            return Err(Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            ));
        }
        let mut loc = self.read_location(&args[0], parent, at)?;
        let max = match args
            .get(1)
            .map(|arg| self.calculate(arg, parent, at))
            .transpose()?
        {
            None | Some(-1) => u64::MAX,
            Some(n) => u64::try_from(n)
                .map_err(|_| Error::new(at.line, tr("Longueur de lecture invalide")))?,
        };
        let include = match args.get(2) {
            Some(arg) => self.calculate(arg, parent, at)? != 0,
            None => true,
        };
        let mut units = Units {
            wide,
            data: Vec::new(),
        };
        let width = units.width() as u64;
        let cap = self.budget.limits.value_bytes.min(65536) as u64 / width;
        let mut cr = false;
        for i in 0..max {
            if loc.pos == loc.upper {
                break;
            }
            if i.is_multiple_of(256) {
                self.budget.check(at.line, loc.pos - self.base(at))?;
            }
            // Never read past a terminator. The following address may be unmapped.
            let bytes = self.bytes(loc, width)?;
            let unit = match (wide, loc.big) {
                (false, _) => u16::from(bytes[0]),
                (true, false) => u16::from_le_bytes([bytes[0], bytes[1]]),
                (true, true) => u16::from_be_bytes([bytes[0], bytes[1]]),
            };
            if unit == 0 {
                if length {
                    units.data.push(0);
                }
                break;
            }
            if (cr && unit != 10) || (line && !include && matches!(unit, 10 | 13)) {
                break;
            }
            if i >= cap {
                return Err(Error::new(
                    at.line,
                    tr("Chaîne trop longue pour la limite de lecture"),
                ));
            }
            units.data.push(unit);
            if line && unit == 10 {
                break;
            }
            cr = line && unit == 13;
            loc.pos += width;
        }
        Ok(units)
    }
}
