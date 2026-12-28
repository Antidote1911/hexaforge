use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;

pub(super) fn read_kind(name: &str) -> Option<Kind> {
    Some(match name {
        "ReadByte" => Kind::Int(1),
        "ReadUByte" => Kind::Uint(1),
        "ReadShort" => Kind::Int(2),
        "ReadUShort" => Kind::Uint(2),
        "ReadInt" => Kind::Int(4),
        "ReadUInt" => Kind::Uint(4),
        "ReadInt64" | "ReadQuad" => Kind::Int(8),
        "ReadUInt64" | "ReadUQuad" => Kind::Uint(8),
        _ => return None,
    })
}

impl Engine<'_, '_> {
    pub(super) fn read_integer(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let kind = read_kind(name).unwrap();
        let pos = match args {
            [] => at.pos,
            [offset] => self.read_location(offset, parent, at)?.pos,
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("Lecture entière · une adresse au maximum"),
                ));
            }
        };
        let bytes = self.bytes(Place { pos, ..at }, kind.width(&[]) as u64)?;
        kind.decode(&bytes, at.big)
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| Error::new(at.line, tr("Lecture entière invalide")))
    }

    // Interpret a small, checked formatting language. Model text never enters
    // a native printf call, and no conversion has access to a memory address.
    pub(super) fn format_string(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let Some((template, rest)) = args.split_first() else {
            return Err(Error::new(at.line, tr("Format attendu pour Str")));
        };
        let template = self.string_value(template, parent, at)?;
        let fmt = template.string();
        let mut args = rest.iter();
        let mut chars = fmt.chars().peekable();
        let mut text = String::new();
        let cap = self.budget.limits.value_bytes.min(65536);
        while let Some(c) = chars.next() {
            if c != '%' {
                text.push(c);
                continue;
            }
            if chars.next_if_eq(&'%').is_some() {
                text.push('%');
                continue;
            }
            let zero = chars.next_if_eq(&'0').is_some();
            let mut width = 0;
            while let Some(c) = chars.next_if(|c| c.is_ascii_digit()) {
                width = width * 10 + (c as usize - '0' as usize);
                if width > cap {
                    return Err(Error::new(at.line, tr("Largeur de format trop grande")));
                }
            }
            let mut precision = None;
            if chars.next_if_eq(&'.').is_some() {
                let mut n = 0;
                while let Some(c) = chars.next_if(|c| c.is_ascii_digit()) {
                    n = 10 * n + (c as usize - '0' as usize);
                    if n > 64 {
                        return Err(Error::new(at.line, tr("Précision limitée à 64 chiffres")));
                    }
                }
                precision = Some(n);
            }
            if chars.next_if_eq(&'l').is_some() {
                chars.next_if_eq(&'l');
            } else {
                // 010 also spells the 64-bit length modifier as %Ld.
                chars.next_if_eq(&'L');
            }
            let code = chars
                .next()
                .ok_or_else(|| Error::new(at.line, tr("Format Str incomplet")))?;
            let arg = args
                .next()
                .ok_or_else(|| Error::new(at.line, tr("Argument de Str manquant")))?;
            let value = if matches!(code, 'f' | 'e' | 'E') {
                let n = self.numeric(arg, parent, at)?.float();
                let p = precision.unwrap_or(6);
                if code == 'f' {
                    format!("{n:.p$}")
                } else {
                    let scientific = format!("{n:.p$e}");
                    let (mantissa, exponent) = scientific.split_once('e').unwrap();
                    let exponent: i32 = exponent.parse().unwrap();
                    format!("{mantissa}{code}{exponent:+03}")
                }
            } else if precision.is_some() {
                return Err(Error::new(
                    at.line,
                    tr("Précision réservée aux formats réels"),
                ));
            } else if code == 's' {
                self.string_value(arg, parent, at)?.string()
            } else {
                let v = self.calculate(arg, parent, at)?;
                match code {
                    'd' | 'i' => v.to_string(),
                    'c' => u32::try_from(v)
                        .ok()
                        .and_then(char::from_u32)
                        .ok_or_else(|| Error::new(at.line, tr("Caractère invalide dans Str")))?
                        .to_string(),
                    'u' => (v as u64).to_string(),
                    'X' => format!("{:X}", v as u64),
                    'x' => format!("{:x}", v as u64),
                    'o' => format!("{:o}", v as u64),
                    _ => {
                        return Err(Error::new(
                            at.line,
                            say!("Conversion Str non prise en charge · %{code}" => "Unsupported Str conversion · %{code}"),
                        ));
                    }
                }
            };
            let padding = width.saturating_sub(value.chars().count());
            if text.len() + padding + value.len() > cap {
                return Err(Error::new(at.line, tr("Texte formaté trop long")));
            }
            let negative = zero && value.starts_with('-');
            if negative {
                text.push('-');
            }
            text.extend(std::iter::repeat_n(if zero { '0' } else { ' ' }, padding));
            text.push_str(if negative { &value[1..] } else { &value });
        }
        if args.next().is_some() {
            return Err(Error::new(at.line, tr("Trop d’arguments pour Str")));
        }
        Ok(Units::from_str(&text, template.wide))
    }
}
