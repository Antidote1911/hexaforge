use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

struct Parser<'a> {
    input: &'a str,
    vars: Variables,
    previous: Option<Number>,
    formula: Formula,
    functions: Vec<&'a str>,
    params: Vec<&'a str>,
}

pub(super) fn parse(
    text: &str,
    vars: Variables,
    previous: Option<Number>,
    exact: bool,
) -> Result<Formula> {
    if text.len() > 4096 {
        return Err(Error::other(tr("Expression trop longue")));
    }
    let mut p = Parser {
        input: text,
        vars,
        previous,
        functions: vec![],
        params: vec![],
        formula: Formula {
            nodes: vec![],
            functions: vec![],
            variables: vec![],
            result: 0,
            exact,
            varies: false,
        },
    };
    let block = p.take("{");
    loop {
        if p.take_word("return") {
            break;
        }
        let start = p.input;
        let ty = p.ty();
        let name = p.word();
        if !name.is_empty() && ty.is_some() && p.take("(") {
            p.function(name, ty.unwrap_or(Type::Auto))?;
            continue;
        }
        if name.is_empty() || p.input.trim_start().starts_with("==") || !p.take("=") {
            p.input = start;
            break;
        }
        if p.formula.variables.len() >= 64 {
            return Err(Error::other(tr("Limite de 64 affectations")));
        }
        let old = p
            .formula
            .variables
            .iter()
            .rev()
            .find(|(n, _, _)| n == name)
            .map(|v| v.1);
        if ty.is_some() && old.is_some() {
            return Err(Error::other(tr("Variable déjà déclarée")));
        }
        let rhs = p.expr(1, 0)?;
        p.formula
            .variables
            .push((name.into(), ty.or(old).unwrap_or(Type::Auto), rhs));
        if !p.take(";") || p.input.trim().is_empty() || p.input.trim_start().starts_with('}') {
            let index = p.formula.variables.len() - 1;
            p.formula.result = p.node(Expr::Slot(index))?;
            return p.finish(block);
        }
    }
    p.formula.result = p.expr(1, 0)?;
    p.take(";");
    p.finish(block)
}

