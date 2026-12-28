mod bits;
mod controls;
mod conversion;
mod decode;
mod display;
mod files;
mod flow;
mod formats;
mod inspect;
mod opcode;
mod pages;
mod pattern;
mod pointer;
mod presentation;
mod reflection;
pub mod script;
mod sections;
mod text;
mod writer;
use super::{Budget, Error, Field, Language, Request, Result, parse::*};
use flow::{Exit, Frame, Locals};
use formats::Format;
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::inspector::Kind;
use std::collections::BTreeMap;
use std::sync::Arc;
pub use writer::Writer;

pub(super) fn builtin_constant(name: &str) -> Option<i128> {
    opcode::constant(name)
        .or_else(|| (name == "NULL").then_some(0))
        .or_else(|| presentation::named_color(name))
        .or_else(|| display::constant(name))
        .or_else(|| flow::environment::constant(name))
        .or_else(|| flow::charset::constant(name))
        .or_else(|| flow::checksums::constant(name))
        .or_else(|| flow::operations::constant(name))
        .or_else(|| flow::search::constant(name))
}

#[derive(Clone, Copy)]
enum Scalar {
    Num(Kind),
    Wide(usize, bool),
    Char,
    WideChar,
    String,
    WideString,
    Format(Format),
    Opcode,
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
            "u96" => return Some(Scalar::Wide(12, false)),
            "u128" => return Some(Scalar::Wide(16, false)),
            "s8" => Int(1),
            "s16" => Int(2),
            "s24" => Int(3),
            "s32" => Int(4),
            "s48" => Int(6),
            "s64" => Int(8),
            "s96" => return Some(Scalar::Wide(12, true)),
            "s128" => return Some(Scalar::Wide(16, true)),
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
            "dosdate" => return Some(Scalar::Format(Format::Date)),
            "dostime" => return Some(Scalar::Format(Format::Time)),
            "time_t" => return Some(Scalar::Format(Format::Unix)),
            "time64_t" => return Some(Scalar::Format(Format::Unix64)),
            "filetime" => return Some(Scalar::Format(Format::File)),
            "oletime" => return Some(Scalar::Format(Format::Ole)),
            "guid" => return Some(Scalar::Format(Format::Guid)),
            "opcode" => return Some(Scalar::Opcode),
            "wchar_t" => return Some(Scalar::WideChar),
            "wstring" => return Some(Scalar::WideString),
            "string" => return Some(Scalar::String),
            _ => return None,
        },
    };
    Some(Scalar::Num(kind))
}

#[derive(Clone, Copy)]
struct Place {
    section: u64,
    lower: u64,
    upper: u64,
    pos: u64,
    big: bool,
    depth: usize,
    line: usize,
}
#[derive(Clone)]
struct Unit {
    generation: usize,
    start: u64,
    width: usize,
    used: usize,
    big: bool,
}

struct Engine<'a, 'b> {
    program: &'a Arc<Program>,
    writing: bool,
    output: super::Output,
    memory: sections::Memory,
    directory: Option<Box<flow::directories::Directory>>,
    launch: &'a super::EditorState,
    clipboard: Option<Box<flow::clipboard::Clipboard>>,
    search: Option<Box<flow::search::Cursor>>,
    display: display::Display,
    random: Option<rand::rngs::SmallRng>,
    objects: BTreeMap<String, inspect::Object>,
    links: Vec<BTreeMap<String, String>>,
    bits: bits::Settings,
    formats: opcode::State,
    text_index: Option<(Snapshot, Arc<hexaforge_editor::lines::Index>)>,
    source: Snapshot,
    script: Option<Box<script::State<'a>>>,
    request: Request,
    budget: &'a mut Budget<'b>,
    values: BTreeMap<String, i128>,
    strings: BTreeMap<String, super::string::Units>,
    aliases: BTreeMap<String, String>,
    windows: &'a super::pages::Windows,
    pending: BTreeMap<String, pages::Pending>,
    loaded: std::collections::BTreeSet<String>,
    locals: Vec<Locals>,
    recorded: Vec<super::LocalValue>,
    slots: BTreeMap<(usize, String, usize), usize>,
    frame_base: usize,
    protected_scopes: usize,
    calls: Vec<(String, usize)>,
    steps: usize,
    nesting: usize,
    checkpoints: usize,
}
impl Engine<'_, '_> {
    // A nested script function may have resized its target since an enclosing
    // frame was created. Never read a byte of the original unselected suffix.
    fn current_place(&self, mut at: Place) -> Place {
        if self.script.is_some() {
            at.upper = self.request.range.end;
            at.pos = at.pos.min(at.upper);
        }
        at
    }

