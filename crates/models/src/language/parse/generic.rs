//! Reuse the original token positions when specializing a declaration. Each
//! specialization has its own bindings and a canonical name used by layout.
use super::*;
use hexaforge_core::language::tr;
use std::sync::Arc;

struct Template {
    kind: &'static str,
    scope: String,
    params: Vec<(String, bool)>,
    line: usize,
    start: usize,
    end: usize,
}

enum Argument {
    Ty(String),
    Number(u64),
}

#[derive(Default)]
pub(super) struct Generics {
    templates: BTreeMap<String, Arc<Template>>,
    bound: BTreeMap<String, Argument>,
    instances: BTreeSet<String>,
    pub styles: BTreeMap<String, Attributes>,
    pub work: usize,
    depth: usize,
    closing: bool,
}

impl Generics {
    pub fn symbols(&self) -> impl Iterator<Item = (usize, &'static str, String)> + '_ {
        self.templates.iter().map(|(name, t)| {
            let params = t
                .params
                .iter()
                .map(|(name, number)| {
                    if *number {
                        format!("auto {name}")
                    } else {
                        name.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");
            (t.line, t.kind, format!("{name}<{params}>"))
        })
    }

    pub fn has(&self, name: &str) -> bool {
        self.templates.contains_key(name)
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        match self.bound.get(name) {
            Some(Argument::Number(n)) => Some(*n),
            _ => None,
        }
    }
}

fn constant(expr: &Value, line: usize) -> Result<i128> {
    match expr {
        Value::Number(n) => Ok(i128::from(*n)),
        Value::Unary(..) | Value::Binary(..) | Value::Conditional(..) => {
            crate::language::arithmetic::operation(expr, line, |child| constant(child, line))
        }
        _ => Err(Error::new(
            line,
            tr("Le paramètre auto attend un entier constant"),
        )),
    }
}

impl Parser<'_> {
    pub(super) fn generic(&mut self, name: String) -> Result<()> {
        let line = self.token().line;
        let kind = match self.peek() {
            "using" => "using",
            "struct" => "struct",
            "union" => "union",
            _ => return Err(self.error(tr("Paramètres attendus sur using, struct ou union"))),
        };
        self.i += 1;
        self.identifier()?;
        self.expect("<")?;
        let mut params = Vec::new();
        let mut used = BTreeSet::new();
        loop {
            let number = self.eat("auto");
            let parameter = self.identifier()?;
            if !used.insert(parameter.clone()) || params.len() == 16 {
                return Err(self.error(tr("Paramètre répété ou limite de 16 paramètres dépassée")));
            }
            params.push((parameter, number));
            if self.eat(">") {
                break;
            }
            self.expect(",")?;
        }
        let start = self.i;
        if kind == "using" {
            self.expect("=")?;
        } else {
            self.expect("{")?;
        }
        let mut depth = usize::from(kind != "using");
        while !self.peek().is_empty() {
            match self.peek() {
                "{" => depth += 1,
                "}" => {
                    depth = depth
                        .checked_sub(1)
                        .ok_or_else(|| self.error(tr("Accolade en trop")))?
                }
                ";" if depth == 0 => break,
                _ => {}
            }
            self.i += 1;
        }
        self.expect(";")?;
        let template = Template {
            kind,
            scope: self.names.namespace.clone(),
            params,
            line,
            start,
            end: self.i,
        };
        if self
            .generics
            .templates
            .insert(name, Arc::new(template))
            .is_some()
        {
            return Err(Error::new(line, tr("Type paramétré déjà défini")));
        }
        Ok(())
    }

    pub(super) fn pattern_type(&mut self) -> Result<String> {
        let raw = self.path()?;
        if let Some(binding) = self.generics.bound.get(&raw) {
            return match binding {
                Argument::Ty(ty) => Ok(ty.clone()),
                Argument::Number(_) => {
                    Err(self.error(tr("Type attendu à la place du paramètre entier")))
                }
            };
        }
        let name = self.names.resolve(raw, false);
        let Some(t) = self.generics.templates.get(&name).cloned() else {
            return Ok(name);
        };
        if self.generics.depth >= 12 {
            return Err(self.error(tr("Types paramétrés imbriqués sur plus de 12 niveaux")));
        }
        self.generics.depth += 1;
        let ty = self.specialize(&name, &t)?;
        self.generics.depth -= 1;
        Ok(ty)
    }

    fn specialize(&mut self, name: &str, t: &Template) -> Result<String> {
        self.expect("<")?;
        let mut bindings = BTreeMap::new();
        let mut label = format!("{name}<");
        for (i, (key, number)) in t.params.iter().enumerate() {
            if i > 0 {
                self.expect(",")?;
                label.push_str(", ");
            }
            let argument = if *number {
                let line = self.token().line;
                let expr = self.expression(9, 0, self.i)?;
                let n = u64::try_from(constant(&expr, line)?)
                    .map_err(|_| Error::new(line, tr("Paramètre entier hors limites")))?;
                label.push_str(&n.to_string());
                Argument::Number(n)
            } else {
                let ty = self.type_name()?;
                label.push_str(&ty);
                Argument::Ty(ty)
            };
            if label.len() > 512 {
                return Err(self.error(tr("Nom du type paramétré trop long")));
            }
            bindings.insert(key.clone(), argument);
        }
        if self.peek() == ">>" && self.generics.depth > 1 && !self.generics.closing {
            self.generics.closing = true;
        } else if self.generics.closing {
            self.expect(">>")?;
            self.generics.closing = false;
        } else {
            self.expect(">")?;
        }
        label.push('>');
        if !self.generics.instances.insert(label.clone()) {
            return Ok(label);
        }
        self.generics.work += t.end - t.start;
        if self.generics.work > 32768 || self.generics.instances.len() > 256 {
            return Err(self.error(tr(
                "Limite de 256 spécialisations ou 32 768 jetons atteinte",
            )));
        }

        let resume = std::mem::replace(&mut self.i, t.start);
        let caller = std::mem::replace(&mut self.names.namespace, t.scope.clone());
        let outer = std::mem::replace(&mut self.generics.bound, bindings);
        let closing = std::mem::take(&mut self.generics.closing);
        let def = if t.kind == "using" {
            self.expect("=")?;
            Definition::Alias(self.type_name()?)
        } else {
            Definition::Group {
                union: t.kind == "union",
                parameters: Vec::new(),
                fields: self.members()?,
            }
        };
        if self.peek() == "[" {
            let attrs = self.attributes()?;
            self.generics.styles.insert(label.clone(), attrs);
        }
        self.expect(";")?;
        if self.i != t.end {
            return Err(self.error(tr("Fin du type paramétré inattendue")));
        }
        self.inline.insert(label.clone(), (t.line, def));
        self.i = resume;
        self.generics.closing = closing;
        self.generics.bound = outer;
        self.names.namespace = caller;
        Ok(label)
    }
}
