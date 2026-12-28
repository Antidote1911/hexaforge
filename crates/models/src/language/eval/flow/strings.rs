mod buffers;
mod guid;
mod scan;
use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;

#[derive(Clone)]
pub(super) struct LocalString {
    pub ty: String,
    slot: usize,
    capacity: Option<usize>,
    units: Units,
}

impl Engine<'_, '_> {
    pub(super) fn string_scope(&self, key: &str) -> Option<usize> {
        self.visible_scope(key)
            .filter(|&i| self.locals[i].strings.contains_key(key))
    }

    pub(in super::super) fn string_size(&self, key: &str) -> Option<usize> {
        let v = &self.locals[self.string_scope(key)?].strings[key];
        Some(v.units.width() * v.units.data.len())
    }

    fn string_ref(&self, key: &str) -> Option<&Units> {
        if let Some(i) = self.string_scope(key) {
            Some(&self.locals[i].strings[key].units)
        } else if let Some((list, member)) = self.list_member(key) {
            list.entry(member)
        } else {
            self.strings.get(key)
        }
    }

    // Character arrays appear as a single row. Resolve one code unit without
    // materializing all the other elements in the result tree.
    pub(in super::super) fn string_element(
        &self,
        name: &str,
        parent: &str,
    ) -> Option<(Option<u64>, usize, u16)> {
        let (base, index) = name.strip_suffix(']')?.rsplit_once('[')?;
        let i = index.parse::<usize>().ok()?;
        let key = self.qualify(base, parent);
        let units = self.string_ref(&key)?;
        let unit = *units.data.get(i)?;
        let pos = self
            .objects
            .get(&key)
            .filter(|_| self.string_scope(&key).is_none())
            .map(|obj| obj.range.start + (i * units.width()) as u64);
        Some((pos, units.width(), unit))
    }

    pub(super) fn is_string(&self, expr: &Value, parent: &str) -> bool {
        match expr {
            Value::Literal(_) => true,
            Value::Name(name) => self.string_ref(&self.qualify(name, parent)).is_some(),
            Value::Indexed(name, _) => self.list_member(name).is_some(),
            Value::Binary(op, x, y) if op == "+" => {
                self.is_string(x, parent) || self.is_string(y, parent)
            }
            Value::Call(name, _) => {
                api::editor_text(name)
                    || api::calendar_output(name)
                    || api::returns_text(name)
                    || matches!(
                        name.as_str(),
                        "Str"
                            | "GUIDToString"
                            | "DisasmOpString"
                            | "DisasmOpStringFromFile"
                            | "DisasmOpStringFromBuffer"
                            | "ReadLine"
                            | "ReadWLine"
                            | "ReadString"
                            | "ReadWString"
                            | "StringToWString"
                            | "WStringToString"
                    )
                    || self
                        .program
                        .functions
                        .get(name)
                        .and_then(|f| f.result.as_deref())
                        .is_some_and(|ty| matches!(ty, "string" | "wstring"))
            }
            _ => false,
        }
    }

    pub(super) fn string_pair(
        &mut self,
        left: &Value,
        right: &Value,
        parent: &str,
        at: Place,
    ) -> Result<(Units, Units)> {
        let a = self.string_value(left, parent, at)?;
        let b = self.string_value(right, parent, at)?;
        let wide = a.wide || b.wide;
        Ok((a.convert(wide), b.convert(wide)))
    }

