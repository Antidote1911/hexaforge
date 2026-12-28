//! Typed 010 operations use the width of the declared value. Subscripts and
//! calls can have side effects, so type discovery must not re-evaluate them.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::ops::Range;

// Keep a mapped array as a range. A conversion of its first number only
// needs 2, 4 or 8 bytes, even when the remaining elements are paged.
pub(super) enum Buffer {
    Local(Vec<u16>),
    Mapped(Snapshot, Range<u64>),
}

impl Buffer {
    pub(super) fn prefix(self, len: usize, at: Place) -> Result<Vec<u8>> {
        let short = || Error::new(at.line, tr("Tampon d’octets trop court"));
        match self {
            Self::Local(data) => Ok(data
                .get(..len)
                .ok_or_else(short)?
                .iter()
                .map(|&v| v as u8)
                .collect()),
            Self::Mapped(source, r) if r.end - r.start >= len as u64 => source
                .slice(r.start..r.start + len as u64)
                .map_err(|e| Error::new(at.line, e.to_string())),
            _ => Err(short()),
        }
    }
}

impl Engine<'_, '_> {
    pub(super) fn write_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let length = |e: &mut Self, arg: &Value| {
            let len = e.value(arg, parent, at)?;
            if len > 65536 {
                return Err(Error::new(
                    at.line,
                    tr("Écriture limitée à 64 Kio par appel"),
                ));
            }
            Ok(len as usize)
        };
        let (location, bytes) = match (name, args) {
            ("WriteBytes", [source, pos, len]) => {
                let buf = self.byte_buffer(source, parent, at)?;
                let p = self.read_location(pos, parent, at)?;
                let n = length(self, len)?;
                (p, buf.prefix(n, at)?)
            }
            ("DeleteBytes", [pos, len]) => {
                let p = self.read_location(pos, parent, at)?;
                let n = length(self, len)?;
                return self.script_replace(p, n as u64, Vec::new());
            }
            ("OverwriteBytes" | "InsertBytes", [pos, len, rest @ ..]) if rest.len() <= 1 => {
                let p = self.read_location(pos, parent, at)?;
                let n = length(self, len)?;
                let value = match rest.first() {
                    Some(arg) => u8::try_from(self.calculate(arg, parent, at)?).map_err(|_| {
                        Error::new(at.line, tr("Octet de remplissage hors limites"))
                    })?,
                    None => 0,
                };
                if name == "InsertBytes" {
                    return self.script_replace(p, 0, vec![value; n]);
                }
                (p, vec![value; n])
            }
            ("WriteString" | "WriteWString", [pos, value]) => {
                let p = self.read_location(pos, parent, at)?;
                let wide = name == "WriteWString";
                let units = self.string_value(value, parent, at)?.convert(wide);
                let bytes = if wide {
                    units
                        .data
                        .into_iter()
                        .flat_map(|u| {
                            if at.big {
                                u.to_be_bytes()
                            } else {
                                u.to_le_bytes()
                            }
                        })
                        .collect()
                } else {
                    units.data.into_iter().map(|u| u as u8).collect()
                };
                (p, bytes)
            }
            ("WriteHFloat" | "WriteFloat" | "WriteDouble", [pos, value]) => {
                let p = self.read_location(pos, parent, at)?;
                let width = match name {
                    "WriteHFloat" => 2,
                    "WriteFloat" => 4,
                    _ => 8,
                };
                let n = self.numeric(value, parent, at)?;
                (p, n.encode(Kind::Float(width), at.big, at.line)?)
            }
            (_, [pos, value]) if name.starts_with("Write") => {
                let kind = formatting::read_kind(&format!("Read{}", &name[5..])).ok_or_else(bad)?;
                let p = self.read_location(pos, parent, at)?;
                let n = self.calculate(value, parent, at)?;
                return self.script_write(p, kind, n);
            }
            _ => return Err(bad()),
        };
        self.script_bytes(location, bytes)
    }

    pub(super) fn byte_buffer(&mut self, arg: &Value, parent: &str, at: Place) -> Result<Buffer> {
        let bad = || Error::new(at.line, tr("Tableau d’octets attendu"));
        let units = if matches!(arg, Value::Name(_) | Value::Member(..) | Value::Indexed(..)) {
            let key = self.object_path(arg, parent, at)?;
            if self.local_type(&key).is_none() {
                let obj = self.objects.get(&key).ok_or_else(bad)?;
                let (ty, _) = obj.ty.split_once('[').ok_or_else(bad)?;
                if !matches!(
                    scalar(self.resolve(ty, at.line)?, Language::Template),
                    Some(Scalar::Char | Scalar::Num(Kind::Uint(1) | Kind::Int(1)))
                ) {
                    return Err(bad());
                }
                if obj.range.start < self.request.range.start
                    || obj.range.end > self.request.range.end
                {
                    return Err(bad());
                }
                return Ok(Buffer::Mapped(self.source.clone(), obj.range.clone()));
            }
            self.string_value(&Value::Name(key), "", at)?
        } else {
            self.string_value(arg, parent, at)?
        };
        if units.wide {
            return Err(bad());
        }
        Ok(Buffer::Local(units.data))
    }

    fn scalar_value(&mut self, arg: &Value, parent: &str, at: Place) -> Result<(Kind, Numeric)> {
        let (ty, n) = match arg {
            Value::Name(_) | Value::Indexed(..) | Value::Member(..) => {
                let path = self.object_path(arg, parent, at)?;
                if let Some((_, width, unit)) = self.string_element(&path, "") {
                    return Ok((Kind::Uint(width), Numeric::Int(unit.into())));
                }
                let ty = self
                    .local_type(&path)
                    .map(str::to_owned)
                    .or_else(|| self.objects.get(&path).map(|o| o.ty.clone()));
                (ty, self.lookup_numeric(&path, "", at.line)?)
            }
            Value::Character(_, wide) => {
                let name = if *wide { "wchar_t" } else { "char" };
                (Some(name.to_owned()), self.numeric(arg, parent, at)?)
            }
            Value::Call(name, _) => {
                let ty = match name.as_str() {
                    "ReadUByte" => Some("ubyte".to_owned()),
                    "ReadByte" => Some("byte".to_owned()),
                    "ReadUShort" => Some("ushort".to_owned()),
                    "ReadShort" => Some("short".to_owned()),
                    "ReadUInt" => Some("uint".to_owned()),
                    "ReadInt" => Some("int".to_owned()),
                    "ReadUInt64" | "ReadUQuad" => Some("uint64".to_owned()),
                    "ReadInt64" | "ReadQuad" => Some("int64".to_owned()),
                    "ReadFloat" | "ConvertBytesToFloat" => Some("float".to_owned()),
                    "ReadDouble" | "ConvertBytesToDouble" => Some("double".to_owned()),
                    "ReadHFloat" | "ConvertBytesToHFloat" => Some("hfloat".to_owned()),
                    _ if scalar(self.resolve(name, at.line)?, Language::Template).is_some() => {
                        Some(name.clone())
                    }
                    _ => self
                        .program
                        .functions
                        .get(name)
                        .and_then(|f| f.result.clone()),
                };
                (ty, self.numeric(arg, parent, at)?)
            }
            _ => (None, self.numeric(arg, parent, at)?),
        };
        let inferred = match n {
            Numeric::Int(i) if i32::try_from(i).is_ok() => "int",
            Numeric::Int(_) | Numeric::Wide(_) => "int64",
            Numeric::Real(_) => "double",
        };
        let ty = ty.as_deref().filter(|s| *s != "auto").unwrap_or(inferred);
        let kind = match scalar(self.resolve(ty, at.line)?, Language::Template) {
            Some(Scalar::Num(k)) => k,
            Some(Scalar::Char) => Kind::Uint(1),
            Some(Scalar::WideChar) => Kind::Uint(2),
            _ => {
                return Err(Error::new(at.line, tr("Type numérique simple attendu")));
            }
        };
        Ok((kind, n))
    }

    pub(super) fn typed_numeric(
        &mut self,
        mut arg: &Value,
        parent: &str,
        at: Place,
        mut swap: bool,
    ) -> Result<(Kind, Numeric)> {
        while let Value::Call(name, args) = arg
            && name == "SwapBytes"
        {
            let [value] = args.as_slice() else {
                return Err(Error::new(at.line, tr("SwapBytes attend une valeur")));
            };
            self.tick(at)?;
            arg = value;
            swap = !swap;
        }
        let (kind, n) = self.scalar_value(arg, parent, at)?;
        if !swap {
            return Ok((kind, n));
        }
        let bytes = n.encode(kind, false, at.line)?;
        let value = if matches!(kind, Kind::Float(_)) {
            Numeric::real(decoded_real(kind, &bytes, true, at.line)?, at.line)?
        } else if let Some(hexaforge_editor::inspector::Number::Integer(v)) =
            kind.number(&bytes, true)
        {
            Numeric::Int(v)
        } else {
            return Err(Error::new(at.line, tr("Largeur de SwapBytes invalide")));
        };
        Ok((kind, value))
    }
}

impl Numeric {
    pub(super) fn encode(self, kind: Kind, big: bool, line: usize) -> Result<Vec<u8>> {
        let width = kind.width(&[]);
        let text = if matches!(kind, Kind::Float(_)) {
            self.float().to_string()
        } else {
            self.integer(line)?.to_string()
        };
        let bytes = kind
            .encode(&text, width, big)
            .map_err(|e| Error::data(line, e.to_string()))?;
        if matches!(kind, Kind::Float(_)) {
            Numeric::real(decoded_real(kind, &bytes, big, line)?, line)?;
        }
        Ok(bytes)
    }
}
