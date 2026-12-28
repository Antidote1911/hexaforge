mod attempt;
mod binary;
mod calendar;
pub(super) mod charset;
pub(super) mod checksums;
pub(super) mod clipboard;
mod controls;
pub(super) mod directories;
mod enums;
pub(super) mod environment;
mod formatting;
mod insert;
mod library;
mod lines;
use crate::language::{Binding, EnvValue, api, arithmetic::binary};
use hexaforge_core::language::tr;
use hexaforge_core::say;
mod math;
mod memory;
mod numeric;
pub(super) use numeric::Numeric;
pub(super) use numeric::decoded_real;
pub(super) mod operations;
mod parameters;
mod random;
pub(super) mod search;
mod sort;
mod strings;
mod time;
use super::*;

#[derive(Default, Clone)]
pub(super) struct Locals {
    numbers: BTreeMap<String, Local>,
    texts: BTreeMap<String, (EnvValue, usize)>,
    records: BTreeMap<String, String>,
    integers: BTreeMap<String, operations::Integers>,
    results: BTreeMap<String, search::Results>,
    listings: BTreeMap<String, directories::Listing>,
    strings: BTreeMap<String, strings::LocalString>,
    passed: BTreeMap<String, Passed>,
}

#[derive(Clone)]
pub(super) enum Passed {
    Scalar(EnvValue),
    Pack(Vec<EnvValue>),
}

impl Locals {
    fn ty(&self, name: &str) -> Option<&str> {
        self.numbers
            .get(name)
            .map(|local| local.ty.as_str())
            .or_else(|| self.results.get(name).map(|a| a.ty))
            .or_else(|| self.integers.get(name).map(|a| a.ty.as_str()))
            .or_else(|| self.texts.contains_key(name).then_some("str"))
            .or_else(|| self.records.get(name).map(String::as_str))
            .or_else(|| self.listings.contains_key(name).then_some("TFileList"))
            .or_else(|| self.strings.get(name).map(|local| local.ty.as_str()))
            .or_else(|| self.passed.contains_key(name).then_some("auto"))
    }
}

#[derive(Clone)]
struct Local {
    reference: Option<(usize, String)>,
    slot: usize,
    value: Numeric,
    ty: String,
    fixed: bool,
}
pub(super) struct Frame {
    pub at: Place,
    start: u64,
    pub end: u64,
    union: bool,
    packing: Option<Unit>,
    parent: String,
    pub fields: Vec<Field>,
    loops: usize,
    counts: BTreeMap<String, usize>,
}
impl Frame {
    pub fn new(at: Place, parent: String, union: bool) -> Self {
        Self {
            at,
            start: at.pos,
            end: at.pos,
            union,
            packing: None,
            parent,
            fields: vec![],
            loops: 0,
            counts: BTreeMap::new(),
        }
    }
}
#[derive(PartialEq)]
pub(super) enum Exit {
    Next,
    Break,
    Continue,
    Return(Option<i128>),
    Real(f64),
    Wide(u128),
    Text(crate::language::string::Units),
}

impl Engine<'_, '_> {
    fn tick(&mut self, at: Place) -> Result<()> {
        self.steps += 1;
        if self.steps > 250_000 {
            return Err(Error::new(
                at.line,
                tr("Limite de 250 000 opérations atteinte"),
            ));
        }
        if self.steps.is_multiple_of(128) {
            self.budget
                .check(at.line, at.pos.saturating_sub(self.request.range.start))?;
        }
        Ok(())
    }
    fn enter(&mut self, at: Place) -> Result<()> {
        self.tick(at)?;
        if self.nesting >= self.program.pragmas.depth.min(48) {
            return Err(Error::new(
                at.line,
                tr("Imbrication excessive des calculs et appels"),
            ));
        }
        self.nesting += 1;
        Ok(())
    }
    fn cast(&self, ty: &str, v: i128, line: usize) -> Result<i128> {
        let ty = self.resolve(ty, line)?;
        let ty = match self.program.types.get(ty) {
            Some(Definition::Enum { repr, .. }) if self.request.language == Language::Template => {
                self.resolve(repr, line)?
            }
            _ => ty,
        };
        if ty == "auto" {
            return Ok(v);
        }
        if ty == "bool" {
            return Ok(i128::from(v != 0));
        }
        let (width, signed) = match scalar(ty, self.request.language) {
            Some(Scalar::Num(Kind::Uint(n))) => (n * 8, false),
            Some(Scalar::Num(Kind::Int(n))) => (n * 8, true),
            Some(Scalar::Wide(16, signed)) => {
                if !signed && v < 0 {
                    return Err(Error::new(
                        line,
                        tr("Valeur u128 hors de la plage de calcul i128"),
                    ));
                }
                return Ok(v);
            }
            Some(Scalar::Wide(_, signed)) => (96, signed),
            Some(Scalar::Char) => (8, false),
            Some(Scalar::WideChar) => (16, false),
            Some(Scalar::Format(Format::Date | Format::Time)) => (16, false),
            Some(Scalar::Format(Format::Unix)) => (32, true),
            Some(Scalar::Format(Format::Unix64)) => (64, true),
            Some(Scalar::Format(Format::File)) => (64, false),
            _ => {
                return Err(Error::new(
                    line,
                    say!("Type entier ou fonction inconnue « {ty} »" => "Unknown integer type or function “{ty}”"),
                ));
            }
        };
        let modulus = 1i128 << width;
        let n = v.rem_euclid(modulus);
        Ok(if signed && n >= modulus / 2 {
            n - modulus
        } else {
            n
        })
    }
    fn visible_scope(&self, name: &str) -> Option<usize> {
        (self.frame_base..self.locals.len())
            .rev()
            .chain(std::iter::once(0))
            .find(|&i| self.locals[i].ty(name).is_some())
    }
    pub(super) fn local_type(&self, name: &str) -> Option<&str> {
        self.locals[self.visible_scope(name)?].ty(name)
    }
    pub(super) fn passed(&self, name: &str) -> Option<&Passed> {
        self.locals[self.visible_scope(name)?].passed.get(name)
    }
    pub(super) fn pattern_local_text(&self, name: &str) -> Option<&EnvValue> {
        self.locals[self.visible_scope(name)?]
            .texts
            .get(name)
            .map(|s| &s.0)
    }

