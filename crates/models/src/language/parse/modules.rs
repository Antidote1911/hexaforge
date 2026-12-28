//! Name resolution for Pattern Language declarations and references.
use super::*;
use hexaforge_core::language::tr;

#[derive(Default)]
pub(super) struct ScopeNames {
    pub namespace: String,
    pub outer: Vec<String>,
    symbols: BTreeSet<String>,
    values: BTreeSet<String>,
}

impl ScopeNames {
    pub(super) fn define(&mut self, name: &str, value: bool) -> String {
        let path = if self.namespace.is_empty() {
            name.to_owned()
        } else {
            format!("{}::{name}", self.namespace)
        };
        if value {
            self.values.insert(path.clone());
        } else {
            self.symbols.insert(path.clone());
        }
        path
    }

    pub(super) fn resolve(&self, name: String, value: bool) -> String {
        if self.namespace.is_empty() || name.starts_with("builtin::") {
            return name;
        }
        let mut scope = self.namespace.as_str();
        let base = name.split("::").next().unwrap();
        loop {
            let path = format!("{scope}::{name}");
            if self.values.contains(&path)
                || !value && self.symbols.contains(&path)
                || name.contains("::") && self.symbols.contains(&format!("{scope}::{base}"))
            {
                return path;
            }
            let Some((parent, _)) = scope.rsplit_once("::") else {
                return name;
            };
            scope = parent;
        }
    }
}

impl Parser<'_> {
    pub(super) fn path_len(&self) -> usize {
        let mut n = 1;
        while n < 48
            && self.ahead(n) == ":"
            && self.ahead(n + 1) == ":"
            && flow::ident(self.ahead(n + 2))
        {
            n += 3;
        }
        n
    }

    pub(super) fn path(&mut self) -> Result<String> {
        let mut name = self.identifier()?;
        while self.peek() == ":" && self.ahead(1) == ":" {
            self.i += 2;
            name.push_str("::");
            name.push_str(&self.identifier()?);
            if name.len() > 512 {
                return Err(self.error(tr("Nom qualifié trop long")));
            }
        }
        Ok(name)
    }

    pub(super) fn reference(&mut self, value: bool) -> Result<String> {
        if self.language != Language::Pattern {
            return self.identifier();
        }
        let name = self.path()?;
        Ok(self.names.resolve(name, value))
    }

    pub(super) fn namespace(&mut self) -> Result<()> {
        self.expect("namespace")?;
        let fallback = self.eat("auto");
        let name = self.path()?;
        self.expect("{")?;
        if self.names.outer.len() >= 16 || self.names.namespace.len() + name.len() > 510 {
            return Err(self.error(tr("Espace de noms trop profond")));
        }
        self.names.outer.push(self.names.namespace.clone());
        if fallback && !self.names.namespace.is_empty() {
            return Ok(());
        }
        if !self.names.namespace.is_empty() {
            self.names.namespace.push_str("::");
        }
        self.names.namespace.push_str(&name);
        Ok(())
    }

    pub(super) fn scoped_variable(&mut self, statement: &mut Statement) {
        if self.names.namespace.is_empty() {
            return;
        }
        let name = match statement {
            Statement::Read(d) => &mut d.name,
            Statement::Exec(_, control) => match control.as_mut() {
                Control::Parameter { name, .. } | Control::Local { name, .. } => name,
                _ => return,
            },
            _ => return,
        };
        *name = self.names.define(name, true);
    }
}
