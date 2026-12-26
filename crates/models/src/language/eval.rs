mod flow;
use super::{Budget, Error, Field, Language, Request, Result, parse::*};
use flow::{Exit, Frame, Local};
use hexaforge_core::Snapshot;
use hexaforge_editor::inspector::Kind;
use std::collections::BTreeMap;

#[derive(Clone, Copy)]
enum Scalar {
    Num(Kind),
    Char,
    String,
    Padding,
}
fn scalar(name: &str, language: Language) -> Option<Scalar> {
    use Kind::*;
    if name == "char" || (language == Language::Template && name == "CHAR") {
        return Some(Scalar::Char);
    }
    let kind = match language {
        Language::Pattern => match name {
            "u8" => Uint(1),
            "u16" => Uint(2),
            "u24" => Uint(3),
            "u32" => Uint(4),
            "u48" => Uint(6),
            "u64" => Uint(8),
            "s8" => Int(1),
            "s16" => Int(2),
            "s24" => Int(3),
            "s32" => Int(4),
            "s48" => Int(6),
            "s64" => Int(8),
            "float" => Float(4),
            "double" => Float(8),
            "float16" => Float(2),
            "padding" => return Some(Scalar::Padding),
            _ => return None,
        },
        Language::Template => match name.to_ascii_lowercase().as_str() {
            "int8" | "byte" => Int(1),
            "ubyte" | "uchar" | "uint8" => Uint(1),
            "int16" | "short" => Int(2),
            "uint16" | "ushort" | "word" => Uint(2),
            "int32" | "int" | "long" => Int(4),
            "uint32" | "uint" | "dword" | "ulong" => Uint(4),
            "int64" | "quad" | "__int64" => Int(8),
            "uint64" | "uquad" | "__uint64" | "qword" => Uint(8),
            "float" => Float(4),
            "double" => Float(8),
            "hfloat" => Float(2),
            "string" => return Some(Scalar::String),
            _ => return None,
        },
    };
    Some(Scalar::Num(kind))
}

#[derive(Clone, Copy)]
struct Place {
    pos: u64,
    big: bool,
    depth: usize,
    line: usize,
}
struct Unit {
    start: u64,
    width: usize,
    used: usize,
    big: bool,
}