    fn text_operand(&self, expr: &Value) -> bool {
        match expr {
            Value::Text(_) => true,
            Value::Call(name, _) => matches!(
                name.as_str(),
                "builtin::std::mem::read_string"
                    | "builtin::hex::dec::encode"
                    | "builtin::hex::dec::decode"
                    | "builtin::hex::dec::demangle"
                    | "builtin::std::file::read"
                    | "builtin::hex::http::get"
                    | "builtin::std::string::substr"
                    | "builtin::std::time::format"
                    | "builtin::std::core::formatted_value"
                    | "builtin::std::core::get_attribute_argument"
                    | "builtin::std::format"
            ),
            Value::Name(name) => {
                self.pattern_local_text(name).is_some()
                    || matches!(self.passed(name), Some(Passed::Scalar(v)) if v.bytes().is_some())
            }
            _ => false,
        }
    }
    fn local_scope(&self, name: &str) -> Option<usize> {
        self.visible_scope(name)
            .filter(|&i| self.locals[i].numbers.contains_key(name))
    }
    pub(super) fn local(
        &mut self,
        ty: &str,
        name: &str,
        v: i128,
        fixed: bool,
        line: usize,
        parent: &str,
    ) -> Result<()> {
        self.local_numeric(ty, name, Numeric::Int(v), fixed, line, parent)
    }
    fn local_numeric(
        &mut self,
        ty: &str,
        name: &str,
        v: Numeric,
        fixed: bool,
        line: usize,
        parent: &str,
    ) -> Result<()> {
        let value = self.convert(ty, v, line)?;
        let slot = self.record_local(ty, name, 0, fixed, line, parent)?;
        value.record(&mut self.recorded[slot]);
        let scope = self.locals.last_mut().unwrap();
        scope.numbers.insert(
            name.into(),
            Local {
                reference: None,
                slot,
                value,
                ty: ty.into(),
                fixed,
            },
        );
        Ok(())
    }
    fn record_local(
        &mut self,
        ty: &str,
        name: &str,
        value: i128,
        fixed: bool,
        line: usize,
        parent: &str,
    ) -> Result<usize> {
        let scope = self.locals.last().unwrap();
        if scope.ty(name).is_some() {
            return Err(Error::new(
                line,
                say!("Variable « {name} » déjà définie" => "Variable “{name}” already defined"),
            ));
        }
        self.budget.charge(line, 144 + ty.len() + name.len())?;
        let path = if let Some((function, _)) = self.calls.last() {
            format!("{function}().{name}")
        } else if parent.is_empty() {
            name.into()
        } else {
            format!("{parent}.{name}")
        };
        // A nested local can shadow an output even on the same source line.
        let key = (line, path, self.locals.len());
        let slot = if let Some(&slot) = self.slots.get(&key) {
            self.recorded[slot].value = value;
            slot
        } else {
            self.budget.charge(line, 160 + 2 * key.1.len() + ty.len())?;
            let slot = self.recorded.len();
            self.recorded.push(crate::language::LocalValue {
                binding: Binding::Local,
                path: key.1.clone(),
                ty: ty.into(),
                line,
                value,
                text: None,
                fixed,
            });
            self.slots.insert(key, slot);
            slot
        };
        Ok(slot)
    }
    pub(super) fn lookup(&mut self, name: &str, parent: &str, line: usize) -> Result<i128> {
        if let Some(result) = self.search_member(name, line) {
            return result;
        }
        if let Some(n) = self.read_integer_element(name, line) {
            return n;
        }
        if let Some((list, member)) = self.list_member(name) {
            return list
                .count(member)
                .ok_or_else(|| Error::new(line, tr("Compteur TFileList attendu")));
        }
        if let Some(i) = self.local_scope(name) {
            return self
                .current_value(&self.locals[i].numbers[name])
                .integer(line);
        }
        if self.request.language == Language::Pattern && self.passed(name).is_some() {
            return Err(Error::new(
                line,
                say!("Argument entier attendu · {name}" => "Expected an integer argument · {name}"),
            ));
        }
        if self.request.language == Language::Template {
            if let Some((_, _, value)) = self.string_element(name, parent) {
                return Ok(value.into());
            }
            if let Some(n) = builtin_constant(name) {
                return Ok(n);
            }
            if name == "this" {
                return Ok(self
                    .values
                    .get(parent)
                    .copied()
                    .unwrap_or_else(|| i128::from(!parent.is_empty())));
            }
            if let Some(path) = self.explicit_path(name, parent) {
                return self
                    .field_value(&path, line)?
                    .ok_or_else(|| Error::new(line, say!("Membre entier inconnu « {name} »" => "Unknown integer member “{name}”")));
            }
        }
        for key in (!parent.is_empty())
            .then(|| format!("{parent}.{name}"))
            .as_deref()
            .into_iter()
            .chain([name])
        {
            if let Some(n) = self.field_value(key, line)? {
                return Ok(n);
            }
            if self.memory.wide.contains_key(key) {
                return Err(Error::new(
                    line,
                    say!("Valeur u128 hors de la plage de calcul i128 · {key}" => "u128 value outside the i128 calculation range · {key}"),
                ));
            }
        }
        self.program.constants.get(name).copied().ok_or_else(|| {
            Error::new(
                line,
                say!("Valeur entière inconnue « {name} »" => "Unknown integer value “{name}”"),
            )
        })
    }
    pub(super) fn value(&mut self, expr: &Value, parent: &str, at: Place) -> Result<u64> {
        u64::try_from(self.calculate(expr, parent, at)?)
            .map_err(|_| Error::new(at.line, tr("Longueur ou position hors limites")))
    }
    pub(super) fn calculate(&mut self, expr: &Value, parent: &str, at: Place) -> Result<i128> {
        self.numeric(expr, parent, at)?.integer(at.line)
    }
    pub(super) fn numeric(&mut self, expr: &Value, parent: &str, at: Place) -> Result<Numeric> {
        let at = self.current_place(at);
        self.enter(at)?;
        let result = self.numeric_inner(expr, parent, at);
        self.nesting -= 1;
        result
    }
    fn numeric_inner(&mut self, expr: &Value, parent: &str, at: Place) -> Result<Numeric> {
        let n = match expr {
            Value::Real(v) => return Numeric::real(*v, at.line),
            Value::Character(n, _) => i128::from(*n),
            Value::Text(_) | Value::Literal(_) => {
                return Err(Error::new(
                    at.line,
                    tr("Entier attendu à la place du texte"),
                ));
            }
            Value::Number(v) => i128::from(*v),
            Value::Position => i128::from(at.pos - self.base(at)),
            Value::Size => i128::from(self.request.range.end - self.request.range.start),
            Value::Member(..) => {
                let key = self.object_path(expr, parent, at)?;
                return self.lookup_numeric(&key, "", at.line);
            }
            Value::Name(name) => return self.lookup_numeric(name, parent, at.line),
            Value::Indexed(name, indices) => {
                let mut path = name.clone();
                for (index, suffix) in indices {
                    let i = self.value(index, parent, at)?;
                    path.push_str(&format!("[{i}]{suffix}"));
                    if path.len() > 2048 {
                        return Err(Error::new(at.line, tr("Chemin de champ trop long")));
                    }
                }
                return self.lookup_numeric(&path, parent, at.line);
            }
            Value::Binary(op, x, y)
                if self.request.language == Language::Pattern
                    && matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=")
                    && (self.text_operand(x) || self.text_operand(y)) =>
            {
                let left = self.pattern_value(x, parent, at)?;
                let right = self.pattern_value(y, parent, at)?;
                match (left.bytes(), right.bytes()) {
                    (Some(a), Some(b)) => binary(op, a.cmp(b) as i128, 0, at.line)?,
                    _ if op == "==" || op == "!=" => i128::from(op == "!="),
                    _ => {
                        return Err(Error::new(
                            at.line,
                            tr("Deux textes attendus pour la comparaison"),
                        ));
                    }
                }
            }
            Value::Binary(op, x, y)
                if matches!(op.as_str(), "==" | "!=" | "<" | ">" | "<=" | ">=")
                    && (self.is_string(x, parent) || self.is_string(y, parent)) =>
            {
                let (x, y) = self.string_pair(x, y, parent, at)?;
                binary(op, x.data.cmp(&y.data) as i128, 0, at.line)?
            }
            Value::Unary(..) | Value::Binary(..) | Value::Conditional(..) => {
                return self.numeric_op(expr, parent, at);
            }
            Value::Call(name, args)
                if self.request.language == Language::Pattern && memory::recognizes(name) =>
            {
                return self.memory_call(name, args, parent, at);
            }
            Value::Call(name, args)
                if self.request.language == Language::Pattern && name.starts_with(time::PREFIX) =>
            {
                return self.time_call(name, args, parent, at);
            }
            Value::Call(name, args)
                if self.program.reflect && name.starts_with(reflection::PREFIX) =>
            {
                return self.core_call(name, args, parent, at);
            }
            Value::Call(name, args)
                if self.request.language == Language::Pattern
                    && name.starts_with("builtin::std::hash::") =>
            {
                self.pattern_crc(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Pattern
                    && name.starts_with(files::PREFIX) =>
            {
                self.file_op(name, args, parent, at)?
            }
            Value::Call(name, args) if random::recognizes(name, self.request.language) => {
                return self.random_call(name, args, parent, at);
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && name == "SwapBytes" =>
            {
                let [value] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("SwapBytes attend une valeur")));
                };
                return self.typed_numeric(value, parent, at, true).map(|(_, n)| n);
            }
            Value::Call(name, args) if math::recognizes(name, self.request.language) => {
                return self.math_call(name, args, parent, at);
            }
            Value::Call(name, args)
                if name == "builtin::std::env" && self.request.language == Language::Pattern =>
            {
                return match self.env(args, at.line)? {
                    EnvValue::Float(v) => Numeric::real(v, at.line),
                    EnvValue::Integer(n) => Ok(Numeric::Int(n)),
                    EnvValue::Boolean(flag) => Ok(Numeric::Int(flag.into())),
                    _ => Err(Error::new(
                        at.line,
                        tr("Variable de modèle numérique attendue"),
                    )),
                };
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(name.as_str(), "Strlen" | "WStrlen") =>
            {
                let [expr] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("Une chaîne attendue")));
                };
                self.string_value(expr, parent, at)?
                    .convert(name == "WStrlen")
                    .len() as i128
            }
            Value::Call(name, args)
                if name == "sizeof"
                    || self.request.language == Language::Template
                        && matches!(
                            name.as_str(),
                            "startof" | "exists" | "function_exists" | "parentof"
                        ) =>
            {
                self.inspect(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(
                        name.as_str(),
                        "DisasmSetMode"
                            | "DisasmGetMode"
                            | "DisasmOpSizeFromFile"
                            | "DisasmOpSizeFromBuffer"
                            | "DisasmNumOps"
                            | "FEof"
                    ) =>
            {
                self.disasm_call(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(name.as_str(), "Atoi" | "Atoi64") =>
            {
                let [value] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("Une chaîne attendue pour Atoi")));
                };
                self.string_value(value, parent, at)?
                    .string()
                    .trim()
                    .parse::<i128>()
                    .map_err(|_| Error::new(at.line, tr("Nombre entier invalide")))?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && formatting::read_kind(name).is_some() =>
            {
                self.read_integer(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(name.as_str(), "ReadStringLength" | "ReadWStringLength") =>
            {
                let text = self.read_text(name, args, parent, at)?;
                self.budget.charge(at.line, text.data.len() * 2)?;
                text.data.len() as i128
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(name.as_str(), "FindFirst" | "FindNext")
                    || self.script.is_some() && name == "ReplaceAll" =>
            {
                self.find_call(name, args, parent, at)?
            }
            Value::Call(name, args) if self.script.is_some() && name == "HexOperation" => {
                self.hex_operation(args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && name == "Histogram" =>
            {
                self.histogram(args, parent, at)?
            }
            Value::Call(name, args)
                if self.script.is_some()
                    && matches!(name.as_str(), "SortLines" | "SortRecords") =>
            {
                self.sort_call(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::checksum(name) =>
            {
                self.checksum_call(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::text_query(name) =>
            {
                self.text_query(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::calendar_input(name) =>
            {
                self.parse_calendar(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::examines_text(name) =>
            {
                self.inspect_text(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::writes_buffer(name) =>
            {
                self.write_buffer(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::display_function(name) =>
            {
                self.display_call(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && (api::clipboard(name)
                        || self.script.is_some()
                            && matches!(
                                name.as_str(),
                                "CutToClipboard" | "PasteFromClipboard"
                            )) =>
            {
                self.clipboard_call(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::editor_control(name) =>
            {
                self.editor_control(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::editor_number(name) =>
            {
                self.editor_number(name, args, parent, at)?
            }
            Value::Call(name, args)
                if name.starts_with("builtin::std::")
                    && !name["builtin::std::".len()..].contains("::") =>
            {
                self.pattern_call(name, args, parent, at)?
            }
            Value::Call(name, args) if name == "builtin::hex::prv::get_information" => {
                let crate::language::EnvValue::Integer(n) = self.provider_info(args, at.line)?
                else {
                    return Err(Error::new(at.line, tr("Métadonnée entière attendue")));
                };
                n
            }
            Value::Call(name, args) if name.starts_with("builtin::") => {
                self.section_call(name, args, parent, at)?
            }
            Value::Call(name, args) => return self.call(name, args, parent, at),
        };
        Ok(Numeric::Int(n))
    }
    pub(super) fn call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        if let Some(external) = self.program.externals.get(name) {
            use crate::language::native::Binding;
            if let Some(binding) = Binding::resolve(name, external) {
                if args.len() != external.parameters.len() {
                    return Err(Error::new(
                        at.line,
                        say!("Nombre d’arguments incorrect · {name}" => "Wrong number of arguments · {name}"),
                    ));
                }
                let Some(consent) = self.budget.consent.as_mut() else {
                    return Err(Error::new(
                        at.line,
                        tr("Appel natif réservé à une évaluation manuelle autorisée"),
                    ));
                };
                let done = at.pos.saturating_sub(self.request.range.start);
                let before = std::time::Instant::now();
                let allowed = consent.allow(binding, &mut || {
                    !(self.budget.progress)(done, self.budget.total)
                });
                self.budget.start += before.elapsed();
                self.budget.check(at.line, done)?;
                if !allowed {
                    return Err(Error::new(
                        at.line,
                        say!("Appel natif refusé · {} · {name}" => "Native call denied · {} · {name}", binding.library()),
                    ));
                }
                let result = match binding {
                    Binding::ZstdVersion => i128::from(zstd::zstd_safe::version_number()),
                    Binding::ZstdBound => {
                        let n = usize::try_from(self.calculate(&args[0], parent, at)?)
                            .ok()
                            .filter(|n| *n <= isize::MAX as usize)
                            .ok_or_else(|| {
                                Error::new(at.line, tr("Taille Zstandard hors limites"))
                            })?;
                        zstd::compress_bound(n) as i128
                    }
                };
                return Ok(Numeric::Int(result));
            }
            return Err(Error::new(
                at.line,
                say!(
                    "Fonction externe « {name} » de « {} » indisponible · aucune bibliothèque native chargée" => "External function “{name}” from “{}” unavailable · no native library loaded",
                    external.library
                ),
            ));
        }
        let Some(f) = self.program.functions.get(name) else {
            if let [v] = args
                && (matches!(name, "auto" | "bool")
                    || scalar(self.resolve(name, at.line)?, self.request.language).is_some())
            {
                let v = self.numeric(v, parent, at)?;
                return self.convert(name, v, at.line);
            }
            // Reject unavailable host calls before evaluating arguments. A user
            // function with the same spelling has already been resolved above.
            if self.request.language == Language::Template {
                if let Some(reason) = api::restriction(name) {
                    return Err(Error::new(
                        at.line,
                        say!("Fonction « {name} » indisponible. {reason}" => "Function “{name}” unavailable. {reason}"),
                    ));
                }
                if self.script.is_none() && api::script_profile(name).is_some() {
                    return Err(Error::new(
                        at.line,
                        say!("Fonction « {name} » réservée aux scripts .1sc" => "Function “{name}” is reserved for .1sc scripts"),
                    ));
                }
            }
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(self.calculate(arg, parent, at)?);
            }
            if self.request.language == Language::Template
                && let Some(result) = self.bits.call(name, &values, at.big)
            {
                return Ok(Numeric::Int(result));
            }
            return Err(Error::new(
                at.line,
                say!("Fonction inconnue « {name} »" => "Unknown function “{name}”"),
            ));
        };
        let exit = self.invoke(name, f, args, parent, at)?;
        match (exit, f.result.as_deref()) {
            (Exit::Return(Some(_)) | Exit::Real(_) | Exit::Wide(_), Some("void")) => Err(
                Error::new(at.line, tr("Une fonction void ne renvoie pas de valeur")),
            ),
            (Exit::Return(Some(n)), ty) => {
                self.convert(ty.unwrap_or("auto"), Numeric::Int(n), at.line)
            }
            (Exit::Real(n), ty) => self.convert(ty.unwrap_or("auto"), Numeric::Real(n), at.line),
            (Exit::Wide(n), ty) => self.convert(ty.unwrap_or("auto"), Numeric::Wide(n), at.line),
            (Exit::Next | Exit::Return(None), Some("void") | None) => Ok(Numeric::Int(0)),
            _ => Err(Error::new(
                at.line,
                say!("Retour manquant dans « {name} »" => "Missing return in “{name}”"),
            )),
        }
    }
    pub(super) fn invoke(
        &mut self,
        name: &str,
        f: &Function,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Exit> {
        let values = self.arguments(&f.args, args, parent, at)?;
        let base = std::mem::replace(&mut self.frame_base, self.locals.len());
        self.calls.push((name.into(), at.line));
        self.bind(&f.args, values, "", at)?;
        let mut frame = Frame::new(at, String::new(), false);
        let exit = self.sequence(&f.body, &mut frame)?;
        self.calls.pop();
        self.unbind();
        self.frame_base = base;
        Ok(exit)
    }
    pub(super) fn sequence(&mut self, list: &[Statement], frame: &mut Frame) -> Result<Exit> {
        self.enter(frame.at)?;
        for s in list {
            let version = self.memory.reflection.endian_version;
            let code = match self.execute(s, frame) {
                Ok(code) => code,
                Err(error) => {
                    if (!error.recoverable || self.checkpoints == 0)
                        && self
                            .budget
                            .debugger
                            .as_ref()
                            .is_some_and(|d| d.break_on_error())
                    {
                        // Keep the innermost scope and the original diagnostic. The same
                        // failure crosses each caller as the execution stack unwinds.
                        let _ = self.checkpoint(error.line, frame.at, &frame.parent, Some(&error));
                        self.budget.debugger = None;
                    }
                    return Err(error);
                }
            };
            if self.memory.reflection.endian_version != version {
                frame.at.big = self.memory.reflection.big;
                frame.packing = None;
            }
            if code != Exit::Next {
                self.nesting -= 1;
                return Ok(code);
            }
        }
        self.nesting -= 1;
        Ok(Exit::Next)
    }
    fn scoped(&mut self, list: &[Statement], frame: &mut Frame) -> Result<Exit> {
        self.locals.push(Locals::default());
        let exit = self.sequence(list, frame)?;
        self.locals.pop();
        Ok(exit)
    }
    pub(super) fn group(&mut self, list: &[Statement], frame: &mut Frame) -> Result<()> {
        if self.scoped(list, frame)? != Exit::Next {
            return Err(Error::new(
                frame.at.line,
                tr("Sortie de structure inattendue"),
            ));
        }
        Ok(())
    }
    fn checkpoint(
        &mut self,
        line: usize,
        at: Place,
        parent: &str,
        error: Option<&Error>,
    ) -> Result<()> {
        use crate::language::debug::{Frame as Pause, Location};
        let position = at.pos - self.base(at);
        let Some(debugger) = self.budget.debugger.as_mut() else {
            return Ok(());
        };
        let location = Location {
            line,
            offset: at.pos,
            depth: self.calls.len() + at.depth,
        };
        if error.is_none() && !debugger.should_pause(location) {
            return Ok(());
        }
        let mut locals = BTreeMap::new();
        let mut scopes = Vec::new();
        let mut remaining = 512;
        let mut truncated = false;
        for i in (0..self.locals.len())
            .rev()
            .filter(|&i| i == 0 || i >= self.frame_base)
        {
            let mut scope = BTreeMap::new();
            for (name, var) in &self.locals[i].numbers {
                if remaining == 0 {
                    truncated = true;
                    break;
                }
                remaining -= 1;
                let value = var
                    .reference
                    .as_ref()
                    .map_or(var.value, |(i, name)| self.locals[*i].numbers[name].value);
                let Numeric::Int(value) = value else { continue };
                locals.entry(name.clone()).or_insert(value);
                scope.insert(name.clone(), value);
            }
            scopes.push(scope);
        }
        scopes.reverse();
        let fields = self
            .values
            .iter()
            .take(512)
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        let state = Pause {
            error: error.map(|e| e.message.clone()),
            language: self.request.language,
            position,
            size: self.request.range.end - self.request.range.start,
            parent: parent.to_owned(),
            links: self.links.last().cloned().unwrap_or_default(),
            constants: self
                .program
                .constants
                .iter()
                .take(512)
                .map(|(k, v)| (k.clone(), *v))
                .collect(),
            location,
            locals,
            scopes,
            fields,
            calls: self.calls.clone(),
            truncated: truncated || self.values.len() > 512 || self.program.constants.len() > 512,
        };
        let before = std::time::Instant::now();
        let done = at.pos.saturating_sub(self.request.range.start);
        let resume = debugger.pause(state, &mut || {
            !(self.budget.progress)(done, self.budget.total)
        });
        self.budget.start += before.elapsed();
        if !resume {
            return Err(Error::new(line, tr("Débogage interrompu")));
        }
        self.budget.check(line, done)
    }
    fn execute(&mut self, s: &Statement, frame: &mut Frame) -> Result<Exit> {
        frame.at = self.current_place(frame.at);
        self.tick(frame.at)?;
        if self.budget.debugger.is_some() {
            let line = match s {
                Statement::Seek(line, _)
                | Statement::Exec(line, _)
                | Statement::Endian(line, _) => *line,
                Statement::Read(d) => d.line,
            };
            self.checkpoint(line, frame.at, &frame.parent, None)?;
        }
        let (line, control) = match s {
            Statement::Endian(_, big) => {
                frame.at.big = *big;
                self.bits.endian();
                frame.packing = None;
                return Ok(Exit::Next);
            }
            Statement::Seek(line, expr) => {
                frame.at.line = *line;
                frame.at.pos = self.address(expr, frame.at)?;
                self.bits.reset_shift();
                frame.packing = None;
                return Ok(Exit::Next);
            }
            Statement::Read(d) => {
                frame.at.line = d.line;
                if frame.union {
                    frame.at.pos = frame.start;
                    self.bits.reset_shift();
                    frame.packing = None;
                }
                let count = frame.counts.entry(d.name.clone()).or_default();
                if *count != 0 && frame.loops == 0 && !d.repeated {
                    return Err(Error::new(d.line, tr("Nom de champ en double")));
                }
                let name = if frame.loops == 0 && !d.repeated {
                    d.name.clone()
                } else {
                    format!("{}[{count}]", d.name)
                };
                *count += 1;
                let mut place = frame.at;
                if let Some(section) = &d.section {
                    let id = self.value(section, &frame.parent, frame.at)?;
                    place = self.section_place(id, frame.at)?;
                }
                let position = self.style(d)?.position;
                let (field, end) = if let Some((relative, expr)) = position {
                    let offset = self.attr_offset(&expr, &frame.parent, place)?;
                    let base = if relative {
                        frame.start
                    } else {
                        self.base(place)
                    };
                    place.pos = base
                        .checked_add(offset)
                        .filter(|&p| p >= place.lower && p <= place.upper)
                        .ok_or_else(|| {
                            Error::new(d.line, tr("Position du champ hors de la plage analysée"))
                        })?;
                    let bits = self.bits;
                    self.bits.reset_shift();
                    let (field, _) = self.declaration(d, &name, &frame.parent, place, &mut None)?;
                    self.bits = bits;
                    (field, frame.at.pos)
                } else {
                    self.declaration(d, &name, &frame.parent, place, &mut frame.packing)?
                };
                self.remember(&field)?;
                if self.program.sections {
                    self.memory.index(
                        &field,
                        place.section,
                        self.budget,
                        d.line,
                        self.program.reflect,
                    )?;
                }
                if d.section.is_some() && place.section != 0 {
                    self.memory.add_field(place.section, field, d.line)?;
                    return Ok(Exit::Next);
                }
                if frame.loops > 0 || d.repeated {
                    let path = if frame.parent.is_empty() {
                        d.name.clone()
                    } else {
                        format!("{}.{}", frame.parent, d.name)
                    };
                    if let Some(v) = self.values.get(&field.path).copied() {
                        self.values.insert(path.clone(), v);
                    }
                    self.aliases.insert(path, field.path.clone());
                }
                frame.at.pos = end;
                frame.end = frame.end.max(end);
                if let Some(o) = self.objects.get_mut(&frame.parent) {
                    o.range.end = frame.end;
                }
                frame.fields.push(field);
                self.memory
                    .reflection
                    .update_count(&frame.parent, frame.fields.len());
                return Ok(Exit::Next);
            }
            Statement::Exec(line, c) => (*line, c.as_ref()),
        };
        frame.at.line = line;
        let at = frame.at;
        let parent = &frame.parent;
        match control {
            Control::Parameter {
                ty,
                name,
                input,
                default,
            } => {
                let resolved = self.resolve(ty, line)?;
                let bytes = match scalar(resolved, Language::Pattern) {
                    Some(Scalar::Num(Kind::Uint(_) | Kind::Int(_))) => 8,
                    Some(Scalar::Wide(width, _)) => width,
                    Some(Scalar::Char) => 1,
                    _ if resolved == "bool" => 1,
                    _ => {
                        return Err(Error::new(
                            line,
                            tr("Paramètre in/out entier, char ou bool attendu"),
                        ));
                    }
                };
                let (binding, value) = if *input {
                    let value = match self.request.inputs.get(name) {
                        Some(EnvValue::Integer(n)) => *n,
                        Some(EnvValue::Boolean(flag)) => i128::from(*flag),
                        Some(_) => {
                            return Err(Error::new(
                                line,
                                say!("Entrée « {name} » entière ou booléenne attendue" => "Expected an integer or Boolean for input “{name}”"),
                            ));
                        }
                        None => match default {
                            Some(value) => self.calculate(value, parent, at)?,
                            None => 0,
                        },
                    };
                    (Binding::Input, value)
                } else {
                    (Binding::Output { bytes }, 0)
                };
                self.local(ty, name, value, false, line, parent)?;
                let slot = self.locals.last().unwrap().numbers[name].slot;
                self.recorded[slot].binding = binding;
            }
            Control::Local {
                ty,
                name,
                init,
                capacity,
                fixed,
            } => {
                let kind = scalar(self.resolve(ty, line)?, self.request.language);
                if self.request.language == Language::Pattern
                    && matches!(ty.as_str(), "str" | "auto")
                    && let Some(expr) = init
                {
                    let value = self.pattern_value(expr, parent, at)?;
                    if let Some(preview) = value.preview() {
                        self.budget
                            .charge(line, value.bytes().unwrap().len() + preview.len() + 64)?;
                        let slot = self.record_local("str", name, 0, *fixed, line, parent)?;
                        self.recorded[slot].text = Some(preview);
                        self.locals
                            .last_mut()
                            .unwrap()
                            .texts
                            .insert(name.clone(), (value, slot));
                    } else if ty == "str" {
                        return Err(Error::new(line, tr("Texte attendu pour str")));
                    } else {
                        let n = match value {
                            EnvValue::Integer(v) => Numeric::Int(v),
                            EnvValue::Unsigned(v) => Numeric::unsigned(v),
                            EnvValue::Boolean(v) => Numeric::Int(v.into()),
                            EnvValue::Float(v) => Numeric::real(v, line)?,
                            EnvValue::Text(_) | EnvValue::Bytes(_) => unreachable!(),
                        };
                        self.local_numeric(ty, name, n, *fixed, line, parent)?;
                    }
                } else if self.request.language == Language::Template
                    && capacity.is_none()
                    && let Some(ty) = search::result_type(ty)
                {
                    self.declare_results(ty, name, init.as_ref(), *fixed, parent, at)?;
                } else if self.request.language == Language::Template
                    && ty == "TFileList"
                    && capacity.is_none()
                {
                    self.declare_listing(name, init.as_ref(), *fixed, parent, at)?;
                } else if self.request.language == Language::Template
                    && capacity.is_some()
                    && matches!(kind, Some(Scalar::Num(Kind::Int(8))))
                {
                    self.declare_integers(control, parent, at)?;
                } else if capacity.is_some()
                    || matches!(kind, Some(Scalar::String | Scalar::WideString))
                {
                    self.declare_string(control, parent, at)?;
                } else if init.is_none()
                    && self.request.language == Language::Template
                    && matches!(
                        self.program.types.get(self.resolve(ty, line)?),
                        Some(Definition::Group { .. })
                    )
                {
                    self.local_record(ty, name, parent, at, 0)?;
                } else {
                    let n = match init {
                        Some(value) => self.numeric(value, parent, at)?,
                        None => Numeric::Int(0),
                    };
                    self.local_numeric(ty, name, n, *fixed, line, parent)?;
                }
            }
            Control::IndexedAssign(expr, op, rhs) => {
                // Evaluate the indices exactly once, including for += and ++.
                let key = self.object_path(expr, parent, at)?;
                let local = self.integer_element(&key).is_some();
                if !local && self.script.is_none() {
                    return Err(Error::new(
                        line,
                        tr("L’écriture dans un champ indexé requiert un script"),
                    ));
                }
                let n = if op == "=" {
                    self.calculate(rhs, parent, at)?
                } else {
                    let old = self.lookup(&key, parent, line)?;
                    binary(&op[..1], old, self.calculate(rhs, parent, at)?, line)?
                };
                if local {
                    self.assign_integer_element(&key, n, line)?;
                } else {
                    self.assign_field(&key, n, at)?;
                }
            }
            Control::Assign(key, expr) => {
                if self.local_type(key).and_then(search::result_type).is_some() {
                    self.assign_results(key, expr, parent, at)?;
                    return Ok(Exit::Next);
                }
                if self.local_type(key) == Some("TFileList") {
                    self.assign_listing(key, expr, parent, at)?;
                    return Ok(Exit::Next);
                }
                if let Some(i) = self.visible_scope(key)
                    && let Some(&(_, slot)) = self.locals[i].texts.get(key)
                {
                    if i < self.protected_scopes || self.recorded[slot].fixed {
                        return Err(Error::new(line, tr("Chaîne protégée en écriture")));
                    }
                    let text = self.pattern_value(expr, parent, at)?;
                    let preview = text
                        .preview()
                        .ok_or_else(|| Error::new(line, tr("Chaîne attendue")))?;
                    self.budget
                        .charge(line, text.bytes().unwrap().len() + preview.len() + 64)?;
                    self.recorded[slot].text = Some(preview);
                    self.locals[i].texts.insert(key.clone(), (text, slot));
                    return Ok(Exit::Next);
                }
                if let Some(i) = self.string_scope(key) {
                    self.assign_string(i, key, expr, parent, at)?;
                    return Ok(Exit::Next);
                }
                if self.script.is_some() && self.target(key).is_none() {
                    let value = self.calculate(expr, parent, at)?;
                    self.assign_field(key, value, at)?;
                    return Ok(Exit::Next);
                }
                let (i, key) = self.target(key).ok_or_else(|| {
                    Error::new(
                        line,
                        say!("Seules les variables locales peuvent être modifiées · {key}" => "Only local variables can be modified · {key}"),
                    )
                })?;
                if i < self.protected_scopes {
                    return Err(Error::new(
                        line,
                        tr("Une lecture différée ne peut pas modifier une variable extérieure"),
                    ));
                }
                let var = &self.locals[i].numbers[&key];
                if var.fixed {
                    return Err(Error::new(
                        line,
                        say!("Constante « {key} » non modifiable" => "Constant “{key}” cannot be modified"),
                    ));
                }
                let ty = var.ty.clone();
                let n = self.numeric(expr, parent, at)?;
                let converted = self.convert(&ty, n, line)?;
                if self.writing && i == 0 && key == "this" && n != converted {
                    return Err(Error::new(line, tr("Valeur hors limites pour le champ")));
                }
                let n = converted;
                let var = self.locals[i].numbers.get_mut(&key).unwrap();
                var.value = n;
                n.record(&mut self.recorded[var.slot]);
            }
            Control::Expression(Value::Call(name, args))
                if self.script.is_some() && name == "Exit" =>
            {
                let [value] = args.as_slice() else {
                    return Err(Error::new(line, tr("Code de sortie attendu")));
                };
                let code = self.calculate(value, parent, at)?;
                self.script.as_mut().unwrap().exit = Some(code);
                // Unwind through nested functions and loops, not just this frame.
                return Err(Error::new(line, "Exit"));
            }
            Control::Expression(Value::Call(name, args))
                if self.script.is_some() && name == "RunTemplate" =>
            {
                self.run_template(args, parent, at)?;
            }
            Control::Expression(Value::Call(name, args))
                if self.script.is_some()
                    && matches!(name.as_str(), "TextWriteLine" | "TextWriteLineW") =>
            {
                self.text_write(name, args, parent, at)?;
            }
            Control::Expression(Value::Call(name, args))
                if self.script.is_some()
                    && (name.starts_with("Write")
                        || matches!(
                            name.as_str(),
                            "OverwriteBytes" | "InsertBytes" | "DeleteBytes"
                        ))
                    && api::script_profile(name).is_some() =>
            {
                self.write_call(name, args, parent, at)?;
            }
            Control::Expression(Value::Call(name, args))
                if self.program.reflect && name == "builtin::std::core::insert_pattern" =>
            {
                self.insert_pattern(args, frame)?;
            }
            Control::Expression(Value::Call(name, args)) if name == "builtin::std::format" => {
                self.pattern_format(args, parent, at)?;
            }
            Control::Expression(expr) => {
                self.numeric(expr, parent, at)?;
            }
            Control::Try(attempt, fallback) => return self.attempt(attempt, fallback, frame),
            Control::Match {
                subjects,
                cases,
                fallback,
            } => {
                let values = subjects
                    .iter()
                    .map(|v| self.calculate(v, parent, at))
                    .collect::<Result<Vec<_>>>()?;
                let mut selected = None;
                'cases: for case in cases {
                    let at = Place {
                        line: case.line,
                        ..at
                    };
                    self.tick(at)?;
                    for (&value, alternatives) in values.iter().zip(&case.tests) {
                        let mut matches = alternatives.is_empty();
                        for (start, end) in alternatives {
                            let lower = self.calculate(start, parent, at)?;
                            matches = match end {
                                Some(upper) => {
                                    value >= lower && value <= self.calculate(upper, parent, at)?
                                }
                                None => value == lower,
                            };
                            if matches {
                                break;
                            }
                        }
                        if !matches {
                            continue 'cases;
                        }
                    }
                    if let Some((earlier, _)) = selected {
                        return Err(Error::new(
                            case.line,
                            say!(
                                "Choix match ambigu · cas des lignes {earlier} et {}" => "Ambiguous match · cases on lines {earlier} and {}",
                                case.line
                            ),
                        ));
                    }
                    selected = Some((case.line, &case.body));
                }
                return self.scoped(selected.map_or(fallback, |(_, body)| body), frame);
            }
            Control::If(test, yes, no) => {
                let selected = if self.numeric(test, parent, at)?.truth() {
                    yes
                } else {
                    no
                };
                return self.scoped(selected, frame);
            }
            Control::Loop {
                init,
                test,
                update,
                body,
            } => {
                self.locals.push(Locals::default());
                if let Some(s) = init {
                    self.execute(s, frame)?;
                }
                frame.loops += 1;
                let mut iterations = 0;
                loop {
                    frame.at.line = line;
                    if !self.numeric(test, &frame.parent, frame.at)?.truth() {
                        break;
                    }
                    if iterations >= self.program.pragmas.loops {
                        return Err(Error::new(
                            line,
                            tr("Nombre d’itérations supérieur à loop_limit"),
                        ));
                    }
                    iterations += 1;
                    match self.scoped(body, frame)? {
                        Exit::Break => break,
                        done
                        @ (Exit::Return(_) | Exit::Text(_) | Exit::Real(_) | Exit::Wide(_)) => {
                            self.locals.pop();
                            frame.loops -= 1;
                            return Ok(done);
                        }
                        Exit::Continue | Exit::Next => {}
                    }
                    if let Some(s) = update {
                        self.execute(s, frame)?;
                    }
                }
                frame.loops -= 1;
                self.locals.pop();
            }
            Control::Return(ret) => {
                if let Some(value) = ret
                    && let Some((function, _)) = self.calls.last()
                    && let Some(result) = self.program.functions[function].result.as_deref()
                    && let Some(kind @ (Scalar::String | Scalar::WideString)) =
                        scalar(result, self.request.language)
                {
                    return Ok(Exit::Text(
                        self.string_value(value, parent, at)?
                            .convert(matches!(kind, Scalar::WideString)),
                    ));
                }
                let n = ret
                    .as_ref()
                    .map(|x| self.numeric(x, parent, at))
                    .transpose()?;
                return Ok(match n {
                    Some(Numeric::Real(v)) => Exit::Real(v),
                    Some(Numeric::Wide(v)) => Exit::Wide(v),
                    Some(Numeric::Int(v)) => Exit::Return(Some(v)),
                    None => Exit::Return(None),
                });
            }
            Control::Continue | Control::Break => {
                if frame.loops == 0 {
                    return Err(Error::new(line, tr("Instruction hors d’une boucle")));
                }
                return Ok(if matches!(control, Control::Break) {
                    Exit::Break
                } else {
                    Exit::Continue
                });
            }
        }
        Ok(Exit::Next)
    }
}
