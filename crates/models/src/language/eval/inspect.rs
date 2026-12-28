use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::ops::Range;

#[derive(Clone)]
pub(super) struct Object {
    pub range: Range<u64>,
    pub ty: String,
}

impl Engine<'_, '_> {
    pub(super) fn remember(&mut self, field: &Field) -> Result<()> {
        if !self.program.inspect {
            return Ok(());
        }
        if let Some(obj) = self.objects.get_mut(&field.path) {
            obj.range = field.range.clone();
            return Ok(());
        }
        self.budget.charge(
            field.line.unwrap_or(1),
            128 + field.path.len() + field.type_name.len(),
        )?;
        self.objects.insert(
            field.path.clone(),
            Object {
                range: field.range.clone(),
                ty: field.type_name.clone(),
            },
        );
        Ok(())
    }

    pub(super) fn explicit_path(&self, name: &str, parent: &str) -> Option<String> {
        let i = name.find(['.', '[']).unwrap_or(name.len());
        let root = &name[..i];
        let base = if root == "this" {
            parent
        } else {
            self.links.last()?.get(root)?
        };
        Some(format!("{base}{}", &name[i..]))
    }

    pub(super) fn qualify(&self, name: &str, parent: &str) -> String {
        if let Some(path) = self.explicit_path(name, parent) {
            return path;
        }
        if self.local_type(name).is_some() {
            return name.into();
        }
        if !parent.is_empty() {
            let scoped = format!("{parent}.{name}");
            let key = scoped
                .rsplit_once('[')
                .map_or(scoped.as_str(), |(prefix, _)| prefix);
            if self.objects.contains_key(&scoped)
                || self.memory.wide.contains_key(&scoped)
                || self.memory.reals.contains_key(&scoped)
                || self.memory.decoded.contains_key(&scoped)
                || self.values.contains_key(&scoped)
                || self.strings.contains_key(&scoped)
                || self.formats.strings.contains_key(&scoped)
                || self.formats.counts.contains_key(&scoped)
                || self.aliases.contains_key(&scoped)
                || self.pending.contains_key(key)
            {
                return self.aliases.get(&scoped).cloned().unwrap_or(scoped);
            }
        }
        if let Some((base, suffix)) = name.rsplit_once('.')
            && let Some(alias) = self.aliases.get(base)
        {
            return format!("{alias}.{suffix}");
        }
        self.aliases
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.into())
    }

    pub(super) fn object_path(&mut self, expr: &Value, parent: &str, at: Place) -> Result<String> {
        let path = match expr {
            Value::Name(name) => self.qualify(name, parent),
            Value::Indexed(name, indices) => {
                let mut name = name.clone();
                for (index, suffix) in indices {
                    let i = self.value(index, parent, at)?;
                    name.push_str(&format!("[{i}]{suffix}"));
                }
                self.qualify(&name, parent)
            }
            Value::Member(base, suffix) => {
                format!("{}{suffix}", self.object_path(base, parent, at)?)
            }
            Value::Call(name, args) if name == "parentof" => {
                let [value] = args.as_slice() else {
                    return Err(Error::new(at.line, tr("parentof attend une variable")));
                };
                let child = self.object_path(value, parent, at)?;
                if !self.objects.contains_key(&child) && self.local_type(&child).is_none() {
                    return Err(Error::new(at.line, tr("Variable inconnue pour parentof")));
                }
                child
                    .rsplit_once('.')
                    .map(|(p, _)| p.to_owned())
                    .filter(|p| self.objects.contains_key(p) || self.local_type(p).is_some())
                    .ok_or_else(|| {
                        Error::new(at.line, say!("« {child} » n’a pas de structure parente" => "“{child}” has no parent structure"))
                    })?
            }
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("Nom de variable ou de type attendu"),
                ));
            }
        };
        if path.len() > 2048 {
            return Err(Error::new(at.line, tr("Chemin de champ trop long")));
        }
        if !self.objects.contains_key(&path) && !self.pending.is_empty() {
            self.field_value(&path, at.line)?;
        }
        Ok(path)
    }

    pub(super) fn inspect(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let [expr] = args else {
            return Err(Error::new(
                at.line,
                say!("{name} attend un argument" => "{name} expects one argument"),
            ));
        };
        if name == "function_exists" {
            let Value::Name(key) = expr else {
                return Err(Error::new(at.line, tr("Nom de fonction attendu")));
            };
            return Ok(i128::from(
                self.program.functions.contains_key(key)
                    || self.budget.consent.is_some()
                        && self
                            .program
                            .externals
                            .get(key)
                            .and_then(|f| crate::language::native::Binding::resolve(key, f))
                            .is_some()
                    || crate::language::api::supported(key)
                    || self.script.is_some() && crate::language::api::script_profile(key).is_some(),
            ));
        }
        let path = self.object_path(expr, parent, at)?;
        if name == "parentof" {
            return Err(Error::new(
                at.line,
                tr("Choisissez un membre de la structure retournée par parentof"),
            ));
        }
        if let Some(n) = self.integer_size(&path) {
            return match name {
                "exists" => Ok(1),
                "sizeof" => Ok(n as i128),
                _ => Err(Error::new(
                    at.line,
                    tr("Tableau local sans adresse dans le document"),
                )),
            };
        }
        if let Some((pos, width, _)) = self.string_element(&path, parent) {
            return match name {
                "exists" => Ok(1),
                "sizeof" => Ok(width as i128),
                _ => pos
                    .map(|p| i128::from(p - self.request.range.start))
                    .ok_or_else(|| {
                        Error::new(at.line, tr("Chaîne locale sans adresse dans le document"))
                    }),
            };
        }
        if name == "sizeof"
            && let Some(n) = self.string_size(&path)
        {
            return Ok(n as i128);
        }
        let local = self.local_type(&path);
        let object = self.objects.get(&path).filter(|_| local.is_none());
        if name == "exists" {
            return Ok(i128::from(local.is_some() || object.is_some()));
        }
        if let Some(obj) = object {
            return Ok(i128::from(if name == "startof" {
                obj.range.start.saturating_sub(self.request.range.start)
            } else {
                obj.range.end - obj.range.start
            }));
        }
        if name == "sizeof" {
            let ty = local.unwrap_or(path.as_str());
            if let Some((n, _)) = self.layout(ty, 0, &mut 0) {
                return Ok(i128::from(n));
            }
            return Err(Error::new(
                at.line,
                say!("Taille inconnue ou variable pour « {ty} »" => "Unknown or variable size for “{ty}”"),
            ));
        }
        Err(Error::new(
            at.line,
            say!("« {path} » n’a pas d’adresse dans le document" => "“{path}” has no address in the document"),
        ))
    }
}