impl<'a> Parser<'a> {
    fn finish(mut self, block: bool) -> Result<Formula> {
        if block {
            self.expect("}")?;
        }
        if !self.input.trim().is_empty() {
            return Err(Error::other(tr("Opérateur ou fin d’expression attendu")));
        }
        Ok(self.formula)
    }
    fn node(&mut self, expr: Expr) -> Result<usize> {
        let id = self.formula.nodes.len();
        if id >= 384 {
            return Err(Error::other(tr("Expression trop complexe")));
        }
        self.formula.nodes.push(expr);
        Ok(id)
    }
    fn take(&mut self, s: &str) -> bool {
        self.input = self.input.trim_start();
        if let Some(t) = self.input.strip_prefix(s) {
            self.input = t;
            true
        } else {
            false
        }
    }
    fn expect(&mut self, s: &str) -> Result<()> {
        if self.take(s) {
            Ok(())
        } else {
            Err(Error::other(say!("« {s} » attendu" => "Expected “{s}”")))
        }
    }
    fn word(&mut self) -> &'a str {
        self.input = self.input.trim_start();
        if !self
            .input
            .starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        {
            return "";
        }
        let n = self
            .input
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let (word, rest) = self.input.split_at(n);
        self.input = rest;
        word
    }
    fn take_word(&mut self, name: &str) -> bool {
        let old = self.input;
        if self.word() == name {
            return true;
        }
        self.input = old;
        false
    }
    fn ty(&mut self) -> Option<Type> {
        let old = self.input;
        Some(match self.word() {
            "int" | "long" | "int64" | "int128" => Type::Integer,
            "float" | "double" => Type::Real,
            "bool" => Type::Boolean,
            "auto" => Type::Auto,
            _ => {
                self.input = old;
                return None;
            }
        })
    }
    fn function(&mut self, name: &'a str, result: Type) -> Result<()> {
        if self.functions.len() >= 16
            || self.functions.contains(&name)
            || Math::find(name).is_some()
        {
            return Err(Error::other(tr(
                "Fonction déjà définie ou limite de 16 fonctions atteinte",
            )));
        }
        let mut types = vec![];
        if !self.take(")") {
            loop {
                let ty = self.ty().unwrap_or(Type::Auto);
                let param = self.word();
                if param.is_empty() || self.params.contains(&param) || types.len() >= 4 {
                    return Err(Error::other(tr(
                        "Un à quatre paramètres distincts attendus",
                    )));
                }
                types.push(ty);
                self.params.push(param);
                if self.take(")") {
                    break;
                }
                self.expect(",")?;
            }
        }
        self.expect("{")?;
        if !self.take_word("return") {
            return Err(Error::other(tr("La fonction doit contenir un return")));
        }
        let body = self.expr(1, 0)?;
        self.expect(";")?;
        self.expect("}")?;
        self.take(";");
        self.params.clear();
        self.functions.push(name);
        self.formula.functions.push(Function {
            types,
            result,
            body,
        });
        Ok(())
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<usize> {
        if depth >= 40 {
            return Err(Error::other(tr("Expression trop imbriquée")));
        }
        let mut a = if self.take("(") {
            let v = self.expr(1, depth + 1)?;
            self.expect(")")?;
            v
        } else if let Some(op) = ["+", "-", "!", "~"].into_iter().find(|op| self.take(op)) {
            let v = self.expr(11, depth + 1)?;
            self.node(Expr::Unary(op, v))?
        } else {
            self.atom(depth)?
        };
        loop {
            self.input = self.input.trim_start();
            // Always recognize the longest token before applying precedence.
            let Some((op, priority)) = [
                ("||", 1),
                ("&&", 2),
                ("|", 3),
                ("^", 4),
                ("&", 5),
                ("==", 6),
                ("!=", 6),
                ("<<", 8),
                (">>", 8),
                ("<=", 7),
                (">=", 7),
                ("<", 7),
                (">", 7),
                ("+", 9),
                ("-", 9),
                ("**", 11),
                ("*", 10),
                ("/", 10),
                ("%", 10),
            ]
            .into_iter()
            .find(|(op, _)| self.input.starts_with(op)) else {
                break;
            };
            if priority < min {
                break;
            }
            self.input = &self.input[op.len()..];
            let b = self.expr(priority + u8::from(op != "**"), depth + 1)?;
            a = self.node(Expr::Binary(op, a, b))?;
        }
        if min == 1 && self.take("?") {
            let yes = self.expr(1, depth + 1)?;
            self.expect(":")?;
            let no = self.expr(1, depth + 1)?;
            a = self.node(Expr::If(a, yes, no))?;
        }
        Ok(a)
    }
    fn atom(&mut self, depth: usize) -> Result<usize> {
        let id = self.word();
        if id.is_empty() {
            let value = self.literal()?;
            return self.node(Expr::Constant(value));
        }
        if self.take("(") {
            let mut args = Vec::new();
            if !self.take(")") {
                loop {
                    if args.len() >= 4 {
                        return Err(Error::other(tr("Quatre arguments au maximum")));
                    }
                    args.push(self.expr(1, depth + 1)?);
                    if self.take(")") {
                        break;
                    }
                    self.expect(",")?;
                }
            }
            if let Some(op) = Math::find(&id.to_ascii_lowercase()) {
                if op.arity() == args.len() {
                    return self.node(Expr::Builtin(op, args));
                }
            } else if let Some(i) = self.functions.iter().position(|&n| n == id)
                && self.formula.functions[i].types.len() == args.len()
            {
                return self.node(Expr::Call(i, args));
            }
            return Err(Error::other(say!(
                "Fonction ou nombre d’arguments inconnu · {id}" => "Unknown function or wrong number of arguments · {id}"
            )));
        }
        if let Some(i) = self.params.iter().position(|&n| n == id) {
            return self.node(Expr::Arg(i));
        }
        if let Some(i) = self.formula.variables.iter().rposition(|(n, _, _)| n == id) {
            return self.node(Expr::Slot(i));
        }
        use std::f64::consts;
        let val = match id {
            "x" => {
                self.formula.varies = true;
                return self.node(Expr::X);
            }
            "pi" | "PI" => Real(consts::PI),
            "e" => Real(consts::E),
            "tau" => Real(consts::TAU),
            "true" => Int(1),
            "false" => Int(0),
            "offset" => Int(self.vars.offset.into()),
            "adresse" | "address" => Int(self.vars.address.into()),
            "taille" | "size" => Int(self.vars.length.into()),
            "selection" | "sel" => Int(self.vars.selection.into()),
            "ans" => self
                .previous
                .or(self.vars.previous.map(Int))
                .ok_or_else(|| Error::other(tr("Aucun résultat précédent")))?,
            _ => {
                return Err(Error::other(
                    say!("Variable inconnue · {id}" => "Unknown variable · {id}"),
                ));
            }
        };
        self.node(Expr::Constant(val))
    }
    fn literal(&mut self) -> Result<Number> {
        let s = self.input;
        let mut end = 0;
        for (i, c) in s.char_indices() {
            if !(c.is_ascii_alphanumeric()
                || matches!(c, '_' | '.')
                || (matches!(c, '+' | '-')
                    && s[..i].ends_with(['e', 'E'])
                    && !s.starts_with("0x")
                    && !s.starts_with("0X")))
            {
                break;
            }
            end = i + 1;
        }
        if end == 0 {
            return Err(Error::other(tr("Nombre ou variable attendu")));
        }
        self.input = &s[end..];
        let token = &s[..end];
        if self.formula.exact
            && token.len() > 1
            && token.starts_with('0')
            && token.bytes().all(|c| c.is_ascii_digit())
        {
            return i128::from_str_radix(token, 8)
                .map(Int)
                .map_err(|_| Error::other(tr("Valeur octale invalide")));
        }
        if let Ok(n) = crate::number(token) {
            return Ok(Int(n.into()));
        }
        if token.bytes().all(|c| c.is_ascii_digit() || c == b'_') {
            return token
                .replace('_', "")
                .parse::<i128>()
                .map(Int)
                .map_err(|_| overflow());
        }
        finite(
            token
                .parse()
                .map_err(|_| Error::other(tr("Nombre invalide")))?,
        )
    }
}
