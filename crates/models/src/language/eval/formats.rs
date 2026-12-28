use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::inspector::time;

pub(super) enum Rendered {
    Guid(String),
    Opcode(String),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Date,
    Time,
    Unix,
    Unix64,
    File,
    Ole,
    Guid,
}

impl Format {
    pub fn width(self) -> usize {
        match self {
            Self::Date | Self::Time => 2,
            Self::Unix => 4,
            Self::Unix64 | Self::File | Self::Ole => 8,
            Self::Guid => 16,
        }
    }
}

impl Engine<'_, '_> {
    pub(super) fn formatted(&mut self, f: &mut Field, kind: Format, at: Place) -> Result<()> {
        let n = kind.width();
        let data = self.bytes(at, n as u64)?;
        f.range.end += n as u64;
        f.color = [202, 166, 255];
        if matches!(kind, Format::Guid) {
            let id = time::guid(&data, at.big)
                .ok_or_else(|| Error::new(at.line, tr("GUID incomplet")))?;
            f.value = format!("{{{id}}}");
            self.formats
                .strings
                .insert(f.path.clone(), Rendered::Guid(f.value.clone()));
            self.budget.charge(at.line, 160 + f.path.len())?;
            return Ok(());
        }
        let mut bytes = [0; 8];
        bytes[..n].copy_from_slice(&data);
        if at.big {
            bytes[..n].reverse();
        }
        let raw = u64::from_le_bytes(bytes);
        let fmt = "%Y-%m-%d %H:%M:%S%.f";
        let result = match kind {
            Format::Date => time::dos_date(raw as u16),
            Format::Time => time::dos_time(raw as u16),
            Format::Unix => time::datetime(raw as i32 as i64, 0, fmt),
            Format::Unix64 => time::datetime(raw as i64, 0, fmt),
            Format::File => time::filetime(raw, fmt),
            Format::Ole => time::ole(f64::from_bits(raw), fmt),
            Format::Guid => unreachable!(),
        };
        // Invalid timestamps remain visible without moving the next field.
        f.value =
            result.unwrap_or_else(|| say!("Valeur invalide (0x{raw:0width$X})" => "Invalid value (0x{raw:0width$X})", width = 2 * n));
        if matches!(kind, Format::Ole) {
            self.memory
                .reals
                .insert(f.path.clone(), f64::from_bits(raw));
        } else {
            let value = match kind {
                Format::Unix => i128::from(raw as i32),
                Format::Unix64 => i128::from(raw as i64),
                _ => i128::from(raw),
            };
            f.integer = Some(value);
            self.values.insert(f.path.clone(), value);
        }
        Ok(())
    }
}
