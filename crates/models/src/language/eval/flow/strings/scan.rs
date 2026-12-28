//! Byte-oriented 010 SScanf. Keep the input immutable even if it is also a
//! destination. No address, C format string or variadic call leaves the VM.
use super::*;
use hexaforge_core::language::tr;

struct FieldSpec {
    code: u8,
    width: Option<usize>,
    skip: bool,
    allowed: [bool; 256],
}

fn take_if(s: &mut &[u8], prefix: u8) -> bool {
    if s.first() == Some(&prefix) {
        *s = &s[1..];
        true
    } else {
        false
    }
}

fn digits(text: &[u8]) -> usize {
    text.iter().take_while(|c| c.is_ascii_digit()).count()
}

impl FieldSpec {
    fn parse(fmt: &mut &[u8]) -> Option<Self> {
        let skip = take_if(fmt, b'*');
        let n = digits(fmt);
        let width = if n > 0 {
            let w = std::str::from_utf8(&fmt[..n]).ok()?.parse::<usize>().ok()?;
            if !(1..=65536).contains(&w) {
                return None;
            }
            *fmt = &fmt[n..];
            Some(w)
        } else {
            None
        };
        if take_if(fmt, b'l') {
            take_if(fmt, b'l');
        } else if take_if(fmt, b'h') {
            take_if(fmt, b'h');
        }
        let (&code, tail) = fmt.split_first()?;
        *fmt = tail;
        let mut allowed = [false; 256];
        match code {
            b'[' => {
                let negative = take_if(fmt, b'^');
                allowed.fill(negative);
                // A ']' at position one is part of the scanset.
                let mut first = true;
                while first || !take_if(fmt, b']') {
                    let (&from, tail) = fmt.split_first()?;
                    *fmt = tail;
                    let to = match *fmt {
                        [b'-', to, tail @ ..] if *to != b']' => {
                            *fmt = tail;
                            *to
                        }
                        _ => from,
                    };
                    if to < from {
                        return None;
                    }
                    allowed[usize::from(from)..=usize::from(to)].fill(!negative);
                    first = false;
                }
            }
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' | b'f' | b'e' | b'E' | b'g' | b'G' | b's'
            | b'c' => (),
            _ => return None,
        }
        Some(Self {
            code,
            width,
            skip,
            allowed,
        })
    }

    fn consume<'a>(&self, input: &mut &'a [u8]) -> Option<Parsed<'a>> {
        if !matches!(self.code, b'c' | b'[') {
            *input = input.trim_ascii_start();
        }
        let src = &input[..input.len().min(self.width.unwrap_or(usize::MAX))];
        let (n, value) = match self.code {
            b'c' => {
                let n = self.width.unwrap_or(1);
                (n, Parsed::Bytes(src.get(..n)?))
            }
            b's' | b'[' => {
                let n = src
                    .iter()
                    .take_while(|&&b| {
                        if self.code == b's' {
                            !b.is_ascii_whitespace()
                        } else {
                            self.allowed[b as usize]
                        }
                    })
                    .count();
                if n == 0 {
                    return None;
                }
                (n, Parsed::Bytes(&src[..n]))
            }
            b'f' | b'e' | b'E' | b'g' | b'G' => {
                let mut i = sign_len(src);
                let mut count = digits(&src[i..]);
                i += count;
                if src.get(i) == Some(&b'.') {
                    i += 1;
                    let n = digits(&src[i..]);
                    i += n;
                    count += n;
                }
                if count == 0 {
                    return None;
                }
                if matches!(src.get(i), Some(b'e' | b'E')) {
                    let start = i + 1 + sign_len(&src[i + 1..]);
                    let n = digits(&src[start..]);
                    if n > 0 {
                        i = start + n;
                    }
                }
                let x = std::str::from_utf8(&src[..i]).ok()?.parse::<f64>().ok()?;
                if !x.is_finite() {
                    return None;
                }
                (i, Parsed::Number(Numeric::Real(x)))
            }
            _ => {
                let mut i = sign_len(src);
                let radix = match self.code {
                    b'o' => 8,
                    b'x' | b'X' => 16,
                    b'i' if matches!(&src[i..], [b'0', b'x' | b'X', ..]) => 16,
                    b'i' if src.get(i) == Some(&b'0') => 8,
                    _ => 10,
                };
                if radix == 16
                    && matches!(&src[i..], [b'0', b'x' | b'X', c, ..] if c.is_ascii_hexdigit())
                {
                    i += 2;
                }
                let width = src[i..]
                    .iter()
                    .take_while(|&&c| char::from(c).is_digit(radix))
                    .count();
                let text = std::str::from_utf8(&src[i..i + width]).ok()?;
                let x = i128::from_str_radix(text, radix).ok()?;
                (
                    i + width,
                    Parsed::Number(Numeric::Int(if src[0] == b'-' { -x } else { x })),
                )
            }
        };
        *input = &input[n..];
        Some(value)
    }
}

