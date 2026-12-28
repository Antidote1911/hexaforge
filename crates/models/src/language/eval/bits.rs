use super::*;
use hexaforge_core::language::tr;

#[derive(Default, Clone, Copy)]
pub(super) struct Settings {
    left: Option<bool>,
    unpadded: bool,
    pub checks_disabled: bool,
    // Address just beyond the last byte touched, and bits used in that byte.
    stream: Option<(u64, usize)>,
    shift: usize,
    generation: usize,
}

impl Settings {
    pub(super) fn offset(&self) -> usize {
        self.shift % 8
    }
    pub(super) fn endian(&mut self) {
        self.left = None;
        self.align();
    }
    pub(super) fn reset_shift(&mut self) {
        self.stream = None;
        self.shift = 0;
    }
    fn align(&mut self) {
        self.reset_shift();
        self.generation += 1;
    }
    pub(super) fn call(&mut self, name: &str, args: &[i128], big: bool) -> Option<i128> {
        match (name, args) {
            ("IsBigEndian", []) => return Some(i128::from(big)),
            ("IsLittleEndian", []) => return Some(i128::from(!big)),
            ("IsBitfieldLeftToRight", []) => return Some(i128::from(self.left.unwrap_or(big))),
            ("IsBitfieldPaddingEnabled", []) => return Some(i128::from(!self.unpadded)),
            ("BitfieldGetCurrentShift", []) => return Some(self.shift as i128),
            ("BitfieldSetAutoCheckBox", [enabled]) => {
                self.checks_disabled = *enabled == 0;
                return Some(0);
            }
            ("BitfieldGetAutoCheckBox", []) => return Some(i128::from(!self.checks_disabled)),
            ("BitfieldLeftToRight", []) => self.left = Some(true),
            ("BitfieldRightToLeft", []) => self.left = Some(false),
            ("BitfieldEnablePadding", []) => self.unpadded = false,
            ("BitfieldDisablePadding", []) => self.unpadded = true,
            _ => return None,
        }
        self.align();
        Some(0)
    }
}

impl Engine<'_, '_> {
    pub(super) fn bit(
        &mut self,
        field: &mut Field,
        at: Place,
        first: usize,
        width: usize,
        signed: bool,
    ) -> Result<()> {
        let start = first / 8;
        let end = (first + width).div_ceil(8);
        let pos = self.checked(at, start as u64)?;
        let data = self.bytes(Place { pos, ..at }, (end - start) as u64)?;
        let mut value = 0u64;
        for i in 0..width {
            let bit = first % 8 + i;
            let source = if at.big { 7 - bit % 8 } else { bit % 8 };
            let dest = if at.big { width - 1 - i } else { i };
            value |= u64::from((data[bit / 8] >> source) & 1) << dest;
        }
        let b = u128::from(at.pos) * 8 + first as u128;
        field.bit_range = Some(b..b + width as u128);
        field.range = pos..pos + data.len() as u64;
        field.value = if signed {
            let shift = 64 - width;
            (((value << shift) as i64) >> shift).to_string()
        } else {
            value.to_string()
        };
        if let Ok(v) = field.value.parse::<i128>() {
            field.integer = Some(v);
            self.values.insert(field.path.clone(), v);
        }
        field.color = [255, 185, 96];
        Ok(())
    }
    pub(super) fn template_bits(
        &mut self,
        d: &Declaration,
        name: &str,
        parent: &str,
        at: Place,
        width: usize,
        packing: &mut Option<Unit>,
    ) -> Result<(Field, u64)> {
        let ty = self.resolve(&d.ty, at.line)?.to_owned();
        let storage = match self.program.types.get(&ty) {
            Some(Definition::Enum { repr, .. }) => self.resolve(repr, at.line)?,
            _ => &ty,
        };
        let (size, signed) = match scalar(storage, self.request.language) {
            Some(Scalar::Num(Kind::Uint(n))) => (n, false),
            Some(Scalar::Num(Kind::Int(n))) => (n, true),
            Some(Scalar::Char) => (1, true),
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("Type entier ou énumération attendu avant le champ de bits"),
                ));
            }
        };
        if width > size * 8 {
            return Err(Error::new(
                at.line,
                tr("Champ plus large que son type de stockage"),
            ));
        }
        let left = self.bits.left.unwrap_or(at.big);
        let (loc, first, end) = if self.bits.unpadded {
            *packing = None;
            let used = self
                .bits
                .stream
                .filter(|&(end, _)| end == at.pos && at.pos > at.lower)
                .map_or(0, |(_, n)| n);
            let start = at.pos - u64::from(used != 0);
            let loc = Place {
                pos: start,
                big: left,
                ..at
            };
            let end = self.checked(loc, (used + width).div_ceil(8) as u64)?;
            let rest = (used + width) % 8;
            self.bits.shift = rest;
            self.bits.stream = (rest != 0).then_some((end, rest));
            (loc, used, end)
        } else {
            if packing.as_ref().is_none_or(|u| {
                u.width != size
                    || u.used + width > size * 8
                    || at.big != u.big
                    || self.bits.generation != u.generation
            }) {
                self.checked(at, size as u64)?;
                *packing = Some(Unit {
                    start: at.pos,
                    width: size,
                    used: 0,
                    big: at.big,
                    generation: self.bits.generation,
                });
            }
            let unit = packing.as_mut().unwrap();
            let first = if left == at.big {
                unit.used
            } else {
                size * 8 - unit.used - width
            };
            unit.used += width;
            self.bits.shift = unit.used;
            (
                Place {
                    pos: unit.start,
                    ..at
                },
                first,
                unit.start + size as u64,
            )
        };
        let mut field = self.new_field(name, &format!("{} : {width}", d.ty), parent, loc)?;
        self.bit(&mut field, loc, first, width, signed)?;
        let order = if left {
            tr("Gauche → droite")
        } else {
            tr("Droite → gauche")
        };
        let mode = if self.bits.unpadded {
            tr("sans bourrage")
        } else {
            tr("avec bourrage")
        };
        field.comment = format!("{order} · {mode}");
        if let Some(Definition::Enum { names, .. }) = self.program.types.get(&ty)
            && let Some(v) = field.integer
            && let Some(label) = names.get(&v)
        {
            field.value = format!("{label} ({v})");
        }
        Ok((field, end))
    }
}
