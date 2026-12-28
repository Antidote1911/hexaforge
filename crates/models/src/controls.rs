//! Edits are explicit user actions. Evaluation only produces display data.
use crate::{Field, invalid};
use hexaforge_core::language::tr;
use std::{collections::BTreeMap, io, sync::Arc};

#[derive(Debug, Clone)]
pub enum Control {
    Check(bool),
    Flags {
        value: u64,
        names: Arc<BTreeMap<i128, String>>,
    },
    Color {
        rgba: [u8; 4],
        offsets: [u8; 4],
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Check(bool),
    Flags(u64),
    Color([u8; 4]),
}

impl Field {
    pub fn encode_change(&self, change: Change, bytes: &[u8]) -> io::Result<Vec<u8>> {
        if self.read_only
            || !(1..=9).contains(&bytes.len())
            || (bytes.len() == 9 && self.bit_range.is_none())
            || self.range.end.checked_sub(self.range.start) != Some(bytes.len() as u64)
        {
            return Err(invalid(tr("Champ protégé ou longueur incorrecte")));
        }
        let mut data = bytes.to_vec();
        let value = match (&self.control, change) {
            (Some(Control::Check(_)), Change::Check(checked)) => {
                if let Some(bits) = &self.bit_range {
                    let first = u128::from(self.range.start) * 8;
                    if bits.end.checked_sub(bits.start) != Some(1)
                        || !(first..first + 8).contains(&bits.start)
                    {
                        return Err(invalid(tr("Position de bit incorrecte")));
                    }
                    let shift = (bits.start - first) as u8;
                    let mask = 1 << if self.big { 7 - shift } else { shift };
                    data[0] = (data[0] & !mask) | if checked { mask } else { 0 };
                    return Ok(data);
                }
                u64::from(checked)
            }
            (Some(Control::Flags { names, .. }), Change::Flags(flags)) => {
                let allowed = names.keys().fold(0u64, |mask, &v| mask | v as u64);
                if let Some(bits) = &self.bit_range {
                    let first = bits
                        .start
                        .checked_sub(u128::from(self.range.start) * 8)
                        .filter(|&n| n < 8)
                        .ok_or_else(|| invalid(tr("Position de drapeau incorrecte")))?
                        as usize;
                    let width = bits
                        .end
                        .checked_sub(bits.start)
                        .filter(|n| (1..=64).contains(n))
                        .ok_or_else(|| invalid(tr("Largeur de drapeau incorrecte")))?
                        as usize;
                    if (first + width).div_ceil(8) != bytes.len() {
                        return Err(invalid(tr("Longueur de drapeau incorrecte")));
                    }
                    for i in 0..width {
                        let source = 1u64 << if self.big { width - 1 - i } else { i };
                        if allowed & source == 0 {
                            continue;
                        }
                        let bit = first + i;
                        let mask = 1u8 << if self.big { 7 - bit % 8 } else { bit % 8 };
                        let target = &mut data[bit / 8];
                        *target = (*target & !mask) | if flags & source != 0 { mask } else { 0 };
                    }
                    return Ok(data);
                }
                let mut raw = [0; 8];
                raw[..bytes.len()].copy_from_slice(bytes);
                if self.big {
                    raw[..bytes.len()].reverse();
                }
                (u64::from_le_bytes(raw) & !allowed) | (flags & allowed)
            }
            (Some(Control::Color { offsets, .. }), Change::Color(rgba)) => {
                if !matches!(bytes.len(), 3 | 4) {
                    return Err(invalid(tr("Largeur de couleur incorrecte")));
                }
                for i in 0..bytes.len() {
                    *data
                        .get_mut(usize::from(offsets[i]))
                        .ok_or_else(|| invalid(tr("Composante hors du champ")))? = rgba[i];
                }
                return Ok(data);
            }
            _ => return Err(invalid(tr("Éditeur incompatible avec le champ"))),
        };
        data.copy_from_slice(&value.to_le_bytes()[..bytes.len()]);
        if self.big {
            data.reverse();
        }
        Ok(data)
    }
}