    fn checked(&self, at: Place, n: u64) -> Result<u64> {
        at.pos
            .checked_add(n)
            .filter(|&end| end <= self.current_place(at).upper && at.pos >= at.lower)
            .ok_or_else(|| {
                Error::data(
                    at.line,
                    say!("Lecture tronquée à 0x{:X} · {n} octets demandés" => "Truncated read at 0x{:X} · {n} bytes requested", at.pos),
                )
            })
    }
    fn address(&mut self, value: &Value, at: Place) -> Result<u64> {
        let offset = self.value(value, "", at)?;
        at.lower
            .checked_add(offset)
            .filter(|&p| p >= at.lower && p <= at.upper)
            .ok_or_else(|| {
                Error::data(
                    at.line,
                    say!(
                        "Position 0x{offset:X} hors de la plage de {} octets" => "Offset 0x{offset:X} outside the {}-byte range",
                        at.upper - at.lower
                    ),
                )
            })
    }
    fn bytes(&self, at: Place, n: u64) -> Result<Vec<u8>> {
        let end = self.checked(at, n)?;
        if at.section != 0 {
            return self.memory.slice(at.section, at.pos..end, at.line);
        }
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
            tr("Cycle ou profondeur excessive dans les alias"),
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
        self.budget.field(
            at.line,
            at.depth,
            &path,
            at.pos.saturating_sub(self.request.range.start),
        )?;
        let mut f = Field::new(name, at.pos..at.pos, ty, "");
        f.path = path;
        self.memory
            .reflection
            .allocate_color(&f.path, self.budget, at.line)?;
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
            .ok_or_else(|| Error::new(at.line, tr("Nombre non représentable")))?;
        if let Kind::Float(_) = kind {
            field.color = [202, 166, 255];
            let n = flow::decoded_real(kind, &data, at.big, at.line)?;
            self.memory.reals.insert(field.path.clone(), n);
            return Ok(0);
        }
        let value = field
            .value
            .parse::<i128>()
            .map_err(|_| Error::new(at.line, tr("Nombre invalide")))?;
        field.integer = Some(value);
        self.values.insert(field.path.clone(), value);
        Ok(value)
    }
    fn wide_number(
        &mut self,
        field: &mut Field,
        width: usize,
        signed: bool,
        at: Place,
    ) -> Result<()> {
        let mut data = self.bytes(at, width as u64)?;
        if at.big {
            data.reverse();
        }
        let negative = signed && data[width - 1] & 0x80 != 0;
        let mut raw = [if negative { 0xff } else { 0 }; 16];
        raw[..width].copy_from_slice(&data);
        field.range.end += width as u64;
        field.read_only = true;
        let value = i128::from_le_bytes(raw);
        if !signed && value < 0 {
            let n = u128::from_le_bytes(raw);
            self.budget.charge(at.line, field.path.len() + 64)?;
            self.memory.wide.insert(field.path.clone(), n);
            field.value = n.to_string();
        } else {
            field.value = value.to_string();
            field.integer = Some(value);
            self.values.insert(field.path.clone(), value);
        }
        Ok(())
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
        if let Some(expr) = &d.at {
            at.pos = self.address(expr, at)?;
        }
        if let Some(pointer) = &d.pointer {
            *packing = None;
            self.bits.reset_shift();
            return self.pointer(d, pointer, name, parent, at);
        }
        self.contents(d, name, parent, at, packing)
    }

