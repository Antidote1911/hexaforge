//! Pattern operations read only the model's frozen range or computed sections.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

const MEM: &str = "builtin::std::mem::";
const STR: &str = "builtin::std::string::";
const SELECTION: &str = "builtin::hex::core::get_selection";
const READ_STRING: &str = "builtin::std::mem::read_string";
const SUBSTR: &str = "builtin::std::string::substr";
const LIMIT: usize = 64 << 10;

pub(super) fn recognizes(name: &str) -> bool {
    name == SELECTION
        || name.strip_prefix(MEM).is_some_and(|s| {
            matches!(
                s,
                "size"
                    | "base_address"
                    | "read_unsigned"
                    | "read_signed"
                    | "read_bits"
                    | "current_bit_offset"
                    | "find_string_in_range"
                    | "find_sequence_in_range"
            )
        })
        || name
            .strip_prefix(STR)
            .is_some_and(|s| matches!(s, "length" | "at" | "parse_int"))
}

fn bad(line: usize) -> Error {
    Error::data(line, tr("Lecture hors de la plage de la section"))
}

fn integer(data: &[u8], big: bool) -> u128 {
    let mut raw = [0; 16];
    raw[..data.len()].copy_from_slice(data);
    if big {
        raw[..data.len()].reverse();
    }
    u128::from_le_bytes(raw)
}

impl Engine<'_, '_> {
    fn address_in(&self, section: u64, address: u64, at: Place) -> Result<Place> {
        let mut place = self.section_place(section, at)?;
        let base = if section == 0 {
            self.request.editor.starting_address
        } else {
            0
        };
        place.pos = address
            .checked_sub(base)
            .and_then(|offset| place.lower.checked_add(offset))
            .filter(|&p| p <= place.upper)
            .ok_or_else(|| bad(at.line))?;
        Ok(place)
    }

    fn pattern_section(&mut self, expr: Option<&Value>, parent: &str, at: Place) -> Result<u64> {
        match expr {
            None => Ok(at.section),
            Some(expr) => self.value(expr, parent, at),
        }
    }

