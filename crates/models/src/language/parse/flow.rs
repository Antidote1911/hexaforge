use super::*;

pub(in crate::language) struct Function {
    pub result: Option<String>,
    pub args: Vec<(String, String)>,
    pub body: Vec<Statement>,
}
pub(in crate::language) enum Control {
    Local {
        ty: String,
        name: String,
        init: Value,
        fixed: bool,
    },
    Assign(String, Value),
    Expression(Value),
    If(Value, Vec<Statement>, Vec<Statement>),
    Loop {
        init: Option<Box<Statement>>,
        test: Value,
        update: Option<Box<Statement>>,
        body: Vec<Statement>,
    },
    Return(Option<Value>),
    Break,
    Continue,
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Scope {
    Top,
    Field,
    Function,
}
fn precedence(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => 0,
    }
}
fn ident(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
}
fn integer_type(name: &str) -> bool {
    matches!(
        name,
        "u8" | "u16"
            | "u24"
            | "u32"
            | "u48"
            | "u64"
            | "s8"
            | "s16"
            | "s24"
            | "s32"
            | "s48"
            | "s64"
            | "byte"
            | "ubyte"
            | "char"
            | "uchar"
            | "short"
            | "ushort"
            | "int"
            | "uint"
            | "long"
            | "ulong"
            | "int64"
            | "uint64"
            | "int8"
            | "uint8"
            | "int16"
            | "uint16"
            | "int32"
            | "uint32"
            | "bool"
    )
}
impl<'a> Parser<'a> {
    fn ahead(&self, n: usize) -> &'a str {
        self.tokens.get(self.i + n).map_or("", |t| t.text)
    }
    pub(super) fn value(&mut self) -> Result<Value> {
        self.expression(1, 0, self.i)
    }
    fn expression(&mut self, min: u8, depth: usize, start: usize) -> Result<Value> {
        if depth > 32 || self.i.saturating_sub(start) > 112 {
            return Err(self.error("Expression trop complexe"));
        }
        let mut left = match self.peek() {
            op @ ("!" | "~" | "+" | "-") => {
                self.i += 1;
                Value::Unary(
                    op.to_owned(),
                    Box::new(self.expression(11, depth + 1, start)?),
                )
            }
            "(" if self.language == Language::Template
                && integer_type(self.ahead(1))
                && self.ahead(2) == ")" =>
            {
                self.i += 1;
                let ty = self.identifier()?;
                self.expect(")")?;
                Value::Call(ty, vec![self.expression(11, depth + 1, start)?])
            }
            "(" => {
                self.i += 1;
                let inner = self.expression(1, depth + 1, start)?;
                self.expect(")")?;
                inner
            }
            "true" | "false" => {
                let n = u64::from(self.peek() == "true");
                self.i += 1;
                Value::Number(n)
            }
            name if ident(name)
                && self.ahead(1) == "("
                && !matches!(name, "FTell" | "FileSize") =>
            {
                self.i += 2;
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        if args.len() == 16 {
                            return Err(self.error("Limite de 16 arguments"));
                        }
                        args.push(self.expression(1, depth + 1, start)?);
                        if self.eat(")") {
                            break;
                        }
                        self.expect(",")?;
                    }
                }
                Value::Call(name.into(), args)
            }
            _ => self.atom()?,
        };
        if self.peek() == "["
            && let Value::Name(base) = left
        {
            let mut indices = Vec::new();
            while self.eat("[") {
                let index = self.expression(1, depth + 1, start)?;
                self.expect("]")?;
                let mut suffix = String::new();
                while self.eat(".") {
                    if suffix.len() > 1024 {
                        return Err(self.error("Chemin de champ trop long"));
                    }
                    suffix.push('.');
                    suffix.push_str(&self.identifier()?);
                }
                indices.push((index, suffix));
            }
            left = Value::Indexed(base, indices);
        }
        let mut ops = 0;
        loop {
            let op = self.peek();
            let priority = precedence(op);
            if priority < min {
                break;
            }
            ops += 1;
            if ops > 24 {
                return Err(self.error("Trop d’opérateurs successifs"));
            }
            self.i += 1;
            let right = self.expression(priority + 1, depth + 1, start)?;
            left = Value::Binary(op.into(), Box::new(left), Box::new(right));
        }
        if min == 1 && self.eat("?") {
            let yes = self.expression(1, depth + 1, start)?;
            self.expect(":")?;
            let no = self.expression(1, depth + 1, start)?;
            left = Value::Conditional(Box::new(left), Box::new(yes), Box::new(no));
        }
        Ok(left)
    }
    pub(super) fn is_function(&self) -> bool {
        if self.language == Language::Pattern {
            self.peek() == "fn"
        } else {
            ident(self.peek())
                && ident(self.ahead(1))
                && self.ahead(2) == "("
                && !matches!(self.peek(), "return" | "if" | "local" | "const")
        }
    }
    pub(super) fn function(&mut self) -> Result<(String, Function)> {
        let result = if self.language == Language::Pattern {
            self.expect("fn")?;
            None
        } else {
            Some(self.identifier()?)
        };
        let name = self.identifier()?;
        self.expect("(")?;
        let mut args = Vec::new();
        let mut names = BTreeSet::new();
        if self.peek() == "void" && self.ahead(1) == ")" {
            self.i += 1;
        }
        if !self.eat(")") {
            loop {
                if args.len() >= 16 {
                    return Err(self.error("Limite de 16 paramètres"));
                }
                let ty = self.identifier()?;
                let key = self.identifier()?;
                if !names.insert(key.clone()) {
                    return Err(self.error("Paramètre en double"));
                }
                args.push((ty, key));
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let body = self.block(Scope::Function, 1)?;
        self.eat(";");
        Ok((name, Function { result, args, body }))
    }
    pub(super) fn block(&mut self, scope: Scope, depth: usize) -> Result<Vec<Statement>> {
        self.expect("{")?;
        let mut body = Vec::new();
        let mut names = BTreeSet::new();
        while !self.eat("}") {
            let s = self.statement(scope, depth)?;
            if let Statement::Read(d) = &s
                && !names.insert(d.name.clone())
            {
                return Err(Error::new(d.line, "Nom de champ en double"));
            }
            body.push(s);
        }
        Ok(body)
    }
    fn body(&mut self, scope: Scope, depth: usize) -> Result<Vec<Statement>> {
        if self.peek() == "{" {
            self.block(scope, depth + 1)
        } else {
            Ok(vec![self.statement(scope, depth + 1)?])
        }
    }
    fn simple(&mut self, scope: Scope, header: bool) -> Result<Control> {
        let local = self.eat("local");
        let fixed = self.eat("const");
        let typed = ident(self.peek()) && ident(self.ahead(1));
        if local
            || fixed
            || (typed
                && (header
                    || scope == Scope::Function
                    || self.language == Language::Pattern && self.ahead(2) == "="))
        {
            let ty = self.identifier()?;
            let name = self.identifier()?;
            let init = if self.eat("=") {
                self.value()?
            } else if fixed {
                return Err(self.error("Initialisation de constante attendue"));
            } else {
                Value::Number(0)
            };
            return Ok(Control::Local {
                ty,
                name,
                init,
                fixed,
            });
        }
        let prefix = matches!(self.peek(), "++" | "--");
        if prefix
            || matches!(
                self.ahead(1),
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--"
            )
        {
            let op = if prefix { self.peek() } else { self.ahead(1) };
            if prefix {
                self.i += 1;
            }
            let key = self.identifier()?;
            if !prefix {
                self.i += 1;
            }
            let rhs = if matches!(op, "++" | "--") {
                Value::Number(1)
            } else {
                self.value()?
            };
            let value = if op == "=" {
                rhs
            } else {
                Value::Binary(
                    op[..1].into(),
                    Box::new(Value::Name(key.clone())),
                    Box::new(rhs),
                )
            };
            return Ok(Control::Assign(key, value));
        }
        Ok(Control::Expression(self.value()?))
    }
    pub(super) fn statement(&mut self, scope: Scope, depth: usize) -> Result<Statement> {
        if depth > 20 {
            return Err(self.error("Imbrication excessive des blocs"));
        }
        let line = self.token().line;
        let pat = self.language == Language::Pattern;
        let control = match self.peek() {
            "if" => {
                self.i += 1;
                self.expect("(")?;
                let test = self.value()?;
                self.expect(")")?;
                let yes = self.body(scope, depth)?;
                let no = if self.eat("else") {
                    self.body(scope, depth)?
                } else {
                    vec![]
                };
                Control::If(test, yes, no)
            }
            "while" | "for" => {
                let counted = self.eat("for");
                if !counted {
                    self.expect("while")?;
                }
                self.expect("(")?;
                let sep = if pat { "," } else { ";" };
                let init = if counted {
                    let s = if self.peek() == sep {
                        None
                    } else {
                        Some(Box::new(Statement::Exec(
                            line,
                            Box::new(self.simple(scope, true)?),
                        )))
                    };
                    self.expect(sep)?;
                    s
                } else {
                    None
                };
                let test = if counted && self.peek() == sep {
                    Value::Number(1)
                } else {
                    self.value()?
                };
                let update = if counted {
                    self.expect(sep)?;
                    if self.peek() == ")" {
                        None
                    } else {
                        Some(Box::new(Statement::Exec(
                            line,
                            Box::new(self.simple(scope, true)?),
                        )))
                    }
                } else {
                    None
                };
                self.expect(")")?;
                let body = self.body(scope, depth)?;
                Control::Loop {
                    init,
                    test,
                    update,
                    body,
                }
            }
            "return" => {
                self.i += 1;
                let value = if self.peek() == ";" {
                    None
                } else {
                    Some(self.value()?)
                };
                self.expect(";")?;
                Control::Return(value)
            }
            "break" | "continue" => {
                let stop = self.eat("break");
                if !stop {
                    self.expect("continue")?;
                }
                self.expect(";")?;
                if stop {
                    Control::Break
                } else {
                    Control::Continue
                }
            }
            "BigEndian" | "LittleEndian" if !pat && scope != Scope::Function => {
                let big = self.eat("BigEndian");
                if !big {
                    self.expect("LittleEndian")?;
                }
                self.expect("(")?;
                self.expect(")")?;
                self.expect(";")?;
                return Ok(Statement::Endian(line, big));
            }
            "FSeek" if !pat && scope == Scope::Top => {
                self.i += 1;
                self.expect("(")?;
                let value = self.value()?;
                self.expect(")")?;
                self.expect(";")?;
                return Ok(Statement::Seek(line, value));
            }
            "local" | "const" | "++" | "--" => {
                let s = self.simple(scope, false)?;
                self.expect(";")?;
                s
            }
            _ if scope == Scope::Function
                || pat && self.ahead(2) == "="
                || matches!(
                    self.ahead(1),
                    "(" | "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--"
                ) =>
            {
                let s = self.simple(scope, false)?;
                self.expect(";")?;
                s
            }
            _ => return self.declaration(scope == Scope::Top).map(Statement::Read),
        };
        Ok(Statement::Exec(line, Box::new(control)))
    }
}