    fn contents(
        &mut self,
        d: &Declaration,
        name: &str,
        parent: &str,
        mut at: Place,
        packing: &mut Option<Unit>,
    ) -> Result<(Field, u64)> {
        at.big = d.big.unwrap_or(at.big);
        let resolved = self.resolve(&d.ty, at.line)?.to_owned();
        if d.big.is_none()
            && matches!(
                self.program.types.get(&resolved),
                Some(Definition::Bits { order: None, .. })
            )
            && let Some(big) = self.program.pragmas.bit_order
        {
            at.big = big;
        }
        let style = self.style(d)?;
        if style.size.is_some() && d.bits.is_some() {
            return Err(Error::new(
                at.line,
                tr("size incompatible avec les champs de bits"),
            ));
        }
        let declared = style.size.is_some();
        if self.request.language == Language::Pattern
            && let Some(format) = resolved.strip_prefix("builtin::hex::dec::")
        {
            if d.count.is_some() || declared {
                return Err(Error::new(
                    at.line,
                    tr("Le décodeur utilise la taille du champ source"),
                ));
            }
            *packing = None;
            self.bits.reset_shift();
            let mut field = self.new_field(name, format, parent, at)?;
            self.decode(&mut field, &d.args, parent, at)?;
            self.present(&mut field, &style, at)?;
            let end = field.range.end;
            return Ok((field, end));
        }
        if !d.args.is_empty()
            && (!matches!(
                self.program.types.get(&resolved),
                Some(Definition::Group { .. })
            ) || declared)
        {
            return Err(Error::new(
                d.line,
                tr("Arguments attendus sur une structure ou union sans taille différée"),
            ));
        }
        if let Some(width) = d.bits {
            let (mut f, end) = self.template_bits(d, name, parent, at, width, packing)?;
            self.decorate(&mut f, &resolved, &style, at)?;
            return Ok((f, end));
        }
        *packing = None;
        let group = matches!(
            self.program.types.get(&resolved),
            Some(Definition::Group { union: false, .. })
        );
        if !group || declared {
            self.bits.reset_shift();
        }
        let mut f = self.new_field(name, &d.ty, parent, at)?;
        if declared {
            self.remember(&f)?;
        }
        let declared = self.declared_size(&style, &resolved, parent, &f.path, at)?;
        let opcode = matches!(
            scalar(&resolved, self.request.language),
            Some(Scalar::Opcode)
        );
        if !opcode && style.disasm.is_some() {
            return Err(Error::new(
                at.line,
                tr("L’attribut disasm exige un champ Opcode"),
            ));
        }
        if opcode {
            let count = match &d.count {
                Some(Count::Exact(value)) => Some(self.value(value, parent, at)?),
                Some(Count::UntilNull) => {
                    return Err(Error::new(
                        at.line,
                        tr("Longueur en octets attendue pour Opcode"),
                    ));
                }
                None => None,
            };
            self.instructions(&mut f, at, count, &style, parent)?;
            self.decorate(&mut f, &resolved, &style, at)?;
        } else if let Some(count) = &d.count {
            let color_array = style.edit == Some(Edit::Color)
                && scalar(&resolved, self.request.language).is_some();
            let n = match count {
                Count::Exact(value) => Some(self.value(value, parent, at)?),
                Count::UntilNull => None,
            };
            if n.is_some_and(|n| n > self.program.pragmas.array) {
                return Err(Error::new(
                    at.line,
                    tr("Nombre d’éléments supérieur à array_limit"),
                ));
            }
            f.type_name = format!(
                "{}[{}]",
                d.ty,
                n.map_or_else(String::new, |v| v.to_string())
            );
            match scalar(&resolved, self.request.language) {
                Some(Scalar::Char) => self.text(&mut f, at, n, false, false)?,
                Some(Scalar::WideChar) => self.text(&mut f, at, n, true, false)?,
                Some(Scalar::Padding) => {
                    let n =
                        n.ok_or_else(|| Error::new(at.line, tr("Taille du remplissage attendue")))?;
                    f.range.end = self.checked(at, n)?;
                    f.value = format!("{n} o");
                }
                _ => {
                    let n = n.ok_or_else(|| {
                        Error::new(at.line, tr("Taille explicite attendue pour ce tableau"))
                    })?;
                    if !color_array
                        && let Some(stride) =
                            self.page_stride(&resolved, n, &style, declared, d.line)?
                    {
                        self.defer(&mut f, &resolved, at, Some(n), stride, &style)?;
                        self.present(&mut f, &style, at)?;
                        f.read_only = style.edit == Some(Edit::None);
                        let end = f.range.end;
                        return Ok((f, end));
                    }
                    if n > self
                        .budget
                        .limits
                        .fields
                        .min(100_000)
                        .saturating_sub(self.budget.fields) as u64
                    {
                        return Err(Error::new(
                            at.line,
                            tr("Nombre maximal de champs dépassé par le tableau"),
                        ));
                    }
                    f.color = [114, 211, 183];
                    let previous = self.memory.reflection.index;
                    for i in 0..n {
                        self.memory.reflection.index = i;
                        let loc = Place {
                            pos: f.range.end,
                            depth: at.depth + 1,
                            ..at
                        };
                        let mut child = self.new_field(&format!("[{i}]"), &d.ty, &f.path, loc)?;
                        if let Some(size) = declared {
                            self.sized(&mut child, &resolved, loc, size)?;
                        } else {
                            self.one(&mut child, &resolved, loc, &d.args, parent)?;
                        }
                        if !color_array {
                            self.decorate(&mut child, &resolved, &style, loc)?;
                        }
                        self.remember(&child)?;
                        f.range.end = child.range.end;
                        f.children.push(child);
                    }
                    self.memory.reflection.index = previous;
                }
            }
            if color_array
                || matches!(
                    scalar(&resolved, self.request.language),
                    Some(Scalar::Char | Scalar::WideChar)
                )
            {
                self.decorate(&mut f, &resolved, &style, at)?;
            } else {
                self.present(&mut f, &style, at)?;
                if style.edit == Some(Edit::None) {
                    f.read_only = true;
                }
            }
        } else {
            if let Some(size) = declared {
                if style.edit == Some(Edit::Color) {
                    self.sized(&mut f, &resolved, at, size)?;
                } else {
                    self.defer(&mut f, &resolved, at, None, size, &style)?;
                }
            } else {
                self.one(&mut f, &resolved, at, &d.args, parent)?;
            }
            self.decorate(&mut f, &resolved, &style, at)?;
        }
        if group
            && self.request.language == Language::Pattern
            && let Some(first) = f.children.first()
        {
            f.range.start = f.range.start.min(first.range.start);
        }
        let end = f.range.end;
        Ok((f, end))
    }
    fn one(
        &mut self,
        f: &mut Field,
        ty: &str,
        at: Place,
        args: &[Value],
        parent: &str,
    ) -> Result<()> {
        if let Some(s) = scalar(ty, self.request.language) {
            match s {
                Scalar::Num(kind) => {
                    self.number(f, kind, at)?;
                }
                Scalar::Wide(width, signed) => self.wide_number(f, width, signed, at)?,
                Scalar::Format(kind) => self.formatted(f, kind, at)?,
                Scalar::Opcode => {
                    return Err(Error::new(at.line, tr("Mode de décodage Opcode manquant")));
                }
                Scalar::Char => self.text(f, at, Some(1), false, true)?,
                Scalar::WideChar => self.text(f, at, Some(1), true, true)?,
                Scalar::String => self.text(f, at, None, false, false)?,
                Scalar::WideString => self.text(f, at, None, true, false)?,
                Scalar::Padding => {
                    return Err(Error::new(
                        at.line,
                        tr("Indiquez le nombre d’octets de remplissage"),
                    ));
                }
            }
            return Ok(());
        }
        let def = self.program.types.get(ty).ok_or_else(|| {
            Error::new(
                at.line,
                say!("Type inconnu « {ty} »" => "Unknown type “{ty}”"),
            )
        })?;
        f.color = [114, 211, 183];
        match def {
            Definition::Alias(_) => unreachable!(),
            Definition::Enum { repr, names } => {
                let ty = self.resolve(repr, at.line)?;
                match scalar(ty, self.request.language) {
                    Some(Scalar::Num(kind @ (Kind::Int(_) | Kind::Uint(_)))) => {
                        self.number(f, kind, at)?;
                    }
                    Some(Scalar::Wide(width, signed)) => self.wide_number(f, width, signed, at)?,
                    _ => {
                        return Err(Error::new(
                            at.line,
                            tr("Type entier attendu pour une énumération"),
                        ));
                    }
                }
                if let Some(n) = f.integer
                    && let Some(name) = names.get(&n)
                {
                    f.value = format!("{name} ({n})");
                }
                f.kind = None;
            }
            Definition::Group {
                union,
                fields,
                parameters,
            } => {
                if !parameters.is_empty() || !args.is_empty() {
                    let values = self.arguments(parameters, args, parent, at)?;
                    self.bind(parameters, values, &f.path, at)?;
                }
                self.remember(f)?;
                if self.program.reflect {
                    self.memory.reflection.record(f, self.budget, at.line)?;
                }
                let mut frame = Frame::new(
                    Place {
                        depth: at.depth + 1,
                        ..at
                    },
                    f.path.clone(),
                    *union,
                );
                self.group(fields, &mut frame)?;
                if !parameters.is_empty() {
                    self.unbind();
                }
                f.range.end = frame.end;
                if let Some(first) = frame.fields.first()
                    && (self.request.language == Language::Pattern || first.bit_range.is_some())
                {
                    f.range.start = f.range.start.min(first.range.start);
                }
                f.children = frame.fields;
                if *union {
                    self.bits.reset_shift();
                }
            }
            Definition::Bits { members, order } => {
                let mut used = 0;
                let size = order
                    .as_ref()
                    .map_or_else(|| members.iter().map(|b| b.width).sum(), |o| o.size);
                f.range.end = self.checked(at, size.div_ceil(8) as u64)?;
                let reverse = order.as_ref().is_some_and(|o| o.most_first != at.big);
                for bit in members {
                    let loc = Place {
                        line: bit.line,
                        depth: at.depth + 1,
                        ..at
                    };
                    let mut child =
                        self.new_field(&bit.name, &format!("{} bits", bit.width), &f.path, loc)?;
                    let first = if reverse {
                        size - used - bit.width
                    } else {
                        used
                    };
                    self.bit(&mut child, loc, first, bit.width, bit.signed)?;
                    used += bit.width;
                    f.children.push(child);
                }
            }
        }
        Ok(())
    }
}
impl<'a, 'b> Engine<'a, 'b> {
    fn new(
        program: &'a Arc<Program>,
        source: &'a Snapshot,
        request: &'a Request,
        budget: &'a mut Budget<'b>,
        windows: &'a super::pages::Windows,
    ) -> Self {
        Engine {
            writing: false,
            output: Default::default(),
            memory: Default::default(),
            directory: None,
            launch: &request.editor,
            clipboard: None,
            search: None,
            display: Default::default(),
            random: None,
            objects: BTreeMap::new(),
            links: Vec::new(),
            bits: Default::default(),
            formats: Default::default(),
            text_index: None,
            program,
            source: source.clone(),
            script: None,
            request: request.clone(),
            budget,
            values: BTreeMap::new(),
            strings: BTreeMap::new(),
            windows,
            aliases: BTreeMap::new(),
            pending: BTreeMap::new(),
            loaded: Default::default(),
            locals: vec![Locals::default()],
            recorded: vec![],
            slots: BTreeMap::new(),
            frame_base: 0,
            protected_scopes: 0,
            calls: vec![],
            steps: 0,
            nesting: 0,
            checkpoints: 0,
        }
    }
}

