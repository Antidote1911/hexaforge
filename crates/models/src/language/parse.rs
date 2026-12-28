mod attributes;
mod generic;
mod modules;
mod pragmas;
pub(super) use attributes::{Attributes, Edit, NumberFormat, PatternAttributes};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use pragmas::{BitOrder, Pragmas};
mod flow;
pub mod highlight;
use super::{Budget, Error, Language, Result};
use flow::Scope;
pub(super) use flow::{Control, Function, Parameter};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Program {
    pub generic_types: Vec<(usize, &'static str, String)>,
    pub pragmas: Pragmas,
    pub sections: bool,
    pub reflect: bool,
    pub inspect: bool,
    pub constants: BTreeMap<String, i128>,
    pub types: BTreeMap<String, Definition>,
    pub styles: BTreeMap<String, Attributes>,
    pub definitions: BTreeMap<String, usize>,
    pub functions: BTreeMap<String, Function>,
    pub externals: BTreeMap<String, super::ExternalFunction>,
    pub statements: Vec<Statement>,
}
pub(super) enum Definition {
    Alias(String),
    Group {
        union: bool,
        parameters: Vec<Parameter>,
        fields: Vec<Statement>,
    },
    Enum {
        repr: String,
        names: std::sync::Arc<BTreeMap<i128, String>>,
    },
    Bits {
        members: Vec<Bit>,
        order: Option<BitOrder>,
    },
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
    Read(Box<Declaration>),
    Exec(usize, Box<Control>),
}
pub(super) enum Value {
    Text(String),
    Literal(super::string::Units),
    Character(u16, bool),
    Member(Box<Value>, String),
    Number(u64),
    Real(f64),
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
pub(super) struct Pointer {
    pub ty: String,
    pub big: Option<bool>,
}
pub(super) struct Declaration {
    pub line: usize,
    pub ty: String,
    pub name: String,
    pub count: Option<Count>,
    pub at: Option<Value>,
    pub section: Option<Box<Value>>,
    pub big: Option<bool>,
    pub pointer: Option<Pointer>,
    pub bits: Option<usize>,
    pub attrs: Attributes,
    pub args: Vec<Value>,
    pub repeated: bool,
}
#[derive(Clone, Copy)]
struct Token<'a> {
    line: usize,
    text: &'a str,
}
fn real_end(bytes: &[u8]) -> Option<usize> {
    let mut i = 0;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let fraction = bytes.get(i) == Some(&b'.') && bytes.get(i + 1) != Some(&b'.');
    if fraction {
        i += 1;
        if i == 1 && !bytes.get(i).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !bytes.get(i).is_some_and(u8::is_ascii_digit) {
            return None;
        }
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
    } else if !fraction {
        return None;
    }
    if matches!(bytes.get(i), Some(b'f' | b'F')) {
        i += 1;
    }
    (!bytes
        .get(i)
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_'))
    .then_some(i)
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
                    return Err(Error::new(at, tr("Commentaire non terminé")));
                }
                i += 2;
                continue;
            }
            quote @ (b'"' | b'\'')
                if strings && (quote == b'"' || language == Language::Template) =>
            {
                i += 1;
                loop {
                    match b.get(i) {
                        Some(&c) if c == quote => {
                            i += 1;
                            break;
                        }
                        Some(b'\\')
                            if b.get(i + 1).is_some_and(|c| c.is_ascii() && *c != b'\n') =>
                        {
                            i += 2
                        }
                        Some(b'\n' | b'\r') | None => {
                            return Err(Error::new(line, tr("Chaîne non terminée")));
                        }
                        _ => i += 1,
                    }
                }
            }
            c if (c.is_ascii_digit() || c == b'.')
                && let Some(n) = real_end(&b[i..]) =>
            {
                if n > 128 {
                    return Err(Error::new(line, tr("Nombre réel trop long")));
                }
                i += n;
            }
            c if c.is_ascii_alphanumeric() || c == b'_' => {
                i += 1;
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                    i += 1;
                }
                if i - start > 128 {
                    return Err(Error::new(line, tr("Identifiant ou nombre trop long")));
                }
            }
            b'.' if language == Language::Pattern && b[i..].starts_with(b"...") => i += 3,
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
                    say!(
                        "Caractère non pris en charge « {} »" => "Unsupported character “{}”",
                        code[start..].chars().next().unwrap()
                    ),
                ));
            }
        }
        if result.len() >= 65536 {
            return Err(Error::new(line, tr("Limite de 65 536 jetons dépassée")));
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
    names: modules::ScopeNames,
    generics: generic::Generics,
    group_depth: usize,
    trailing: Vec<Statement>,
    inline: BTreeMap<String, (usize, Definition)>,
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
            say!(
                "{msg} · trouvé « {} »" => "{msg} · found “{}”",
                if here.text.is_empty() {
                    tr("fin du modèle")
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
            Err(self.error(&say!("« {s} » attendu" => "Expected “{s}”")))
        }
    }
    fn identifier(&mut self) -> Result<String> {
        let name = self.peek();
        if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
            return Err(self.error(tr("Identifiant attendu")));
        }
        self.i += 1;
        Ok(name.into())
    }
    fn decoder_type(&self) -> bool {
        self.language == Language::Pattern
            && self.ahead(10) == "<"
            && ["builtin", ":", ":", "hex", ":", ":", "dec", ":", ":"]
                .iter()
                .enumerate()
                .all(|(i, part)| self.ahead(i) == *part)
    }

    fn type_name(&mut self) -> Result<String> {
        if self.language == Language::Pattern {
            return self.pattern_type();
        }
        if self.language != Language::Template || !matches!(self.peek(), "signed" | "unsigned") {
            return self.identifier();
        }
        let unsigned = self.peek() == "unsigned";
        self.i += 1;
        let (signed, positive) = match self.peek() {
            "char" | "byte" | "int8" => ("byte", "ubyte"),
            "short" | "int16" => ("short", "ushort"),
            "int" | "long" | "int32" => ("int", "uint"),
            "int64" | "__int64" | "quad" => ("int64", "uint64"),
            _ => return Ok(if unsigned { "uint" } else { "int" }.into()),
        };
        let suffix = matches!(self.peek(), "short" | "long");
        self.i += 1;
        if suffix {
            self.eat("int");
        }
        Ok(if unsigned { positive } else { signed }.into())
    }

    fn number(&mut self) -> Result<u64> {
        let token = self.peek();
        let value =
            hexaforge_editor::number(token).map_err(|_| self.error(tr("Nombre entier attendu")))?;
        self.i += 1;
        Ok(value)
    }
    fn atom(&mut self) -> Result<Value> {
        if let Some(n) = self.generics.number(self.peek()) {
            self.i += 1;
            return Ok(Value::Number(n));
        }
        if self
            .peek()
            .starts_with(|c: char| c.is_ascii_digit() || c == '.')
            && real_end(self.peek().as_bytes()) == Some(self.peek().len())
        {
            let token = self.peek();
            let n = if let Some(raw) = token.strip_suffix(['f', 'F']) {
                raw.parse::<f32>().ok().map(f64::from)
            } else {
                token.parse::<f64>().ok()
            }
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.error(tr("Nombre réel non représentable")))?;
            self.i += 1;
            return Ok(Value::Real(n));
        }
        if self.peek().starts_with(|c: char| c.is_ascii_digit()) {
            return Ok(Value::Number(self.number()?));
        }
        if self.language == Language::Pattern && self.eat("$") {
            return Ok(Value::Position);
        }
        if self.language == Language::Template
            && matches!(self.peek(), "FTell" | "FileSize")
            && self.ahead(1) == "("
        {
            let pos = self.eat("FTell");
            if !pos {
                self.expect("FileSize")?;
            }
            self.expect("(")?;
            self.expect(")")?;
            return Ok(if pos { Value::Position } else { Value::Size });
        }
        let mut name = self.reference(true)?;
        while self.eat(".") {
            if name.len() > 1024 {
                return Err(self.error(tr("Chemin de champ trop long")));
            }
            name.push('.');
            name.push_str(&self.identifier()?);
        }
        Ok(Value::Name(name))
    }
    fn width(&mut self) -> Result<usize> {
        let n = self.number()?;
        if !(1..=64).contains(&n) {
            return Err(self.error(tr("Largeur de champ attendue entre 1 et 64 bits")));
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
        let ty = self.type_name()?;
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
                say!("Instruction « {ty} » non prise en charge" => "Unsupported statement “{ty}”"),
            ));
        }
        self.typed_declaration(ty, top, line, big)
    }

    fn typed_declaration(
        &mut self,
        ty: String,
        top: bool,
        line: usize,
        big: Option<bool>,
    ) -> Result<Declaration> {
        let first = self.declarator(ty.clone(), top, line, big)?;
        while self.language == Language::Template && self.eat(",") {
            let item = self.declarator(ty.clone(), top, self.token().line, big)?;
            self.trailing.push(Statement::Read(Box::new(item)));
        }
        self.expect(";")?;
        Ok(first)
    }

    fn declarator(
        &mut self,
        ty: String,
        top: bool,
        line: usize,
        big: Option<bool>,
    ) -> Result<Declaration> {
        let pat = self.language == Language::Pattern;
        let mut args = Vec::new();
        if pat && ty.starts_with("builtin::hex::dec::") {
            self.expect("<")?;
            args.push(self.attribute_value()?);
            if self.eat(",") {
                args.push(self.attribute_value()?);
            }
            self.expect(">")?;
        }
        if !pat && self.peek() == "*" {
            return Err(self.error(tr(
                "Les pointeurs C ne sont pas pris en charge dans les modèles .bt",
            )));
        }
        let is_pointer = pat && self.eat("*");
        let unnamed = !pat && self.peek() == ":";
        let name = if unnamed {
            format!("<bits_{}>", self.i)
        } else if pat && ty == "padding" && self.peek() == "[" {
            format!("padding_{}", self.i)
        } else {
            self.identifier()?
        };
        if !pat && self.eat("(") && !self.eat(")") {
            loop {
                if args.len() == 16 {
                    return Err(self.error(tr("Limite de 16 arguments")));
                }
                args.push(self.value()?);
                if self.eat(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        let count = if (!pat || self.ahead(1) != "[") && self.eat("[") {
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
        if !pat && self.peek() == "[" {
            return Err(self.error(tr("Tableau multidimensionnel direct non pris en charge · utilisez une structure contenant une ligne")));
        }
        let bits = if !pat && count.is_none() && self.eat(":") {
            Some(self.width()?)
        } else {
            None
        };
        let pointer = if is_pointer {
            self.expect(":")?;
            let big = if self.eat("be") {
                Some(true)
            } else if self.eat("le") {
                Some(false)
            } else {
                None
            };
            Some(Pointer {
                ty: self.type_name()?,
                big,
            })
        } else {
            None
        };
        let at = if pat && top {
            self.expect("@")?;
            Some(self.value()?)
        } else {
            None
        };
        let section = if pat && top && self.eat("in") {
            Some(Box::new(self.value()?))
        } else {
            None
        };
        let mut attrs = self.attributes()?;
        if attrs.pointer_base.is_some() && pointer.is_none() {
            return Err(self.error(tr("pointer_base exige un pointeur typé")));
        }
        if unnamed {
            attrs.hidden = Some(true);
            attrs.edit = Some(Edit::None);
        }
        Ok(Declaration {
            pointer,
            args,
            section,
            repeated: false,
            attrs,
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
        if self.group_depth >= 20 {
            return Err(self.error(tr("Imbrication excessive des types")));
        }
        self.group_depth += 1;
        let fields = self.block(Scope::Field, 1)?;
        self.group_depth -= 1;
        if fields.is_empty() && self.language == Language::Pattern {
            return Err(self.error(tr("Structure vide")));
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
            return Err(self.error(tr("Champ de bits vide")));
        }
        Ok(bits)
    }
    fn definition(&mut self) -> Result<(String, Definition)> {
        let pat = self.language == Language::Pattern;
        if pat && self.eat("using") {
            let name = self.identifier()?;
            self.expect("=")?;
            let ty = self.type_name()?;
            return Ok((name, Definition::Alias(ty)));
        }
        let alias = !pat && self.eat("typedef");
        let kind = self.peek();
        if !matches!(kind, "struct" | "union" | "enum" | "bitfield") {
            if !alias {
                return Err(self.error(tr("Définition attendue")));
            }
            let ty = self.type_name()?;
            let name = self.identifier()?;
            return Ok((name, Definition::Alias(ty)));
        }
        self.i += 1;
        let repr_before = if !pat && kind == "enum" && self.eat("<") {
            let ty = self.type_name()?;
            self.expect(">")?;
            Some(ty)
        } else {
            None
        };
        let name = if alias && matches!(self.peek(), "{" | "(") {
            None
        } else if !pat && matches!(self.peek(), "{" | "(") {
            Some(format!("<{kind}_{}>", self.i))
        } else {
            Some(self.identifier()?)
        };
        let definition = match kind {
            "enum" => {
                let repr = if pat {
                    self.expect(":")?;
                    self.type_name()?
                } else if let Some(ty) = repr_before {
                    ty
                } else if self.eat("<") {
                    let ty = self.type_name()?;
                    self.expect(">")?;
                    ty
                } else {
                    "int".into()
                };
                Definition::Enum {
                    repr,
                    names: self.enum_members()?.into(),
                }
            }
            "bitfield" if pat => {
                let members = self.bit_members()?;
                let order = self.bit_order(&members)?;
                Definition::Bits { members, order }
            }
            "struct" | "union" => Definition::Group {
                union: kind == "union",
                parameters: if !pat && self.peek() == "(" {
                    self.parameters()?
                } else {
                    Vec::new()
                },
                fields: self.members()?,
            },
            _ => {
                return Err(self.error(tr("Syntaxe de champ de bits indisponible pour ce langage")));
            }
        };
        let name = if alias {
            self.identifier()?
        } else {
            name.unwrap()
        };
        Ok((name, definition))
    }
    fn external_block(
        &mut self,
        externals: &mut BTreeMap<String, super::ExternalFunction>,
        functions: &BTreeMap<String, Function>,
    ) -> Result<()> {
        self.expect("#")?;
        self.expect("link")?;
        let library = self.peek();
        if !library.starts_with('"') || library.len() <= 2 || library.len() > 1026 {
            return Err(self.error(tr("Nom de bibliothèque attendu après #link")));
        }
        let library = std::sync::Arc::<str>::from(&library[1..library.len() - 1]);
        self.i += 1;
        while !self.eat("#") {
            if self.peek().is_empty() {
                return Err(self.error(tr("Bloc #link sans #endlink")));
            }
            let line = self.token().line;
            let mut result = self.type_name()?;
            if self.eat("[") {
                self.expect("]")?;
                result.push_str("[]");
            }
            if self.peek() == "*" {
                return Err(self.error(tr("Retour par pointeur C indisponible dans #link")));
            }
            let name = self.identifier()?;
            let args = self.parameter_list(true)?;
            if !self.eat(";") {
                return Err(self.error(tr("Prototype sans corps attendu dans #link")));
            }
            if functions.contains_key(&name) || externals.contains_key(&name) {
                return Err(Error::new(
                    line,
                    say!("Fonction déjà déclarée · {name}" => "Function already declared · {name}"),
                ));
            }
            if externals.len() >= 1024 {
                return Err(Error::new(line, tr("Limite de 1 024 prototypes externes")));
            }
            let parameters = args
                .into_iter()
                .map(|arg| {
                    format!(
                        "{} {}{}{}",
                        arg.ty,
                        if arg.reference { "&" } else { "" },
                        arg.name,
                        if arg.default.is_some() { " = …" } else { "" }
                    )
                })
                .collect();
            externals.insert(
                name,
                super::ExternalFunction {
                    library: library.clone(),
                    line,
                    result,
                    parameters,
                },
            );
        }
        self.expect("endlink")
    }

    fn program(mut self, budget: &mut Budget<'_>, script: bool) -> Result<Program> {
        let mut pragmas = Pragmas::default();
        let mut types = BTreeMap::new();
        let mut styles = BTreeMap::new();
        let mut forwards = BTreeMap::new();
        let mut definitions = BTreeMap::new();
        let mut functions = BTreeMap::new();
        let mut externals = BTreeMap::new();
        let mut statements = Vec::new();
        let mut names = BTreeSet::new();
        while !self.peek().is_empty() {
            let line = self.token().line;
            let pat = self.language == Language::Pattern;
            budget.check(line, 0)?;
            match self.peek() {
                "namespace" if pat => self.namespace()?,
                "}" if pat && !self.names.outer.is_empty() => {
                    self.i += 1;
                    self.eat(";");
                    self.names.namespace = self.names.outer.pop().unwrap();
                }
                "struct" | "union" | "enum" | "bitfield" | "typedef" | "using" => {
                    let kind = self.peek();
                    if pat {
                        let name = self.names.define(self.ahead(1), false);
                        if self.generics.has(&name) || types.contains_key(&name) {
                            return Err(self.error(tr("Type déjà défini")));
                        }
                        if self.ahead(2) == "<" {
                            self.generic(name)?;
                            continue;
                        }
                    }
                    if !pat
                        && matches!(kind, "struct" | "union")
                        && self.tokens.get(self.i + 2).is_some_and(|t| t.text == ";")
                    {
                        self.i += 1;
                        let name = self.identifier()?;
                        self.expect(";")?;
                        forwards.insert(name, (line, kind == "union"));
                        continue;
                    }
                    if !pat
                        && matches!(kind, "struct" | "union" | "enum")
                        && flow::ident(self.ahead(1))
                        && flow::ident(self.ahead(2))
                    {
                        self.i += 1;
                        if script {
                            statements.push(self.statement(Scope::Script, 0)?);
                        } else {
                            statements.push(Statement::Read(Box::new(self.declaration(true)?)));
                        }
                        statements.append(&mut self.trailing);
                        continue;
                    }
                    let (name, def) = self.definition()?;
                    let name = if pat {
                        self.names.define(&name, false)
                    } else {
                        name
                    };
                    if !pat
                        && matches!(kind, "enum" | "struct" | "union")
                        && !matches!(self.peek(), ";" | "<")
                    {
                        if script {
                            return Err(
                                self.error(tr("Déclarez la structure du script avant sa variable"))
                            );
                        }
                        statements.push(Statement::Read(Box::new(self.typed_declaration(
                            name.clone(),
                            true,
                            line,
                            None,
                        )?)));
                    } else {
                        if !pat && self.peek() == "<" || pat && self.peek() == "[" {
                            styles.insert(name.clone(), self.attributes()?);
                        }
                        self.expect(";")?;
                    }
                    definitions.insert(name.clone(), line);
                    if types.insert(name, def).is_some() {
                        return Err(Error::new(line, tr("Type déjà défini")));
                    }
                }
                "#" if pat => self.pragma(&mut pragmas)?,
                "#" if !pat => self.external_block(&mut externals, &functions)?,
                _ if self.is_function() => {
                    if pat {
                        self.names.define(self.ahead(1), false);
                    }
                    let (name, function) = self.function()?;
                    let name = if pat {
                        self.names.define(&name, false)
                    } else {
                        name
                    };
                    if externals.contains_key(&name) || functions.insert(name, function).is_some() {
                        return Err(Error::new(line, tr("Fonction déjà définie")));
                    }
                }
                _ => {
                    let mut s =
                        self.statement(if script { Scope::Script } else { Scope::Top }, 0)?;
                    self.scoped_variable(&mut s);
                    let name = match &s {
                        Statement::Read(d) => Some(&d.name),
                        Statement::Exec(_, control) => match control.as_ref() {
                            Control::Parameter { name, .. } | Control::Local { name, .. } => {
                                Some(name)
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    if pat && name.is_some_and(|name| !names.insert(name.clone())) {
                        return Err(Error::new(line, tr("Nom de variable en double")));
                    }
                    statements.push(s);
                }
            }
            statements.append(&mut self.trailing);
        }
        let mut constants = BTreeMap::new();
        if !self.names.outer.is_empty() {
            return Err(self.error(tr("Espace de noms non terminé")));
        }
        budget.charge(1, self.generics.work * 128)?;
        styles.append(&mut self.generics.styles);
        for (name, (line, def)) in self.inline {
            definitions.insert(name.clone(), line);
            if types.insert(name, def).is_some() {
                return Err(Error::new(line, tr("Type déjà défini")));
            }
        }
        if self.language == Language::Pattern {
            for (ty, def) in &types {
                if let Definition::Enum { names, .. } = def {
                    for (&value, name) in names.iter() {
                        constants.insert(format!("{ty}::{name}"), value);
                    }
                }
            }
        }
        if self.language == Language::Template {
            mark_repeated(&mut statements);
            for (name, (line, union)) in forwards {
                if !matches!(types.get(&name),Some(Definition::Group {union:kind,..}) if *kind==union)
                {
                    return Err(Error::new(
                        line,
                        say!("Définition manquante ou incompatible pour « {name} »" => "Missing or incompatible definition for “{name}”"),
                    ));
                }
            }
            for def in types.values() {
                if let Definition::Enum { names, .. } = def {
                    for (&value, name) in names.iter() {
                        constants.insert(name.clone(), value);
                    }
                }
            }
        }
        budget.limits.depth = budget.limits.depth.min(pragmas.depth);
        budget.limits.fields = budget.limits.fields.min(pragmas.fields);
        let reflect = self.language == Language::Pattern
            && self
                .tokens
                .windows(7)
                .any(|p| p[0].text == "builtin" && p[3].text == "std" && p[6].text == "core");
        Ok(Program {
            generic_types: self.generics.symbols().collect(),
            pragmas,
            reflect,
            inspect: reflect
                || self
                    .tokens
                    .iter()
                    .any(|t| matches!(t.text, "sizeof" | "SwapBytes"))
                || self.language == Language::Template
                    && self.tokens.iter().any(|t| {
                        matches!(
                            t.text,
                            "sizeof"
                                | "ConvertDataToBytes"
                                | "FindFirst"
                                | "FindAll"
                                | "ReplaceAll"
                                | "HexOperation"
                                | "CopyBytesToClipboard"
                                | "ChecksumAlgArrayBytes"
                                | "ChecksumAlgArrayStr"
                                | "EnumFlagsToString"
                                | "EnumToString"
                                | "ConvertASCIIToUNICODE"
                                | "ConvertASCIIToUNICODEW"
                                | "ConvertUNICODEToASCII"
                                | "ConvertBytesToHFloat"
                                | "ConvertBytesToFloat"
                                | "ConvertBytesToDouble"
                                | "WriteBytes"
                                | "startof"
                                | "exists"
                                | "this"
                                | "parentof"
                                | "&"
                                | "read"
                                | "name"
                                | "comment"
                                | "fgcolor"
                                | "bgcolor"
                                | "hidden"
                                | "size"
                                | "pos"
                                | "localpos"
                        )
                    }),
            constants,
            sections: self.language == Language::Pattern
                && self.tokens.iter().any(|t| t.text == "builtin"),
            styles,
            definitions,
            types,
            statements,
            functions,
            externals,
        })
    }
}
fn parser<'a>(code: &'a str, language: Language, budget: &mut Budget<'_>) -> Result<Parser<'a>> {
    let tokens = tokens(code, language, budget, true)?;
    Ok(Parser {
        names: Default::default(),
        generics: Default::default(),
        group_depth: 0,
        trailing: Vec::new(),
        inline: Default::default(),
        tokens,
        i: 0,
        language,
    })
}

pub(super) fn parse(code: &str, language: Language, budget: &mut Budget<'_>) -> Result<Program> {
    parser(code, language, budget)?.program(budget, false)
}

pub(super) fn script(code: &str, budget: &mut Budget<'_>) -> Result<Program> {
    parser(code, Language::Template, budget)?.program(budget, true)
}

pub(super) fn expression(code: &str, language: Language, budget: &mut Budget<'_>) -> Result<Value> {
    let mut parser = parser(code, language, budget)?;
    let value = parser.value()?;
    if !parser.peek().is_empty() {
        return Err(parser.error(tr("Fin de l’expression attendue")));
    }
    Ok(value)
}

// Mark both declarations before the first one executes so x[0] can be read
// in the expression between two occurrences of x.
fn mark_repeated(statements: &mut [Statement]) {
    let mut names = BTreeMap::new();
    for s in &*statements {
        if let Statement::Read(d) = s {
            *names.entry(d.name.clone()).or_insert(0usize) += 1;
        }
    }
    for s in statements {
        if let Statement::Read(d) = s {
            d.repeated = names[&d.name] > 1;
        }
    }
}