    pub(in super::super) fn pattern_string(
        &mut self,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<String> {
        match self.pattern_value(expr, parent, at)? {
            EnvValue::Text(s) => Ok(s),
            EnvValue::Bytes(b) => String::from_utf8(b.to_vec())
                .map_err(|_| Error::data(at.line, tr("Texte UTF-8 invalide"))),
            _ => Err(Error::new(at.line, tr("Texte attendu"))),
        }
    }

    pub(in super::super) fn text_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<EnvValue> {
        let line = at.line;
        let s = match (name, args) {
            (READ_STRING, [address, size, ..]) if args.len() <= 3 => {
                let address = self.value(address, parent, at)?;
                let size = self.value(size, parent, at)?;
                let section = self.pattern_section(args.get(2), parent, at)?;
                let place = self.address_in(section, address, at)?;
                if size > LIMIT as u64 {
                    return Err(Error::new(line, tr("Lecture de texte limitée à 64 Kio")));
                }
                let bytes = self.bytes(place, size)?;
                String::from_utf8(bytes)
                    .map_err(|_| Error::data(line, tr("Texte UTF-8 invalide")))?
            }
            (SUBSTR, [value, start, len]) => {
                let s = self.pattern_value(value, parent, at)?;
                let off = usize::try_from(self.value(start, parent, at)?).map_err(|_| bad(line))?;
                let len = usize::try_from(self.value(len, parent, at)?).map_err(|_| bad(line))?;
                let end = off.checked_add(len).ok_or_else(|| bad(line))?;
                if let EnvValue::Bytes(bytes) = s {
                    let slice = bytes.get(off..end).ok_or_else(|| bad(line))?;
                    self.budget.charge(line, slice.len() + 32)?;
                    return Ok(EnvValue::Bytes(slice.into()));
                }
                let EnvValue::Text(s) = s else {
                    return Err(Error::new(line, tr("Chaîne attendue")));
                };
                s.get(off..end)
                    .ok_or_else(|| {
                        Error::data(
                            line,
                            tr("Sous-chaîne hors limites ou caractère UTF-8 coupé"),
                        )
                    })?
                    .to_owned()
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
                ));
            }
        };
        self.budget.charge(line, s.len() + 32)?;
        Ok(EnvValue::Text(s))
    }

    pub(super) fn memory_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        let line = at.line;
        if name == SELECTION && args.is_empty() {
            let start = self.request.editor.starting_address;
            let packed = if let Some(r) = &self.request.editor.selection
                && r.start < r.end
                && r.end <= self.request.range.end - self.request.range.start
            {
                let address = start.checked_add(r.start).ok_or_else(|| bad(line))?;
                (u128::from(address) << 64) | u128::from(r.end - r.start)
            } else {
                u128::MAX
            };
            return Ok(Numeric::unsigned(packed));
        }
        let op = name
            .strip_prefix(MEM)
            .or_else(|| name.strip_prefix(STR))
            .unwrap_or(name);
        let invalid = || {
            Error::new(
                line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let n = match (op, args) {
            ("size" | "base_address", _) if args.len() <= 1 => {
                let id = self.pattern_section(args.first(), parent, at)?;
                let section = self.section_place(id, at)?;
                if op == "size" {
                    i128::from(section.upper - section.lower)
                } else if id == 0 {
                    i128::from(self.request.editor.starting_address)
                } else {
                    0
                }
            }
            ("current_bit_offset", []) => self.bits.offset() as i128,
            ("read_signed" | "read_unsigned", [address, width, order, ..]) if args.len() <= 4 => {
                let address = self.value(address, parent, at)?;
                let width = self.value(width, parent, at)?;
                let order = self.value(order, parent, at)?;
                let id = self.pattern_section(args.get(3), parent, at)?;
                if !(1..=16).contains(&width) || order > 2 {
                    return Err(invalid());
                }
                let loc = self.address_in(id, address, at)?;
                let data = self.bytes(loc, width)?;
                let value = integer(
                    &data,
                    order == 1 || order == 0 && cfg!(target_endian = "big"),
                );
                if op == "read_unsigned" {
                    return Ok(Numeric::unsigned(value));
                }
                let shift = 128 - 8 * width;
                ((value << shift) as i128) >> shift
            }
            ("read_bits", [address, bit, width]) => {
                let address = self.value(address, parent, at)?;
                let bit = self.value(bit, parent, at)?;
                let width = self.value(width, parent, at)?;
                if bit >= 8 || !(1..=128 - bit).contains(&width) {
                    return Err(invalid());
                }
                let count = (bit + width).div_ceil(8);
                let bytes = self.bytes(self.address_in(at.section, address, at)?, count)?;
                let offset = if at.big { count * 8 - bit - width } else { bit };
                let mask = u128::MAX >> (128 - width);
                return Ok(Numeric::unsigned(
                    (integer(&bytes, at.big) >> offset) & mask,
                ));
            }
            (
                "find_sequence_in_range" | "find_string_in_range",
                [occurrence, from, to, tail @ ..],
            ) if !tail.is_empty() => {
                let occurrence = self.value(occurrence, parent, at)?;
                let from = self.value(from, parent, at)?;
                let to = self.value(to, parent, at)?;
                let pattern = if op == "find_string_in_range" {
                    let [s] = tail else {
                        return Err(invalid());
                    };
                    self.pattern_value(s, parent, at)?
                        .bytes()
                        .ok_or_else(invalid)?
                        .to_vec()
                } else {
                    let values = self.pattern_values(tail, parent, at)?;
                    values
                        .into_iter()
                        .map(|n| match n {
                            EnvValue::Integer(i) => u8::try_from(i).map_err(|_| invalid()),
                            _ => Err(invalid()),
                        })
                        .collect::<Result<Vec<_>>>()?
                };
                self.find_sequence(at, occurrence, from, to, &pattern)?
            }
            ("length", [arg]) => self
                .pattern_value(arg, parent, at)?
                .bytes()
                .ok_or_else(invalid)?
                .len() as i128,
            ("at", [arg, index]) => {
                let value = self.pattern_value(arg, parent, at)?;
                let text = value.bytes().ok_or_else(invalid)?;
                let index = self.calculate(index, parent, at)?;
                let len = text.len() as i128;
                if index.unsigned_abs() >= len as u128 {
                    return Err(Error::data(line, tr("Indice de chaîne hors limites")));
                }
                let i = if index < 0 { len + index } else { index };
                text[i as usize].into()
            }
            ("parse_int", [arg, base]) => {
                let text = self.pattern_string(arg, parent, at)?;
                let base = self.value(base, parent, at)?;
                if !(2..=36).contains(&base) {
                    return Err(invalid());
                }
                i128::from_str_radix(text.trim(), base as u32).unwrap_or(0)
            }
            _ => return Err(invalid()),
        };
        Ok(Numeric::Int(n))
    }

    fn find_sequence(
        &mut self,
        at: Place,
        mut skip: u64,
        from: u64,
        to: u64,
        needle: &[u8],
    ) -> Result<i128> {
        if from >= to || needle.is_empty() {
            return Ok(-1);
        }
        let start = self.address_in(at.section, from, at)?.pos;
        let end = self.address_in(at.section, to, at)?.pos;
        if needle.len() as u64 > end - start {
            return Ok(-1);
        }
        if needle.len() > LIMIT {
            return Err(Error::new(at.line, tr("Motif limité à 64 Kio")));
        }
        // Streaming KMP keeps overlapping matches, even across a block boundary.
        self.budget
            .charge(at.line, needle.len() * size_of::<usize>())?;
        let mut prefix = vec![0; needle.len()];
        let advance = |prefix: &[usize], mut j: usize, b: u8| {
            while j > 0 && needle[j] != b {
                j = prefix[j - 1];
            }
            j + usize::from(needle[j] == b)
        };
        for i in 1..needle.len() {
            prefix[i] = advance(&prefix, prefix[i - 1], needle[i]);
        }
        let mut matched = 0;
        let mut pos = start;
        while pos < end {
            self.budget.check(at.line, pos - start)?;
            let next = pos.saturating_add(64 << 10).min(end);
            let block = self.span_bytes(at.section, pos..next, at.line)?;
            for (i, b) in block.into_iter().enumerate() {
                matched = advance(&prefix, matched, b);
                if matched == needle.len() {
                    if skip == 0 {
                        return Ok(i128::from(
                            from + (pos - start) + i as u64 + 1 - needle.len() as u64,
                        ));
                    }
                    skip -= 1;
                    matched = prefix[matched - 1];
                }
            }
            pos = next;
        }
        Ok(-1)
    }
}