struct Engine<'a, 'b> {
    program: &'a Program,
    source: &'a Snapshot,
    request: &'a Request,
    budget: &'a mut Budget<'b>,
    values: BTreeMap<String, i128>,
    locals: Vec<BTreeMap<String, Local>>,
    frame_base: usize,
    calls: Vec<(String, usize)>,
    steps: usize,
    nesting: usize,
}
impl Engine<'_, '_> {
    fn checked(&self, at: Place, n: u64) -> Result<u64> {
        at.pos
            .checked_add(n)
            .filter(|&end| end <= self.request.range.end && at.pos >= self.request.range.start)
            .ok_or_else(|| {
                Error::new(
                    at.line,
                    format!("Lecture tronquée à 0x{:X} · {n} octets demandés", at.pos),
                )
            })
    }
    fn address(&mut self, value: &Value, at: Place) -> Result<u64> {
        let offset = self.value(value, "", at)?;
        self.request
            .range
            .start
            .checked_add(offset)
            .filter(|&p| p <= self.request.range.end)
            .ok_or_else(|| {
                Error::new(
                    at.line,
                    format!(
                        "Position 0x{offset:X} hors de la plage de {} octets",
                        self.request.range.end - self.request.range.start
                    ),
                )
            })
    }
    fn bytes(&self, at: Place, n: u64) -> Result<Vec<u8>> {
        let end = self.checked(at, n)?;
        self.source
            .slice(at.pos..end)
            .map_err(|e| Error::new(at.line, format!("0x{:X} — {e}", at.pos)))
    }
    fn resolve<'a>(&'a self, mut ty: &'a str, line: usize) -> Result<&'a str> {
        for _ in 0..=self.budget.limits.depth.min(32) {
            if let Some(Definition::Alias(target)) = self.program.types.get(ty) {
                ty = target;
            } else {
                return Ok(ty);
            }
        }
        Err(Error::new(
            line,
            "Cycle ou profondeur excessive dans les alias",
        ))
    }
    fn new_field(&mut self, name: &str, ty: &str, parent: &str, at: Place) -> Result<Field> {
        let path = if parent.is_empty() {
            name.to_owned()
        } else if name.starts_with('[') {
            format!("{parent}{name}")
        } else {
            format!("{parent}.{name}")
        };
        self.budget
            .field(at.line, at.depth, &path, at.pos - self.request.range.start)?;
        let mut f = Field::new(name, at.pos..at.pos, ty, "");
        f.path = path;
        f.big = at.big;
        f.line = Some(at.line);
        Ok(f)
    }
    fn number(&mut self, field: &mut Field, kind: Kind, at: Place) -> Result<i128> {
        let width = match kind {
            Kind::Int(n) | Kind::Uint(n) | Kind::Float(n) => n,
            _ => unreachable!(),
        };
        let data = self.bytes(at, width as u64)?;
        field.range.end += width as u64;
        field.kind = Some(kind);
        field.value = kind
            .decode(&data, at.big)
            .ok_or_else(|| Error::new(at.line, "Nombre non représentable"))?;
        if let Kind::Float(_) = kind {
            field.color = [202, 166, 255];
            return Ok(0);
        }
        let value = field
            .value
            .parse::<i128>()
            .map_err(|_| Error::new(at.line, "Nombre invalide"))?;
        self.values.insert(field.path.clone(), value);
        Ok(value)
    }
    fn text(&mut self, f: &mut Field, at: Place, n: Option<u64>) -> Result<()> {
        let cap = self.budget.limits.value_bytes.min(65536) as u64;
        let mut data = if let Some(n) = n {
            if n > cap {
                return Err(Error::new(at.line, "Chaîne trop longue"));
            }
            self.bytes(at, n)?
        } else {
            let mut s = Vec::new();
            for i in 0..=cap {
                let p = self.checked(at, i)?;
                let b = self.bytes(Place { pos: p, ..at }, 1)?[0];
                if b == 0 {
                    s.push(0);
                    break;
                }
                if i == cap {
                    return Err(Error::new(
                        at.line,
                        "Chaîne sans terminaison dans la limite autorisée",
                    ));
                }
                s.push(b);
            }
            s
        };
        f.range.end += data.len() as u64;
        if let Some(i) = data.iter().position(|&b| b == 0) {
            data.truncate(i);
        }
        self.budget.charge(at.line, 4 * data.len() + 2)?;
        f.value = format!("{:?}", String::from_utf8_lossy(&data));
        f.color = [186, 214, 138];
        Ok(())
    }
    fn bit(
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
            self.values.insert(field.path.clone(), v);
        }
        field.color = [255, 185, 96];
        Ok(())
    }
    fn padded(
        &mut self,
        decl: &Declaration,
        name: &str,
        parent: &str,
        at: Place,
        width: usize,
        packing: &mut Option<Unit>,
    ) -> Result<(Field, u64)> {
        let ty = self.resolve(&decl.ty, at.line)?;
        let (size, signed) = match scalar(ty, self.request.language) {
            Some(Scalar::Num(Kind::Uint(n))) => (n, false),
            Some(Scalar::Num(Kind::Int(n))) => (n, true),
            Some(Scalar::Char) => (1, true),
            _ => {
                return Err(Error::new(
                    at.line,
                    "Type entier attendu avant le champ de bits",
                ));
            }
        };
        if width > size * 8 {
            return Err(Error::new(
                at.line,
                "Champ plus large que son type de stockage",
            ));
        }
        if packing
            .as_ref()
            .is_none_or(|u| u.width != size || u.used + width > size * 8 || at.big != u.big)
        {
            self.checked(at, size as u64)?;
            *packing = Some(Unit {
                start: at.pos,
                width: size,
                used: 0,
                big: at.big,
            });
        }
        let u = packing.as_mut().unwrap();
        let loc = Place { pos: u.start, ..at };
        let mut f = self.new_field(name, &format!("{} : {width}", decl.ty), parent, loc)?;
        self.bit(&mut f, loc, u.used, width, signed)?;
        u.used += width;
        Ok((f, u.start + size as u64))
    }
    fn declaration(
        &mut self,
        d: &Declaration,
        name: &str,
        parent: &str,
        mut at: Place,
        packing: &mut Option<Unit>,
    ) -> Result<(Field, u64)> {
        at.line = d.line;
        at.big = d.big.unwrap_or(at.big);
        if let Some(expr) = &d.at {
            at.pos = self.address(expr, at)?;
        }
        if let Some(width) = d.bits {
            return self.padded(d, name, parent, at, width, packing);
        }
        *packing = None;
        let mut f = self.new_field(name, &d.ty, parent, at)?;
        let resolved = self.resolve(&d.ty, at.line)?.to_owned();
        if let Some(count) = &d.count {
            let n = match count {
                Count::Exact(value) => Some(self.value(value, parent, at)?),
                Count::UntilNull => None,
            };
            f.type_name = format!(
                "{}[{}]",
                d.ty,
                n.map_or_else(String::new, |v| v.to_string())
            );
            match scalar(&resolved, self.request.language) {
                Some(Scalar::Char) => self.text(&mut f, at, n)?,
                Some(Scalar::Padding) => {
                    let n =
                        n.ok_or_else(|| Error::new(at.line, "Taille du remplissage attendue"))?;
                    f.range.end = self.checked(at, n)?;
                    f.value = format!("{n} o");
                }
                _ => {
                    let n = n.ok_or_else(|| {
                        Error::new(at.line, "Taille explicite attendue pour ce tableau")
                    })?;
                    if n > self
                        .budget
                        .limits
                        .fields
                        .min(100_000)
                        .saturating_sub(self.budget.fields) as u64
                    {
                        return Err(Error::new(
                            at.line,
                            "Nombre maximal de champs dépassé par le tableau",
                        ));
                    }
                    f.color = [114, 211, 183];
                    for i in 0..n {
                        let loc = Place {
                            pos: f.range.end,
                            depth: at.depth + 1,
                            ..at
                        };
                        let mut child = self.new_field(&format!("[{i}]"), &d.ty, &f.path, loc)?;
                        self.one(&mut child, &resolved, loc)?;
                        f.range.end = child.range.end;
                        f.children.push(child);
                    }
                }
            }
        } else {
            self.one(&mut f, &resolved, at)?;
        }
        let end = f.range.end;
        Ok((f, end))
    }
    fn one(&mut self, f: &mut Field, ty: &str, at: Place) -> Result<()> {
        if let Some(s) = scalar(ty, self.request.language) {
            match s {
                Scalar::Num(kind) => {
                    self.number(f, kind, at)?;
                }
                Scalar::Char => self.text(f, at, Some(1))?,
                Scalar::String => self.text(f, at, None)?,
                Scalar::Padding => {
                    return Err(Error::new(
                        at.line,
                        "Indiquez le nombre d’octets de remplissage",
                    ));
                }
            }
            return Ok(());
        }
        let def = self
            .program
            .types
            .get(ty)
            .ok_or_else(|| Error::new(at.line, format!("Type inconnu « {ty} »")))?;
        f.color = [114, 211, 183];
        match def {
            Definition::Alias(_) => unreachable!(),
            Definition::Enum { repr, names } => {
                let ty = self.resolve(repr, at.line)?;
                let Some(Scalar::Num(kind @ (Kind::Int(_) | Kind::Uint(_)))) =
                    scalar(ty, self.request.language)
                else {
                    return Err(Error::new(
                        at.line,
                        "Type entier attendu pour une énumération",
                    ));
                };
                let n = self.number(f, kind, at)?;
                if let Some(name) = names.get(&n) {
                    f.value = format!("{name} ({n})");
                }
                f.kind = None;
            }
            Definition::Group { union, fields } => {
                let mut frame = Frame::new(
                    Place {
                        depth: at.depth + 1,
                        ..at
                    },
                    f.path.clone(),
                    *union,
                );
                self.group(fields, &mut frame)?;
                f.range.end = frame.end;
                f.children = frame.fields;
            }
            Definition::Bits(bits) => {
                let mut used = 0;
                for bit in bits {
                    let loc = Place {
                        line: bit.line,
                        depth: at.depth + 1,
                        ..at
                    };
                    let mut child =
                        self.new_field(&bit.name, &format!("{} bits", bit.width), &f.path, loc)?;
                    self.bit(&mut child, loc, used, bit.width, bit.signed)?;
                    used += bit.width;
                    f.range.end = child.range.end;
                    f.children.push(child);
                }
            }
        }
        Ok(())
    }
}
pub(super) fn read(
    program: &Program,
    source: &Snapshot,
    request: &Request,
    budget: &mut Budget<'_>,
) -> Result<Field> {
    let mut engine = Engine {
        program,
        source,
        request,
        budget,
        values: BTreeMap::new(),
        locals: vec![BTreeMap::new()],
        frame_base: 0,
        calls: vec![],
        steps: 0,
        nesting: 0,
    };
    let at = Place {
        pos: request.range.start,
        big: request.big,
        depth: 1,
        line: 1,
    };
    let mut root = Field::group(request.language.name(), request.range.clone());
    root.path = root.name.clone();
    let mut packing = None;
    if let Some(place) = &request.placement {
        if place.ty.len() > 128
            || place.ty.is_empty()
            || !place
                .ty
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(Error::new(1, "Nom de type invalide"));
        }
        let d = Declaration {
            line: 1,
            ty: place.ty.clone(),
            name: "valeur".into(),
            count: place.count.map(|n| Count::Exact(Value::Number(n))),
            at: None,
            big: None,
            bits: None,
        };
        let (field, end) = engine.declaration(&d, &d.name, "", at, &mut packing)?;
        root.children.push(field);
        root.range.end = end;
        return Ok(root);
    }
    let mut frame = Frame::new(at, String::new(), false);
    if matches!(
        engine.sequence(&program.statements, &mut frame)?,
        Exit::Break | Exit::Continue
    ) {
        return Err(Error::new(frame.at.line, "Instruction hors d’une boucle"));
    }
    root.children = frame.fields;
    if root.children.is_empty() {
        return Err(Error::new(1, "Aucune variable à lire dans les données"));
    }
    Ok(root)
}
