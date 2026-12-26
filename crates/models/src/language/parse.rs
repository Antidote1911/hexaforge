mod flow;
pub mod highlight;
use super::{Budget, Error, Language, Result};
use flow::Scope;
pub(super) use flow::{Control, Function};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Program {
    pub types: BTreeMap<String, Definition>,
    pub functions: BTreeMap<String, Function>,
    pub statements: Vec<Statement>,
}
pub(super) enum Definition {
    Alias(String),
    Group {
        union: bool,
        fields: Vec<Statement>,
    },
    Enum {
        repr: String,
        names: BTreeMap<i128, String>,
    },
    Bits(Vec<Bit>),
}
pub(super) struct Bit {
    pub line: usize,
    pub name: String,
    pub signed: bool,
    pub width: usize,
}
pub(super) enum Statement {
    Endian(usize, bool),
    Seek(usize, Value),
    Read(Declaration),
    Exec(usize, Box<Control>),
}
pub(super) enum Value {
    Number(u64),
    Unary(String, Box<Value>),
    Binary(String, Box<Value>, Box<Value>),
    Conditional(Box<Value>, Box<Value>, Box<Value>),
    Call(String, Vec<Value>),
    Name(String),
    Indexed(String, Vec<(Value, String)>),
    Position,
    Size,
}
pub(super) enum Count {
    UntilNull,
    Exact(Value),
}
pub(super) struct Declaration {
    pub line: usize,
    pub ty: String,
    pub name: String,
    pub count: Option<Count>,
    pub at: Option<Value>,
    pub big: Option<bool>,
    pub bits: Option<usize>,
}
#[derive(Clone, Copy)]
struct Token<'a> {
    line: usize,
    text: &'a str,
}
fn tokens<'a>(
    code: &'a str,
    language: Language,
    budget: &mut Budget<'_>,
    strings: bool,
) -> Result<Vec<Token<'a>>> {
    let code = code.strip_prefix('\u{FEFF}').unwrap_or(code);
    let b = code.as_bytes();
    let mut result = Vec::new();
    let mut line = 1;
    let mut i = 0;
    while i < b.len() {
        if i.is_multiple_of(4096) {
            budget.check(line, 0)?;
        }
        let start = i;
        if language == Language::Pattern && b[i] == b'#' {
            let text = code[i..].split('\n').next().unwrap();
            let mut words = text.split_whitespace();
            if words.next() == Some("#pragma")
                && matches!(
                    words.next(),
                    Some("magic" | "filename" | "MIME" | "author" | "description")
                )
            {
                i += text.len();
                continue;
            }
        }
        match b[i] {
            b'\n' => {
                line += 1;
                i += 1;
                continue;
            }
            c if c.is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i += 2;
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let at = line;
                i += 2;
                while i + 1 < b.len() && &b[i..i + 2] != b"*/" {
                    if b[i] == b'\n' {
                        line += 1;
                    }
                    i += 1;
                }
                if i + 1 >= b.len() {
                    return Err(Error::new(at, "Commentaire non terminé"));
                }
                i += 2;
                continue;
            }
            b'"' if strings => {
                i += 1;
                loop {
                    match b.get(i) {
                        Some(b'"') => {
                            i += 1;
                            break;
                        }
                        Some(b'\\')
                            if b.get(i + 1).is_some_and(|c| c.is_ascii() && *c != b'\n') =>
                        {
                            i += 2
                        }
                        Some(b'\n' | b'\r') | None => {
                            return Err(Error::new(line, "Chaîne non terminée"));
                        }
                        _ => i += 1,
                    }
                }
            }
            c if c.is_ascii_alphanumeric() || c == b'_' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if i - start > 128 {
                    return Err(Error::new(line, "Identifiant ou nombre trop long"));
                }
            }
            c if b"{}[]()@#;:,.=$<>-+/*%|&^!~?".contains(&c) => {
                i += 1;
                if let Some(&next) = b.get(i)
                    && (next == b'=' && b"=!<>+-*/%&|^".contains(&c)
                        || c == next && b"<>+-&|".contains(&c))
                {
                    i += 1;
                }
            }
            _ => {
                return Err(Error::new(
                    line,
                    format!(
                        "Caractère non pris en charge « {} »",
                        code[start..].chars().next().unwrap()
                    ),
                ));
            }
        }
        if result.len() >= 65536 {
            return Err(Error::new(line, "Limite de 65 536 jetons dépassée"));
        }
        budget.charge(line, 128 + i - start)?;
        result.push(Token {
            line,
            text: &code[start..i],
        });
    }
    result.push(Token { line, text: "" });
    Ok(result)
}
struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    i: usize,
    language: Language,
}
impl<'a> Parser<'a> {
    fn token(&self) -> Token<'a> {
        self.tokens[self.i]
    }
    fn peek(&self) -> &'a str {
        self.token().text
    }
    fn eat(&mut self, s: &str) -> bool {
        if self.peek() == s {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn error(&self, msg: &str) -> Error {
        let here = self.token();
        Error::new(
            here.line,
            format!(
                "{msg} · trouvé « {} »",
                if here.text.is_empty() {
                    "fin du modèle"
                } else {
                    here.text
                }
            ),
        )
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(self.error(&format!("« {s} » attendu")))
        }
    }
    fn identifier(&mut self) -> Result<String> {
        let name = self.peek();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err(self.error("Identifiant attendu"));
        }
        self.i += 1;
        Ok(name.into())
    }
    fn number(&mut self) -> Result<u64> {
        let token = self.peek();
        let value =
            hexaforge_editor::number(token).map_err(|_| self.error("Nombre entier attendu"))?;
        self.i += 1;
        Ok(value)
    }
    fn atom(&mut self) -> Result<Value> {
        if self.peek().starts_with(|c: char| c.is_ascii_digit()) {
            return Ok(Value::Number(self.number()?));
        }
        if self.language == Language::Pattern && self.eat("$") {
            return Ok(Value::Position);
        }
        if self.language == Language::Template && matches!(self.peek(), "FTell" | "FileSize") {
            let pos = self.eat("FTell");
            if !pos {
                self.expect("FileSize")?;
            }
            self.expect("(")?;
            self.expect(")")?;
            return Ok(if pos { Value::Position } else { Value::Size });
        }
        let mut name = self.identifier()?;
        while self.eat(".") {
            if name.len() > 1024 {
                return Err(self.error("Chemin de champ trop long"));
            }
            name.push('.');
            name.push_str(&self.identifier()?);
        }
        Ok(Value::Name(name))
    }
    fn width(&mut self) -> Result<usize> {
        let n = self.number()?;
        if !(1..=64).contains(&n) {
            return Err(self.error("Largeur de champ attendue entre 1 et 64 bits"));
        }
        Ok(n as usize)
    }
    fn declaration(&mut self, top: bool) -> Result<Declaration> {
        let line = self.token().line;
        let pat = self.language == Language::Pattern;
        let big = if pat && self.eat("be") {
            Some(true)
        } else if pat && self.eat("le") {
            Some(false)
        } else {
            None
        };
        let ty = self.identifier()?;
        if matches!(
            ty.as_str(),
            "while"
                | "for"
                | "if"
                | "fn"
                | "do"
                | "local"
                | "return"
                | "break"
                | "continue"
                | "import"
        ) {
            return Err(Error::new(
                line,
                format!("Instruction « {ty} » non prise en charge"),
            ));
        }
        let name = if pat && ty == "padding" && self.peek() == "[" {
            format!("padding_{}", self.i)
        } else {
            self.identifier()?
        };
        let count = if self.eat("[") {
            let n = if self.peek() == "]" {
                Count::UntilNull
            } else {
                Count::Exact(self.value()?)
            };
            self.expect("]")?;
            Some(n)
        } else {
            None
        };
        let bits = if !pat && count.is_none() && self.eat(":") {
            Some(self.width()?)
        } else {
            None
        };
        let at = if pat && top {
            self.expect("@")?;
            Some(self.value()?)
        } else {
            None
        };
        self.expect(";")?;
        Ok(Declaration {
            line,
            ty,
            name,
            count,
            at,
            big,
            bits,
        })
    }
    fn members(&mut self) -> Result<Vec<Statement>> {
        let fields = self.block(Scope::Field, 1)?;
        if fields.is_empty() {
            return Err(self.error("Structure vide"));
        }
        Ok(fields)
    }
    fn enum_members(&mut self) -> Result<BTreeMap<i128, String>> {
        self.expect("{")?;
        let mut names = BTreeMap::new();
        let mut next = 0;
        while !self.eat("}") {
            let name = self.identifier()?;
            if self.eat("=") {
                let negative = self.eat("-");
                next = i128::from(self.number()?);
                if negative {
                    next = -next;
                }
            }
            names.insert(next, name);
            next += 1;
            if !self.eat(",") {
                self.expect("}")?;
                break;
            }
        }
        Ok(names)
    }
    fn bit_members(&mut self) -> Result<Vec<Bit>> {
        self.expect("{")?;
        let mut bits = Vec::new();
        while !self.eat("}") {
            let line = self.token().line;
            let signed = self.eat("signed");
            if !signed {
                self.eat("unsigned");
            }
            let name = self.identifier()?;
            self.expect(":")?;
            let width = self.width()?;
            self.expect(";")?;
            bits.push(Bit {
                line,
                name,
                signed,
                width,
            });
        }
        if bits.is_empty() {
            return Err(self.error("Champ de bits vide"));
        }
        Ok(bits)
    }
    fn definition(&mut self) -> Result<(String, Definition)> {
        let pat = self.language == Language::Pattern;
        if pat && self.eat("using") {
            let name = self.identifier()?;
            self.expect("=")?;
            let ty = self.identifier()?;
            self.expect(";")?;
            return Ok((name, Definition::Alias(ty)));
        }
        let alias = !pat && self.eat("typedef");
        let kind = self.peek();
        if !matches!(kind, "struct" | "union" | "enum" | "bitfield") {
            if !alias {
                return Err(self.error("Définition attendue"));
            }
            let ty = self.identifier()?;
            let name = self.identifier()?;
            self.expect(";")?;
            return Ok((name, Definition::Alias(ty)));
        }
        self.i += 1;
        let name = if alias && matches!(self.peek(), "{" | "<") {
            None
        } else {
            Some(self.identifier()?)
        };
        let definition = match kind {
            "enum" => {
                let repr = if pat {
                    self.expect(":")?;
                    self.identifier()?
                } else if self.eat("<") {
                    let ty = self.identifier()?;
                    self.expect(">")?;
                    ty
                } else {
                    "int".into()
                };
                Definition::Enum {
                    repr,
                    names: self.enum_members()?,
                }
            }
            "bitfield" if pat => Definition::Bits(self.bit_members()?),
            "struct" | "union" => Definition::Group {
                union: kind == "union",
                fields: self.members()?,
            },
            _ => return Err(self.error("Syntaxe de champ de bits indisponible pour ce langage")),
        };
        let name = if alias {
            self.identifier()?
        } else {
            name.unwrap()
        };
        self.expect(";")?;
        Ok((name, definition))
    }
    fn program(mut self, budget: &mut Budget<'_>) -> Result<Program> {
        let mut types = BTreeMap::new();
        let mut functions = BTreeMap::new();
        let mut statements = Vec::new();
        let mut names = BTreeSet::new();
        while !self.peek().is_empty() {
            let line = self.token().line;
            let pat = self.language == Language::Pattern;
            budget.check(line, 0)?;
            match self.peek() {
                "struct" | "union" | "enum" | "bitfield" | "typedef" | "using" => {
                    let (name, def) = self.definition()?;
                    if types.insert(name, def).is_some() {
                        return Err(Error::new(line, "Type déjà défini"));
                    }
                }
                "#" if pat => {
                    self.i += 1;
                    self.expect("pragma")?;
                    self.expect("endian")?;
                    let big = self.eat("big");
                    if !big {
                        self.expect("little")?;
                    }
                    statements.push(Statement::Endian(line, big));
                }
                _ if self.is_function() => {
                    let (name, function) = self.function()?;
                    if functions.insert(name, function).is_some() {
                        return Err(Error::new(line, "Fonction déjà définie"));
                    }
                }
                _ => {
                    let s = self.statement(Scope::Top, 0)?;
                    if let Statement::Read(d) = &s
                        && !names.insert(d.name.clone())
                    {
                        return Err(Error::new(line, "Nom de variable en double"));
                    }
                    statements.push(s);
                }
            }
        }
        Ok(Program {
            types,
            statements,
            functions,
        })
    }
}
pub(super) fn parse(code: &str, language: Language, budget: &mut Budget<'_>) -> Result<Program> {
    let tokens = tokens(code, language, budget, false)?;
    Parser {
        tokens,
        i: 0,
        language,
    }
    .program(budget)
}