fn sign_len(src: &[u8]) -> usize {
    usize::from(matches!(src.first(), Some(b'+' | b'-')))
}

enum Parsed<'a> {
    Number(Numeric),
    Bytes(&'a [u8]),
}

impl Engine<'_, '_> {
    fn scan_store(
        &mut self,
        field: &FieldSpec,
        value: Parsed<'_>,
        dest: &Value,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let bad = || Error::new(at.line, tr("Type de destination incompatible pour SScanf"));
        let value = match value {
            Parsed::Number(n) => n,
            Parsed::Bytes(bytes) => {
                let Value::Name(name) = dest else {
                    return Err(bad());
                };
                if let Some(i) = self.string_scope(name) {
                    let var = &self.locals[i].strings[name];
                    if var.units.wide {
                        return Err(bad());
                    }
                    let data = Units {
                        wide: false,
                        data: bytes.iter().copied().map(u16::from).collect(),
                    };
                    if field.code == b'c' && var.capacity.is_some() {
                        return self.write_prefix(dest, data, at);
                    }
                    return self.assign_string(i, name, &Value::Literal(data), parent, at);
                }
                if field.code != b'c' || bytes.len() != 1 {
                    return Err(bad());
                }
                Numeric::Int(bytes[0].into())
            }
        };
        let (scope, key) = self.mutable_number(dest, at)?;
        let ty = self.resolve(&self.locals[scope].numbers[&key].ty, at.line)?;
        let kind = scalar(ty, self.request.language);
        if !matches!(
            (kind, value),
            (Some(Scalar::Num(Kind::Float(_))), Numeric::Real(_))
                | (
                    Some(
                        Scalar::Num(Kind::Uint(_) | Kind::Int(_)) | Scalar::Char | Scalar::WideChar
                    ),
                    Numeric::Int(_)
                )
        ) {
            return Err(bad());
        }
        let converted = self.convert(ty, value, at.line)?;
        self.store_converted((scope, key), Some(converted));
        Ok(())
    }

    pub(in super::super) fn scan_text(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || Error::new(at.line, tr("Format ou arguments incorrects pour SScanf"));
        let [source, format, vars @ ..] = args else {
            return Err(bad());
        };
        let mut bytes = |v: &Value| -> Result<Vec<u8>> {
            let units = self.string_value(v, parent, at)?;
            if units.wide {
                return Err(bad());
            }
            Ok(units
                .data
                .into_iter()
                .take_while(|&v| v != 0)
                .map(|v| v as u8)
                .collect())
        };
        let source = bytes(source)?;
        let format = bytes(format)?;
        let mut input = source.as_slice();
        let mut fmt = format.as_slice();
        let mut assigned = 0;
        while let Some((&literal, tail)) = fmt.split_first() {
            self.tick(at)?;
            fmt = tail;
            if literal.is_ascii_whitespace() {
                input = input.trim_ascii_start();
                fmt = fmt.trim_ascii_start();
            } else if literal != b'%' || take_if(&mut fmt, b'%') {
                if !take_if(&mut input, literal) {
                    return Ok(assigned as i128);
                }
            } else {
                let field = FieldSpec::parse(&mut fmt).ok_or_else(bad)?;
                if !field.skip && assigned == vars.len() {
                    return Err(bad());
                }
                let Some(value) = field.consume(&mut input) else {
                    return Ok(assigned as i128);
                };
                if !field.skip {
                    self.scan_store(&field, value, &vars[assigned], parent, at)?;
                    assigned += 1;
                }
            }
        }
        if assigned != vars.len() {
            return Err(bad());
        }
        Ok(assigned as i128)
    }
}