    pub(in super::super) fn string_value(
        &mut self,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        self.enter(at)?;
        let value = match expr {
            Value::Literal(units) => units.clone(),
            Value::Character(n, wide) => Units {
                wide: *wide,
                data: vec![*n],
            },
            Value::Name(_) | Value::Indexed(..) | Value::Member(..) => {
                let key = self.object_path(expr, parent, at)?;
                if let Some(units) = self.string_ref(&key) {
                    units.clone()
                } else if let Some((_, width, n)) = self.string_element(&key, "") {
                    Units {
                        wide: width == 2,
                        data: vec![n],
                    }
                } else {
                    return Err(Error::new(
                        at.line,
                        say!("Chaîne inconnue « {key} »" => "Unknown string “{key}”"),
                    ));
                }
            }
            Value::Binary(op, left, right) if op == "+" => {
                let (mut a, b) = self.string_pair(left, right, parent, at)?;
                a.data.extend_from_slice(&b.data);
                a
            }
            Value::Conditional(test, yes, no) => {
                let branch = if self.calculate(test, parent, at)? != 0 {
                    yes
                } else {
                    no
                };
                self.string_value(branch, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && matches!(
                        name.as_str(),
                        "ReadLine" | "ReadWLine" | "ReadString" | "ReadWString"
                    ) =>
            {
                self.read_text(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.script.is_some() && name == "DisasmOpStringFromBuffer" =>
            {
                let (_, text) = self.opcode_buffer(args, parent, at)?;
                Units::from_str(&text, false)
            }
            Value::Call(name, args)
                if self.request.language == Language::Template
                    && name == "DisasmOpStringFromFile" =>
            {
                let (_, text) = self.opcode_at(args, parent, at)?;
                Units::from_str(&text, false)
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::calendar_output(name) =>
            {
                self.format_calendar(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::returns_text(name) =>
            {
                self.transform_text(name, args, parent, at)?
            }
            Value::Call(name, args)
                if self.request.language == Language::Template && api::editor_text(name) =>
            {
                self.editor_text(name, args, parent, at)?
            }
            Value::Call(name, args) if name == "Str" => self.format_string(args, parent, at)?,
            Value::Call(name, args) if self.program.functions.contains_key(name) => {
                let function = &self.program.functions[name];
                let Exit::Text(text) = self.invoke(name, function, args, parent, at)? else {
                    return Err(Error::new(
                        at.line,
                        say!("Retour de chaîne attendu dans « {name} »" => "Expected a string return in “{name}”"),
                    ));
                };
                text
            }
            Value::Call(name, args)
                if matches!(name.as_str(), "GUIDToString" | "DisasmOpString") =>
            {
                let [value] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("Un seul champ attendu")));
                };
                let key = self.object_path(value, parent, at)?;
                if name == "GUIDToString" && self.local_type(&key).is_some() {
                    self.local_guid(&key, at)?
                } else {
                    let text = match (self.formats.strings.get(&key), name.as_str()) {
                        (Some(formats::Rendered::Guid(text)), "GUIDToString")
                        | (Some(formats::Rendered::Opcode(text)), "DisasmOpString") => text,
                        _ => {
                            return Err(Error::new(
                                at.line,
                                say!("Champ incompatible pour {name}" => "Incompatible field for {name}"),
                            ));
                        }
                    };
                    Units::from_str(text, false)
                }
            }
            Value::Call(name, args)
                if matches!(name.as_str(), "StringToWString" | "WStringToString") =>
            {
                let [value] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("Une seule chaîne attendue")));
                };
                self.string_value(value, parent, at)?
                    .convert(name == "StringToWString")
            }
            _ => return Err(Error::new(at.line, tr("Expression de chaîne attendue"))),
        };
        self.nesting -= 1;
        if value.data.len() * value.width()
            > self.budget.limits.value_bytes.min(65536) + value.width()
        {
            return Err(Error::new(at.line, tr("Chaîne trop longue")));
        }
        self.budget.charge(at.line, 2 * value.data.len())?;
        Ok(value)
    }

    fn store_string(
        &mut self,
        mut units: Units,
        capacity: Option<usize>,
        slot: usize,
        line: usize,
    ) -> Result<Units> {
        let n = capacity.unwrap_or_else(|| units.len() + 1);
        let limit = self.budget.limits.value_bytes.min(65536) / units.width();
        if n > limit + usize::from(capacity.is_none()) || units.data.len() > n {
            return Err(Error::new(
                line,
                tr("Chaîne trop longue pour la capacité prévue"),
            ));
        }
        self.budget.charge(line, n * 10 + 2)?;
        units.data.resize(n, 0);
        self.recorded[slot].text = Some(format!("{:?}", units.string()));
        Ok(units)
    }

    pub(in super::super) fn declare_string(
        &mut self,
        control: &Control,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let Control::Local {
            ty,
            name,
            init,
            fixed,
            capacity,
        } = control
        else {
            unreachable!()
        };
        let kind = scalar(self.resolve(ty, at.line)?, self.request.language);
        let wide = match (kind, capacity.is_some()) {
            (Some(Scalar::WideChar | Scalar::Num(Kind::Uint(2))), true)
            | (Some(Scalar::WideString), false) => true,
            (Some(Scalar::Char | Scalar::Num(Kind::Uint(1) | Kind::Int(1))), true)
            | (Some(Scalar::String), false) => false,
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("Tableau local d’octets, de char, de ushort ou de wchar_t attendu"),
                ));
            }
        };
        let capacity = capacity
            .as_ref()
            .map(|n| {
                self.value(n, parent, at).and_then(|v| {
                    usize::try_from(v).map_err(|_| Error::new(at.line, tr("Capacité invalide")))
                })
            })
            .transpose()?;
        let units = if let Some(value) = init {
            let source = self.string_value(value, parent, at)?;
            // A literal initializes every element of a fixed array, including
            // code units after an embedded NUL. String assignments stop at NUL.
            if capacity.is_some() && matches!(value, Value::Literal(_)) && source.wide == wide {
                source
            } else {
                source.convert(wide)
            }
        } else {
            Units { wide, data: vec![] }
        };
        let label = capacity.map_or_else(|| ty.to_owned(), |n| format!("{ty}[{n}]"));
        let slot = self.record_local(&label, name, 0, *fixed, at.line, parent)?;
        let units = self.store_string(units, capacity, slot, at.line)?;
        self.locals.last_mut().unwrap().strings.insert(
            name.clone(),
            LocalString {
                ty: label,
                slot,
                capacity,
                units,
            },
        );
        Ok(())
    }

    pub(super) fn assign_string(
        &mut self,
        i: usize,
        key: &str,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let var = &self.locals[i].strings[key];
        let (slot, capacity, wide) = (var.slot, var.capacity, var.units.wide);
        if i < self.protected_scopes || self.recorded[slot].fixed {
            return Err(Error::new(at.line, tr("Chaîne protégée en écriture")));
        }
        let units = self.string_value(expr, parent, at)?.convert(wide);
        self.locals[i].strings.get_mut(key).unwrap().units =
            self.store_string(units, capacity, slot, at.line)?;
        Ok(())
    }
}
