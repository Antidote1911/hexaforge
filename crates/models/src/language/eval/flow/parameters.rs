use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

pub(in super::super) enum Arguments {
    Template(Vec<Argument>),
    Pattern(Vec<EnvValue>),
}
pub(in super::super) struct Argument {
    record: Option<String>,
    string: Option<crate::language::string::Units>,
    fixed: bool,
    initial: Numeric,
    reference: Option<(usize, String)>,
}

impl Engine<'_, '_> {
    pub(super) fn target(&self, name: &str) -> Option<(usize, String)> {
        let i = self.local_scope(name)?;
        Some(
            self.locals[i].numbers[name]
                .reference
                .clone()
                .unwrap_or_else(|| (i, name.to_owned())),
        )
    }

    pub(super) fn current_value(&self, local: &Local) -> Numeric {
        match &local.reference {
            Some((index, name)) => self.locals[*index].numbers[name].value,
            None => local.value,
        }
    }

    pub(super) fn mutable_number(&self, expr: &Value, at: Place) -> Result<(usize, String)> {
        let Value::Name(name) = expr else {
            return Err(Error::new(
                at.line,
                tr("Une référence exige une variable locale"),
            ));
        };
        let (scope, key) = self.target(name).ok_or_else(|| {
            Error::new(
                at.line,
                say!("Référence à une variable locale attendue · {name}" => "Expected a reference to a local variable · {name}"),
            )
        })?;
        if self.locals[scope].numbers[&key].fixed || scope < self.protected_scopes {
            return Err(Error::new(
                at.line,
                say!("Référence à une variable protégée · {name}" => "Reference to a protected variable · {name}"),
            ));
        }
        Ok((scope, key))
    }

    pub(super) fn formatted_target(
        &self,
        expr: &Value,
        expected: Format,
        at: Place,
    ) -> Result<(usize, String)> {
        let (scope, key) = self.mutable_number(expr, at)?;
        let ty = self.resolve(&self.locals[scope].numbers[&key].ty, at.line)?;
        if !matches!(scalar(ty, self.request.language), Some(Scalar::Format(kind)) if kind == expected)
        {
            return Err(Error::new(
                at.line,
                say!("Type de référence incompatible · {ty}" => "Incompatible reference type · {ty}"),
            ));
        }
        Ok((scope, key))
    }

    pub(super) fn store_converted(
        &mut self,
        (scope, key): (usize, String),
        value: Option<Numeric>,
    ) -> i128 {
        let Some(value) = value else {
            return -1;
        };
        let var = self.locals[scope].numbers.get_mut(&key).unwrap();
        var.value = value;
        value.record(&mut self.recorded[var.slot]);
        0
    }