pub(super) fn read(
    program: &Arc<Program>,
    source: &Snapshot,
    request: &Request,
    budget: &mut Budget<'_>,
    windows: &super::pages::Windows,
) -> Result<(Field, Box<super::Variables>)> {
    let mut engine = Engine::new(program, source, request, budget, windows);
    if request.language == Language::Pattern {
        engine.mount_resources()?;
    }
    let at = Place {
        section: 0,
        lower: request.range.start,
        upper: request.range.end,
        pos: request.range.start,
        big: program.pragmas.endian.unwrap_or(request.big),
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
            return Err(Error::new(1, tr("Nom de type invalide")));
        }
        let d = Declaration {
            pointer: None,
            line: 1,
            ty: place.ty.clone(),
            name: "valeur".into(),
            count: place.count.map(|n| Count::Exact(Value::Number(n))),
            at: None,
            section: None,
            big: None,
            bits: None,
            attrs: Attributes::default(),
            args: vec![],
            repeated: false,
        };
        let (field, end) = engine.declaration(&d, &d.name, "", at, &mut packing)?;
        root.children.push(field);
        root.range.end = end;
        return Ok(engine.visible(root));
    }
    let mut frame = Frame::new(at, String::new(), false);
    let exit = engine
        .sequence(&program.statements, &mut frame)
        .map_err(|mut error| {
            if !engine.output.text.is_empty() || !engine.output.warnings.is_empty() {
                error.output = Some(Box::new(std::mem::take(&mut engine.output)));
            }
            error
        })?;
    if matches!(exit, Exit::Break | Exit::Continue) {
        return Err(Error::new(
            frame.at.line,
            tr("Instruction hors d’une boucle"),
        ));
    }
    root.children = frame.fields;
    if root.children.is_empty()
        && !engine
            .recorded
            .iter()
            .any(|v| matches!(v.binding, super::Binding::Output { .. }))
        && engine.memory.output.is_empty()
        && engine.output.text.is_empty()
        && engine.output.file.is_none()
        && engine.output.warnings.is_empty()
        && engine.output.status.is_none()
    {
        return Err(Error::new(1, tr("Aucune variable à lire dans les données")));
    }
    Ok(engine.visible(root))
}
