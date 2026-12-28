use super::*;
use hexaforge_core::language::tr;
mod choices;

pub(in crate::language) struct Parameter {
    pub ty: String,
    pub name: String,
    pub line: usize,
    pub reference: bool,
    pub variadic: bool,
    pub default: Option<Value>,
}
pub(in crate::language) struct Function {
    pub line: usize,
    pub result: Option<String>,
    pub args: Vec<Parameter>,
    pub body: Vec<Statement>,
}
pub(in crate::language) struct Case {
    pub line: usize,
    /// One list per subject. An empty list matches any value.
    pub tests: Vec<Vec<(Value, Option<Value>)>>,
    pub body: Vec<Statement>,
}
pub(in crate::language) enum Control {
    Try(Vec<Statement>, Vec<Statement>),
    Match {
        subjects: Vec<Value>,
        cases: Vec<Case>,
        fallback: Vec<Statement>,
    },
    Parameter {
        ty: String,
        name: String,
        input: bool,
        default: Option<Value>,
    },
    Local {
        ty: String,
        name: String,
        init: Option<Value>,
        capacity: Option<Value>,
        fixed: bool,
    },
    Assign(String, Value),
    IndexedAssign(Box<Value>, String, Value),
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
    Script,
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
pub(super) fn ident(text: &str) -> bool {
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
            | "u96"
            | "u128"
            | "s8"
            | "s16"
            | "s24"
            | "s32"
            | "s48"
            | "s64"
            | "s96"
            | "s128"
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
    pub(super) fn ahead(&self, n: usize) -> &'a str {
        self.tokens.get(self.i + n).map_or("", |t| t.text)
    }
    pub(super) fn value(&mut self) -> Result<Value> {
        self.expression(1, 0, self.i)
    }
    pub(super) fn attribute_value(&mut self) -> Result<Value> {
        // Leave the closing angle bracket to the attribute list. Parentheses
        // still allow a complete comparison or conditional expression.
        self.expression(8, 0, self.i)
    }
    pub(super) fn expression(&mut self, min: u8, depth: usize, start: usize) -> Result<Value> {
        if depth > 32 || self.i.saturating_sub(start) > 112 {
            return Err(self.error(tr("Expression trop complexe")));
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
                && (integer_type(self.ahead(1))
                    || matches!(self.ahead(1), "float" | "double" | "hfloat"))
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
            text if self.language == Language::Template
                && (text.starts_with(['"', '\''])
                    || text == "L" && self.ahead(1).starts_with(['"', '\''])) =>
            {
                let wide = self.eat("L");
                let raw = self.peek();
                let units = crate::language::string::Units::literal(raw, wide, self.token().line)?;
                if raw.starts_with('\'') && units.data.len() != 1 {
                    return Err(
                        self.error(tr("Une constante caractère doit contenir une seule unité"))
                    );
                }
                self.i += 1;
                if raw.starts_with('\'') {
                    Value::Character(units.data[0], wide)
                } else {
                    Value::Literal(units)
                }
            }
            text if self.language == Language::Pattern && text.starts_with('"') => {
                self.i += 1;
                let mut value = String::new();
                let mut raw = text[1..text.len() - 1].chars();
                while let Some(c) = raw.next() {
                    value.push(if c == '\\' {
                        match raw.next() {
                            Some(c @ ('\\' | '"')) => c,
                            Some('n') => '\n',
                            Some('r') => '\r',
                            Some('t') => '\t',
                            Some('0') => '\0',
                            _ => return Err(self.error(tr("Échappement de chaîne inconnu"))),
                        }
                    } else {
                        c
                    });
                }
                Value::Text(value)
            }
            "true" | "false" => {
                let n = u64::from(self.peek() == "true");
                self.i += 1;
                Value::Number(n)
            }
            name if ident(name)
                && (self.ahead(1) == "("
                    || self.language == Language::Pattern
                        && self.ahead(self.path_len()) == "(")
                && !matches!(name, "FTell" | "FileSize") =>
            {
                let call = self.reference(false)?;
                self.expect("(")?;
                let mut args = Vec::new();
                if !self.eat(")") {
                    loop {
                        if args.len() == 16 {
                            return Err(self.error(tr("Limite de 16 arguments")));
                        }
                        let arg = if self.language == Language::Pattern
                            && call == "sizeof"
                            && ident(self.peek())
                            && matches!(self.ahead(self.path_len()), ")" | "<")
                        {
                            Value::Name(self.type_name()?)
                        } else if self.language == Language::Template
                            && call == "sizeof"
                            && matches!(
                                self.peek(),
                                "signed" | "unsigned" | "struct" | "union" | "enum"
                            )
                        {
                            if matches!(self.peek(), "struct" | "union" | "enum") {
                                self.i += 1;
                            }
                            Value::Name(self.type_name()?)
                        } else {
                            self.expression(1, depth + 1, start)?
                        };
                        args.push(arg);
                        if self.eat(")") {
                            break;
                        }
                        self.expect(",")?;
                    }
                }
                Value::Call(call, args)
            }
            _ => self.atom()?,
        };
        if self.language == Language::Template
            && self.peek() == "."
            && matches!(&left, Value::Call(name,_) if name=="parentof")
        {
            let mut suffix = String::new();
            while self.eat(".") {
                if suffix.len() > 1024 {
                    return Err(self.error(tr("Chemin de champ trop long")));
                }
                suffix.push('.');
                suffix.push_str(&self.identifier()?);
            }
            left = Value::Member(Box::new(left), suffix);
        }
        if self.peek() == "["
            && self.ahead(1) != "["
            && let Value::Name(base) = left
        {
            let mut indices = Vec::new();
            while self.ahead(1) != "[" && self.eat("[") {
                let index = self.expression(1, depth + 1, start)?;
                self.expect("]")?;
                let mut suffix = String::new();
                while self.eat(".") {
                    if suffix.len() > 1024 {
                        return Err(self.error(tr("Chemin de champ trop long")));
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
                return Err(self.error(tr("Trop d’opérateurs successifs")));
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
            if !ident(self.peek())
                || !ident(self.ahead(1))
                || self.ahead(2) != "("
                || matches!(self.peek(), "return" | "if" | "local" | "const")
            {
                return false;
            }
            let mut depth = 0;
            for (i, token) in self.tokens[self.i + 2..].iter().enumerate() {
                match token.text {
                    "(" => depth += 1,
                    ")" => {
                        depth -= 1;
                        if depth == 0 {
                            return self.ahead(i + 3) == "{";
                        }
                    }
                    ";" => return false,
                    _ => (),
                }
            }
            false
        }
    }
    pub(super) fn function(&mut self) -> Result<(String, Function)> {
        let line = self.token().line;
        let result = if self.language == Language::Pattern {
            self.expect("fn")?;
            None
        } else {
            Some(self.identifier()?)
        };
        let name = self.identifier()?;
        let args = self.parameters()?;
        let body = self.block(Scope::Function, 1)?;
        self.eat(";");
        Ok((
            name,
            Function {
                line,
                result,
                args,
                body,
            },
        ))
    }
    pub(super) fn parameters(&mut self) -> Result<Vec<Parameter>> {
        self.parameter_list(false)
    }

    pub(super) fn parameter_list(&mut self, external: bool) -> Result<Vec<Parameter>> {
        self.expect("(")?;
        let mut args = Vec::new();
        let mut names = BTreeSet::new();
        let mut optional = false;
        if self.peek() == "void" && self.ahead(1) == ")" {
            self.i += 1;
        }
        if !self.eat(")") {
            loop {
                if args.len() >= 16 {
                    return Err(self.error(tr("Limite de 16 paramètres")));
                }
                if self.language == Language::Template && matches!(self.peek(), "struct" | "union")
                {
                    self.i += 1;
                }
                let ty = if external && self.eat("const") {
                    format!("const {}", self.type_name()?)
                } else {
                    self.type_name()?
                };
                let parameter_line = self.token().line;
                let variadic = self.language == Language::Pattern && self.eat("...");
                if variadic && ty != "auto" {
                    return Err(self.error(tr("Paramètre variadique de type auto attendu")));
                }
                let reference = self.language == Language::Template && self.eat("&");
                if self.peek() == "*" {
                    return Err(self.error(tr(
                        "Pointeurs C indisponibles · utilisez un paramètre par référence",
                    )));
                }
                let key = if self.language == Language::Pattern
                    && !variadic
                    && matches!(self.peek(), "," | ")")
                {
                    format!("<{}>", args.len())
                } else {
                    self.identifier()?
                };
                if !names.insert(key.clone()) {
                    return Err(self.error(tr("Paramètre en double")));
                }
                // Array bounds in native prototypes are descriptive only.
                // There is no implicit pointer conversion in interpreted code.
                let array = external && self.eat("[");
                let key = if array {
                    if reference {
                        return Err(self.error(tr("Tableau déjà transmis par référence")));
                    }
                    if self.eat("]") {
                        format!("{key}[]")
                    } else {
                        let n = self.number()?;
                        if n == 0 {
                            return Err(self.error(tr("Taille de tableau externe nulle")));
                        }
                        self.expect("]")?;
                        format!("{key}[{n}]")
                    }
                } else {
                    key
                };
                let default = if self.language == Language::Template && self.eat("=") {
                    if reference || array {
                        return Err(self.error(tr("Une référence exige un argument explicite")));
                    }
                    optional = true;
                    Some(self.value()?)
                } else if optional {
                    return Err(self.error(tr(
                        "Valeur par défaut manquante après un paramètre facultatif",
                    )));
                } else {
                    None
                };
                args.push(Parameter {
                    ty,
                    name: key,
                    line: parameter_line,
                    reference,
                    variadic,
                    default,
                });
                if self.eat(")") {
                    break;
                }
                if variadic {
                    return Err(self.error(tr("Le paramètre variadique doit être le dernier")));
                }
                self.expect(",")?;
            }
        }
        Ok(args)
    }
    pub(super) fn block(&mut self, scope: Scope, depth: usize) -> Result<Vec<Statement>> {
        self.expect("{")?;
        let mut body = Vec::new();
        let mut names = BTreeSet::new();
        while !self.eat("}") {
            let s = self.statement(scope, depth)?;
            if self.language == Language::Pattern
                && let Statement::Read(d) = &s
                && !names.insert(d.name.clone())
            {
                return Err(Error::new(d.line, tr("Nom de champ en double")));
            }
            body.push(s);
            body.append(&mut self.trailing);
        }
        if self.language == Language::Template {
            mark_repeated(&mut body);
        }
        Ok(body)
    }
    fn body(&mut self, scope: Scope, depth: usize) -> Result<Vec<Statement>> {
        if self.peek() == "{" {
            self.block(scope, depth + 1)
        } else {
            let mut list = vec![self.statement(scope, depth + 1)?];
            list.append(&mut self.trailing);
            if self.language == Language::Template {
                mark_repeated(&mut list);
            }
            Ok(list)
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
                    || matches!(scope, Scope::Function | Scope::Script)
                    || self.language == Language::Pattern && self.ahead(2) == "="))
        {
            let ty = if local
                && self.language == Language::Template
                && matches!(self.peek(), "struct" | "union")
            {
                self.inline_type()?
            } else {
                self.type_name()?
            };
            let local = |parser: &mut Self| -> Result<Control> {
                if parser.language == Language::Template && parser.peek() == "*" {
                    return Err(
                        parser.error(tr("Pointeurs C indisponibles dans les variables locales"))
                    );
                }
                let name = parser.identifier()?;
                let capacity = if parser.language == Language::Template && parser.eat("[") {
                    let n = parser.value()?;
                    parser.expect("]")?;
                    Some(n)
                } else {
                    None
                };
                let init = if parser.eat("=") {
                    Some(parser.value()?)
                } else if fixed {
                    return Err(parser.error(tr("Initialisation de constante attendue")));
                } else {
                    None
                };
                Ok(Control::Local {
                    ty: ty.clone(),
                    name,
                    init,
                    capacity,
                    fixed,
                })
            };
            let first = local(self)?;
            while !header && self.language == Language::Template && self.eat(",") {
                let line = self.token().line;
                let next = local(self)?;
                self.trailing.push(Statement::Exec(line, Box::new(next)));
            }
            return Ok(first);
        }
        let prefix = matches!(self.peek(), "++" | "--");
        if prefix
            || self.ahead(1) == "."
            || self.language == Language::Template && self.ahead(1) == "["
            || matches!(
                self.ahead(1),
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--"
            )
        {
            let pre = self.peek();
            if prefix {
                self.i += 1;
            }
            let target = self.expression(11, 0, self.i)?;
            let op = if prefix {
                pre
            } else {
                if !matches!(
                    self.peek(),
                    "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--"
                ) {
                    return Err(self.error(tr("Affectation attendue")));
                }
                let op = self.peek();
                self.i += 1;
                op
            };
            let rhs = if matches!(op, "++" | "--") {
                Value::Number(1)
            } else {
                self.value()?
            };
            let key = match target {
                Value::Name(name) => name,
                Value::Indexed(..) if self.language == Language::Template => {
                    return Ok(Control::IndexedAssign(Box::new(target), op.to_owned(), rhs));
                }
                _ => return Err(self.error(tr("Variable attendue pour l’affectation"))),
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
    fn inline_type(&mut self) -> Result<String> {
        if ident(self.ahead(1)) && ident(self.ahead(2)) {
            self.i += 1;
            return self.identifier();
        }
        let line = self.token().line;
        let (name, def) = self.definition()?;
        if self.inline.insert(name.clone(), (line, def)).is_some() {
            return Err(Error::new(line, tr("Type déjà défini")));
        }
        Ok(name)
    }
    pub(super) fn statement(&mut self, scope: Scope, depth: usize) -> Result<Statement> {
        if depth > 20 {
            return Err(self.error(tr("Imbrication excessive des blocs")));
        }
        let line = self.token().line;
        let pat = self.language == Language::Pattern;
        let control = match self.peek() {
            "match" if pat => self.choices(scope, depth)?,
            "try" if pat => {
                self.i += 1;
                let attempt = self.block(scope, depth + 1)?;
                let fallback = if self.eat("catch") {
                    self.block(scope, depth + 1)?
                } else {
                    vec![]
                };
                Control::Try(attempt, fallback)
            }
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
            "enum" | "struct" | "union" if !pat && scope == Scope::Field => {
                let name = self.inline_type()?;
                return self
                    .typed_declaration(name, false, line, None)
                    .map(Box::new)
                    .map(Statement::Read);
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
            "FSeek" | "FSkip" if !pat && matches!(scope, Scope::Top | Scope::Script) => {
                let relative = self.peek() == "FSkip";
                self.i += 1;
                self.expect("(")?;
                let mut value = self.value()?;
                if relative {
                    value = Value::Binary("+".into(), Box::new(Value::Position), Box::new(value));
                }
                self.expect(")")?;
                self.expect(";")?;
                return Ok(Statement::Seek(line, value));
            }
            _ if pat
                && ident(self.peek())
                && ident(self.ahead(1))
                && matches!(self.ahead(2), "in" | "out") =>
            {
                if scope != Scope::Top || depth != 0 {
                    return Err(self.error(tr("Les paramètres in et out doivent être globaux")));
                }
                let ty = self.type_name()?;
                let name = self.identifier()?;
                let input = self.eat("in");
                if !input {
                    self.expect("out")?;
                }
                let default = if input && self.eat("=") {
                    Some(self.value()?)
                } else {
                    None
                };
                self.expect(";")?;
                Control::Parameter {
                    ty,
                    name,
                    input,
                    default,
                }
            }
            "local" | "const" | "++" | "--" => {
                let s = self.simple(scope, false)?;
                self.expect(";")?;
                s
            }
            _ if matches!(scope, Scope::Function | Scope::Script)
                || self.ahead(1) == "."
                || !pat && self.ahead(1) == "[" && self.ahead(2) != "["
                || pat && self.ahead(2) == "="
                || pat && self.ahead(self.path_len()) == "(" && !self.decoder_type()
                || matches!(
                    self.ahead(1),
                    "(" | "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "++" | "--"
                ) =>
            {
                let s = self.simple(scope, false)?;
                self.expect(";")?;
                s
            }
            _ => {
                return self
                    .declaration(scope == Scope::Top)
                    .map(Box::new)
                    .map(Statement::Read);
            }
        };
        Ok(Statement::Exec(line, Box::new(control)))
    }
}