    pub(in super::super) fn arguments(
        &mut self,
        params: &[Parameter],
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Arguments> {
        if self.request.language == Language::Pattern {
            let values = self.pattern_values(args, parent, at)?;
            let variadic = params.last().is_some_and(|p| p.variadic);
            let required = params.len() - usize::from(variadic);
            if values.len() < required || (!variadic && values.len() > required) {
                let minimum = if variadic { tr("au moins ") } else { "" };
                return Err(Error::new(
                    at.line,
                    say!(
                        "Nombre d’arguments incorrect · {minimum}{required} attendus, {} reçus" => "Wrong number of arguments · {minimum}{required} expected, {} received",
                        values.len()
                    ),
                ));
            }
            return Ok(Arguments::Pattern(values));
        }
        let required = params.iter().take_while(|p| p.default.is_none()).count();
        if args.len() < required || args.len() > params.len() {
            return Err(Error::new(
                at.line,
                say!(
                    "Nombre d’arguments incorrect · {required} à {} attendus, {} reçus" => "Wrong number of arguments · {required} to {} expected, {} received",
                    params.len(),
                    args.len()
                ),
            ));
        }
        let mut result = Vec::with_capacity(params.len());
        for (i, p) in params.iter().enumerate() {
            let argument = args.get(i).or(p.default.as_ref()).unwrap();
            if let Some(kind @ (Scalar::String | Scalar::WideString)) =
                scalar(self.resolve(&p.ty, at.line)?, self.request.language)
            {
                if p.reference {
                    return Err(Error::new(
                        at.line,
                        tr("Référence de chaîne non modifiable dans ce profil"),
                    ));
                }
                let text = self
                    .string_value(argument, parent, at)?
                    .convert(matches!(kind, Scalar::WideString));
                result.push(Argument {
                    record: None,
                    string: Some(text),
                    fixed: false,
                    initial: Numeric::Int(0),
                    reference: None,
                });
                continue;
            }
            if matches!(
                self.program.types.get(self.resolve(&p.ty, at.line)?),
                Some(Definition::Group { .. })
            ) {
                let key = self.object_path(argument, parent, at)?;
                let record = self
                    .objects
                    .get(&key)
                    .ok_or_else(|| Error::new(at.line, tr("Structure déjà déclarée attendue")))?;
                if self.resolve(&record.ty, at.line)? != self.resolve(&p.ty, at.line)? {
                    return Err(Error::new(
                        at.line,
                        tr("Référence de structure incompatible"),
                    ));
                }
                result.push(Argument {
                    record: Some(key),
                    string: None,
                    fixed: true,
                    initial: Numeric::Int(0),
                    reference: None,
                });
                continue;
            }
            let fixed = p.reference
                && matches!(argument,Value::Name(n) if n=="this")
                && !parent.is_empty()
                && self.values.contains_key(parent);
            let reference = if p.reference && !fixed {
                let (scope, key) = self.mutable_number(argument, at)?;
                let var = &self.locals[scope].numbers[&key];
                let param = self.resolve(&p.ty, at.line)?;
                let arg = self.resolve(&var.ty, at.line)?;
                let kind = |ty: &str| match scalar(ty, self.request.language) {
                    Some(Scalar::Num(kind)) => Some(kind),
                    _ => None,
                };
                if param != arg && (kind(param).is_none() || kind(param) != kind(arg)) {
                    return Err(Error::new(
                        at.line,
                        say!(
                            "Type de référence incompatible · {} attendu, {} reçu" => "Incompatible reference type · {} expected, {} received",
                            p.ty, var.ty
                        ),
                    ));
                }
                Some((scope, key))
            } else {
                None
            };
            let initial = self.numeric(argument, parent, at)?;
            result.push(Argument {
                record: None,
                string: None,
                fixed,
                initial,
                reference,
            });
        }
        Ok(Arguments::Template(result))
    }

    fn bind_pattern(
        &mut self,
        params: &[Parameter],
        args: Vec<EnvValue>,
        parent: &str,
    ) -> Result<()> {
        let mut args = args.into_iter();
        for p in params {
            let passed = if p.variadic {
                Passed::Pack(args.by_ref().collect())
            } else {
                let arg = args.next().expect("arité vérifiée à l’appel");
                if p.name.starts_with('<') {
                    continue;
                }
                match arg {
                    EnvValue::Integer(n) => {
                        self.local(&p.ty, &p.name, n, false, p.line, parent)?;
                        continue;
                    }
                    EnvValue::Boolean(flag) => {
                        self.local(&p.ty, &p.name, flag.into(), false, p.line, parent)?;
                        continue;
                    }
                    EnvValue::Text(_) | EnvValue::Bytes(_) if p.ty == "auto" || p.ty == "str" => {
                        Passed::Scalar(arg)
                    }
                    EnvValue::Unsigned(_) if matches!(p.ty.as_str(), "auto" | "u128") => {
                        Passed::Scalar(arg)
                    }
                    EnvValue::Float(n)
                        if matches!(p.ty.as_str(), "auto" | "float" | "double" | "float16") =>
                    {
                        self.local_numeric(
                            &p.ty,
                            &p.name,
                            Numeric::Real(n),
                            false,
                            p.line,
                            parent,
                        )?;
                        continue;
                    }
                    _ => {
                        return Err(Error::new(
                            p.line,
                            say!("Type d’argument incompatible · {}" => "Incompatible argument type · {}", p.name),
                        ));
                    }
                }
            };
            self.budget.charge(p.line, 144 + p.name.len())?;
            self.locals
                .last_mut()
                .unwrap()
                .passed
                .insert(p.name.clone(), passed);
        }
        Ok(())
    }

    pub(in super::super) fn bind(
        &mut self,
        params: &[Parameter],
        args: Arguments,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        self.locals.push(Locals::default());
        self.links.push(BTreeMap::new());
        let args = match args {
            Arguments::Pattern(values) => return self.bind_pattern(params, values, parent),
            Arguments::Template(args) => args,
        };
        for (param, arg) in params.iter().zip(args) {
            if let Some(units) = arg.string {
                let declaration = Control::Local {
                    ty: param.ty.clone(),
                    name: param.name.clone(),
                    init: Some(Value::Literal(units)),
                    capacity: None,
                    fixed: false,
                };
                self.declare_string(
                    &declaration,
                    parent,
                    Place {
                        line: param.line,
                        ..at
                    },
                )?;
                continue;
            }
            if let Some(key) = arg.record {
                self.links
                    .last_mut()
                    .unwrap()
                    .insert(param.name.clone(), key);
                continue;
            }
            self.local_numeric(
                &param.ty,
                &param.name,
                arg.initial,
                arg.fixed,
                param.line,
                parent,
            )?;
            if let Some(target) = arg.reference {
                self.locals
                    .last_mut()
                    .unwrap()
                    .numbers
                    .get_mut(&param.name)
                    .unwrap()
                    .reference = Some(target);
            }
        }
        Ok(())
    }

    pub(in super::super) fn unbind(&mut self) {
        self.links.pop();
        let scope = self.locals.pop().unwrap();
        for local in scope.numbers.values().filter(|v| v.reference.is_some()) {
            self.current_value(local)
                .record(&mut self.recorded[local.slot]);
        }
    }

    // Containers carry only a type for introspection. Scalar leaves keep
    // qualified names such as temp.header.length in the same scope.
    pub(super) fn local_record(
        &mut self,
        ty: &str,
        name: &str,
        parent: &str,
        at: Place,
        depth: usize,
    ) -> Result<()> {
        if depth > self.budget.limits.depth.min(24) || name.len() > 1024 {
            return Err(Error::new(at.line, tr("Structure locale trop profonde")));
        }
        self.tick(at)?;
        let ty = self.resolve(ty, at.line)?.to_owned();
        let Some(Definition::Group {
            union: false,
            fields,
            parameters,
        }) = self.program.types.get(&ty)
        else {
            return self.local(&ty, name, 0, false, at.line, parent);
        };
        if !parameters.is_empty() {
            return Err(Error::new(
                at.line,
                tr("Structure locale sans paramètres attendue"),
            ));
        }
        let scope = self.locals.last_mut().unwrap();
        if scope.ty(name).is_some() {
            return Err(Error::new(
                at.line,
                say!("Variable « {name} » déjà définie" => "Variable “{name}” already defined"),
            ));
        }
        self.budget.charge(at.line, 96 + ty.len() + name.len())?;
        scope.records.insert(name.to_owned(), ty);
        for stmt in fields {
            let (ty, child, line) = match stmt {
                Statement::Read(d)
                    if d.bits.is_none() && d.count.is_none() && d.args.is_empty() =>
                {
                    (&d.ty, &d.name, d.line)
                }
                Statement::Exec(line, control)
                    if let Control::Local {
                        ty,
                        name,
                        init: None,
                        capacity: None,
                        fixed: false,
                    } = control.as_ref() =>
                {
                    (ty, name, *line)
                }
                _ => {
                    return Err(Error::new(
                        at.line,
                        tr(
                            "Membres entiers ou structures simples attendus dans une structure locale",
                        ),
                    ));
                }
            };
            self.local_record(
                ty,
                &format!("{name}.{child}"),
                parent,
                Place { line, ..at },
                depth + 1,
            )?;
        }
        Ok(())
    }
}
