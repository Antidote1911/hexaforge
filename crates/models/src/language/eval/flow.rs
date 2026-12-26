use super::*;

pub(super) struct Local {
    value: i128,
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
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Exit {
    Next,
    Break,
    Continue,
    Return(Option<i128>),
}

fn binary(op: &str, a: i128, b: i128, line: usize) -> Result<i128> {
    let flag = |x: bool| Some(i128::from(x));
    let out = match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" | "%" if b == 0 => return Err(Error::new(line, "Division par zéro")),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        "<<" | ">>" if !(0..=63).contains(&b) => {
            return Err(Error::new(line, "Décalage hors limites"));
        }
        "<<" => a.checked_mul(1i128 << (b as u32)),
        ">>" => Some(a >> (b as u32)),
        "&" => Some(a & b),
        "|" => Some(a | b),
        "^" => Some(a ^ b),
        "==" => flag(a == b),
        "!=" => flag(a != b),
        ">=" => flag(a >= b),
        "<=" => flag(a <= b),
        ">" => flag(a > b),
        "<" => flag(a < b),
        "||" => flag(a != 0 || b != 0),
        "&&" => flag(a != 0 && b != 0),
        _ => return Err(Error::new(line, "Opérateur inconnu")),
    };
    out.ok_or_else(|| Error::new(line, "Dépassement de capacité du calcul entier"))
}
impl Engine<'_, '_> {
    fn tick(&mut self, at: Place) -> Result<()> {
        self.steps += 1;
        if self.steps > 250_000 {
            return Err(Error::new(at.line, "Limite de 250 000 opérations atteinte"));
        }
        if self.steps.is_multiple_of(128) {
            self.budget
                .check(at.line, at.pos.saturating_sub(self.request.range.start))?;
        }
        Ok(())
    }
    fn enter(&mut self, at: Place) -> Result<()> {
        self.tick(at)?;
        if self.nesting >= 48 {
            return Err(Error::new(
                at.line,
                "Imbrication excessive des calculs et appels",
            ));
        }
        self.nesting += 1;
        Ok(())
    }
    fn cast(&self, ty: &str, v: i128, line: usize) -> Result<i128> {
        let ty = self.resolve(ty, line)?;
        if ty == "auto" {
            return Ok(v);
        }
        if ty == "bool" {
            return Ok(i128::from(v != 0));
        }
        let (width, signed) = match scalar(ty, self.request.language) {
            Some(Scalar::Num(Kind::Uint(n))) => (n * 8, false),
            Some(Scalar::Num(Kind::Int(n))) => (n * 8, true),
            Some(Scalar::Char) => (8, false),
            _ => {
                return Err(Error::new(
                    line,
                    format!("Type entier ou fonction inconnue « {ty} »"),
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
    fn local_scope(&self, name: &str) -> Option<usize> {
        (self.frame_base..self.locals.len())
            .rev()
            .find(|&i| self.locals[i].contains_key(name))
            .or_else(|| self.locals[0].contains_key(name).then_some(0))
    }
    fn local(&mut self, ty: &str, name: &str, v: i128, fixed: bool, line: usize) -> Result<()> {
        let value = self.cast(ty, v, line)?;
        let scope = self.locals.last_mut().unwrap();
        if scope.contains_key(name) {
            return Err(Error::new(
                line,
                format!("Variable « {name} » déjà définie"),
            ));
        }
        self.budget.charge(line, 144 + ty.len() + name.len())?;
        scope.insert(
            name.into(),
            Local {
                value,
                ty: ty.into(),
                fixed,
            },
        );
        Ok(())
    }
    fn lookup(&self, name: &str, parent: &str, line: usize) -> Result<i128> {
        if let Some(i) = self.local_scope(name) {
            return Ok(self.locals[i][name].value);
        }
        if !parent.is_empty()
            && let Some(n) = self.values.get(&format!("{parent}.{name}"))
        {
            return Ok(*n);
        }
        self.values
            .get(name)
            .copied()
            .ok_or_else(|| Error::new(line, format!("Valeur entière inconnue « {name} »")))
    }
    pub(super) fn value(&mut self, expr: &Value, parent: &str, at: Place) -> Result<u64> {
        u64::try_from(self.calculate(expr, parent, at)?)
            .map_err(|_| Error::new(at.line, "Longueur ou position hors limites"))
    }
    fn calculate(&mut self, expr: &Value, parent: &str, at: Place) -> Result<i128> {
        self.enter(at)?;
        let n = match expr {
            Value::Number(v) => i128::from(*v),
            Value::Position => i128::from(at.pos - self.request.range.start),
            Value::Size => i128::from(self.request.range.end - self.request.range.start),
            Value::Name(name) => self.lookup(name, parent, at.line)?,
            Value::Indexed(name, indices) => {
                let mut path = name.clone();
                for (index, suffix) in indices {
                    let i = self.value(index, parent, at)?;
                    path.push_str(&format!("[{i}]{suffix}"));
                    if path.len() > 2048 {
                        return Err(Error::new(at.line, "Chemin de champ trop long"));
                    }
                }
                self.lookup(&path, parent, at.line)?
            }
            Value::Unary(op, x) => {
                let x = self.calculate(x, parent, at)?;
                match op.as_str() {
                    "-" => x
                        .checked_neg()
                        .ok_or_else(|| Error::new(at.line, "Négation hors limites"))?,
                    "~" => !x,
                    "!" => i128::from(x == 0),
                    _ => x,
                }
            }
            Value::Binary(op, x, y) => {
                let a = self.calculate(x, parent, at)?;
                if op == "&&" && a == 0 {
                    0
                } else if op == "||" && a != 0 {
                    1
                } else {
                    binary(op, a, self.calculate(y, parent, at)?, at.line)?
                }
            }
            Value::Conditional(test, yes, no) => {
                let branch = if self.calculate(test, parent, at)? != 0 {
                    yes
                } else {
                    no
                };
                self.calculate(branch, parent, at)?
            }
            Value::Call(name, args) => {
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    values.push(self.calculate(arg, parent, at)?);
                }
                self.call(name, &values, at)?
            }
        };
        self.nesting -= 1;
        Ok(n)
    }
    fn call(&mut self, name: &str, args: &[i128], at: Place) -> Result<i128> {
        let Some(f) = self.program.functions.get(name) else {
            if let [v] = args {
                return self.cast(name, *v, at.line);
            }
            return Err(Error::new(at.line, format!("Fonction inconnue « {name} »")));
        };
        if f.args.len() != args.len() {
            return Err(Error::new(
                at.line,
                format!("« {name} » attend {} argument(s)", f.args.len()),
            ));
        }
        let base = std::mem::replace(&mut self.frame_base, self.locals.len());
        self.locals.push(BTreeMap::new());
        for ((ty, name), &v) in f.args.iter().zip(args) {
            self.local(ty, name, v, false, at.line)?;
        }
        let mut frame = Frame::new(at, String::new(), false);
        if self.budget.debugger.is_some() {
            self.calls.push((name.into(), at.line));
        }
        let exit = self.sequence(&f.body, &mut frame)?;
        self.calls.pop();
        self.locals.pop();
        self.frame_base = base;
        match (exit, f.result.as_deref()) {
            (Exit::Return(Some(_)), Some("void")) => Err(Error::new(
                at.line,
                "Une fonction void ne renvoie pas de valeur",
            )),
            (Exit::Return(Some(n)), Some(ty)) => self.cast(ty, n, at.line),
            (Exit::Return(Some(n)), None) => Ok(n),
            (Exit::Next | Exit::Return(None), Some("void") | None) => Ok(0),
            _ => Err(Error::new(
                at.line,
                format!("Retour manquant dans « {name} »"),
            )),
        }
    }
    pub(super) fn sequence(&mut self, list: &[Statement], frame: &mut Frame) -> Result<Exit> {
        self.enter(frame.at)?;
        for s in list {
            let code = self.execute(s, frame)?;
            if code != Exit::Next {
                self.nesting -= 1;
                return Ok(code);
            }
        }
        self.nesting -= 1;
        Ok(Exit::Next)
    }
    fn scoped(&mut self, list: &[Statement], frame: &mut Frame) -> Result<Exit> {
        self.locals.push(BTreeMap::new());
        let exit = self.sequence(list, frame)?;
        self.locals.pop();
        Ok(exit)
    }
    pub(super) fn group(&mut self, list: &[Statement], frame: &mut Frame) -> Result<()> {
        if self.scoped(list, frame)? != Exit::Next {
            return Err(Error::new(frame.at.line, "Sortie de structure inattendue"));
        }
        Ok(())
    }
    fn checkpoint(&mut self, line: usize, at: Place) -> Result<()> {
        use crate::language::debug::{Frame as Pause, Location};
        let Some(debugger) = self.budget.debugger.as_mut() else {
            return Ok(());
        };
        let location = Location {
            line,
            offset: at.pos,
            depth: self.calls.len() + at.depth,
        };
        if !debugger.should_pause(location) {
            return Ok(());
        }
        let mut locals = BTreeMap::new();
        let mut truncated = false;
        for i in (0..self.locals.len())
            .rev()
            .filter(|&i| i == 0 || i >= self.frame_base)
        {
            for (name, var) in &self.locals[i] {
                if locals.len() >= 512 {
                    truncated = true;
                    break;
                }
                locals.entry(name.clone()).or_insert(var.value);
            }
        }
        let fields = self
            .values
            .iter()
            .take(512)
            .map(|(k, v)| (k.clone(), *v))
            .collect();
        let state = Pause {
            location,
            locals,
            fields,
            calls: self.calls.clone(),
            truncated: truncated || self.values.len() > 512,
        };
        let before = std::time::Instant::now();
        let done = at.pos.saturating_sub(self.request.range.start);
        let resume = debugger.pause(state, &mut || {
            !(self.budget.progress)(done, self.budget.total)
        });
        self.budget.start += before.elapsed();
        if !resume {
            return Err(Error::new(line, "Débogage interrompu"));
        }
        self.budget.check(line, done)
    }
    fn execute(&mut self, s: &Statement, frame: &mut Frame) -> Result<Exit> {
        self.tick(frame.at)?;
        if self.budget.debugger.is_some() {
            let line = match s {
                Statement::Seek(line, _)
                | Statement::Exec(line, _)
                | Statement::Endian(line, _) => *line,
                Statement::Read(d) => d.line,
            };
            self.checkpoint(line, frame.at)?;
        }
        let (line, control) = match s {
            Statement::Endian(_, big) => {
                frame.at.big = *big;
                frame.packing = None;
                return Ok(Exit::Next);
            }
            Statement::Seek(line, expr) => {
                frame.at.line = *line;
                frame.at.pos = self.address(expr, frame.at)?;
                frame.packing = None;
                return Ok(Exit::Next);
            }
            Statement::Read(d) => {
                frame.at.line = d.line;
                if frame.union {
                    frame.at.pos = frame.start;
                    frame.packing = None;
                }
                let count = frame.counts.entry(d.name.clone()).or_default();
                if *count != 0 && frame.loops == 0 {
                    return Err(Error::new(d.line, "Nom de champ en double"));
                }
                let name = if frame.loops == 0 {
                    d.name.clone()
                } else {
                    format!("{}[{count}]", d.name)
                };
                *count += 1;
                let (field, end) =
                    self.declaration(d, &name, &frame.parent, frame.at, &mut frame.packing)?;
                if frame.loops > 0
                    && let Some(v) = self.values.get(&field.path).copied()
                {
                    let path = if frame.parent.is_empty() {
                        d.name.clone()
                    } else {
                        format!("{}.{}", frame.parent, d.name)
                    };
                    self.values.insert(path, v);
                }
                frame.at.pos = end;
                frame.end = frame.end.max(end);
                frame.fields.push(field);
                return Ok(Exit::Next);
            }
            Statement::Exec(line, c) => (*line, c.as_ref()),
        };
        frame.at.line = line;
        let at = frame.at;
        let parent = &frame.parent;
        match control {
            Control::Local {
                ty,
                name,
                init,
                fixed,
            } => {
                let n = self.calculate(init, parent, at)?;
                self.local(ty, name, n, *fixed, line)?;
            }
            Control::Assign(key, expr) => {
                let i = self.local_scope(key).ok_or_else(|| {
                    Error::new(
                        line,
                        format!("Seules les variables locales peuvent être modifiées · {key}"),
                    )
                })?;
                let var = &self.locals[i][key];
                if var.fixed {
                    return Err(Error::new(
                        line,
                        format!("Constante « {key} » non modifiable"),
                    ));
                }
                let ty = var.ty.clone();
                let n = self.calculate(expr, parent, at)?;
                let n = self.cast(&ty, n, line)?;
                self.locals[i].get_mut(key).unwrap().value = n;
            }
            Control::Expression(expr) => {
                self.calculate(expr, parent, at)?;
            }
            Control::If(test, yes, no) => {
                let selected = if self.calculate(test, parent, at)? != 0 {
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
                self.locals.push(BTreeMap::new());
                if let Some(s) = init {
                    self.execute(s, frame)?;
                }
                frame.loops += 1;
                loop {
                    frame.at.line = line;
                    if self.calculate(test, &frame.parent, frame.at)? == 0 {
                        break;
                    }
                    match self.scoped(body, frame)? {
                        Exit::Break => break,
                        done @ Exit::Return(_) => {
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
                let n = ret
                    .as_ref()
                    .map(|x| self.calculate(x, parent, at))
                    .transpose()?;
                return Ok(Exit::Return(n));
            }
            Control::Continue | Control::Break => {
                if frame.loops == 0 {
                    return Err(Error::new(line, "Instruction hors d’une boucle"));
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
