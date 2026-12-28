//! Keep presentation changes separate until the report is assembled. This also
//! lets a failed try block restore them together with the other section data.
use super::flow::Numeric;
use super::*;
use crate::language::Sections;
use hexaforge_core::language::tr;
use hexaforge_core::say;
pub(super) const PREFIX: &str = "builtin::std::core::";

#[derive(Clone, Default)]
pub(super) struct Reflection {
    fields: BTreeMap<String, Info>,
    pub attributes: BTreeMap<String, PatternAttributes>,
    changes: BTreeMap<String, Changes>,
    palette: Vec<[u8; 3]>,
    cursor: usize,
    pub index: u64,
    pub endian_version: usize,
    pub big: bool,
}

#[derive(Clone)]
struct Info {
    count: usize,
    ty: String,
    value: String,
    number: Option<i128>,
}

#[derive(Clone, Default)]
struct Changes {
    label: Option<String>,
    comment: Option<String>,
    color: Option<[u8; 3]>,
    palette: Option<[u8; 3]>,
}

impl Reflection {
    pub fn update_count(&mut self, parent: &str, count: usize) {
        if let Some(info) = self.fields.get_mut(parent) {
            info.count = count;
        }
    }

    pub fn copy_style(
        &mut self,
        old: &str,
        new: &str,
        budget: &mut Budget<'_>,
        line: usize,
    ) -> Result<()> {
        if let Some(attrs) = self.attributes.get(old) {
            budget.charge(line, new.len() + 64)?;
            self.attributes.insert(new.into(), attrs.clone());
        }
        if let Some(changes) = self.changes.get(old) {
            budget.charge(
                line,
                new.len()
                    + 192
                    + changes.label.as_ref().map_or(0, String::len)
                    + changes.comment.as_ref().map_or(0, String::len),
            )?;
            self.changes.insert(new.into(), changes.clone());
        }
        Ok(())
    }

    pub fn record(&mut self, field: &Field, budget: &mut Budget<'_>, line: usize) -> Result<()> {
        budget.charge(
            line,
            field.path.len() + field.type_name.len() + field.value.len() + 160,
        )?;
        self.fields.insert(
            field.path.clone(),
            Info {
                count: field.children.len(),
                ty: field.type_name.clone(),
                value: field.value.clone(),
                number: field.integer,
            },
        );
        Ok(())
    }

    pub fn allocate_color(
        &mut self,
        path: &str,
        budget: &mut Budget<'_>,
        line: usize,
    ) -> Result<()> {
        if let Some(&color) = self.palette.get(self.cursor) {
            budget.charge(line, path.len() + 160)?;
            self.changes.entry(path.into()).or_default().palette = Some(color);
            self.cursor = (self.cursor + 1) % self.palette.len();
        }
        Ok(())
    }

    fn apply(&mut self, field: &mut Field) {
        if let Some(mut updates) = self.changes.remove(&field.path) {
            if let Some(comment) = updates.comment.take() {
                field.comment = comment;
            }
            if let Some(label) = updates.label.take() {
                field
                    .presentation
                    .get_or_insert_with(Default::default)
                    .label = Some(label);
            }
            let explicit = field.presentation.as_ref().and_then(|p| p.background);
            if let Some(color) = updates.color.or(explicit).or(updates.palette) {
                field.color = color;
                field
                    .presentation
                    .get_or_insert_with(Default::default)
                    .background = Some(color);
            }
        }
        for f in &mut field.children {
            self.apply(f);
        }
    }

    pub fn finish(&mut self, root: &mut Field, sections: &mut Sections) {
        if self.changes.is_empty() {
            return;
        }
        self.apply(root);
        for section in sections.computed.values_mut() {
            for field in &mut section.fields {
                self.apply(field);
            }
        }
    }
}

fn color(v: u64, line: usize) -> Result<[u8; 3]> {
    let n = u32::try_from(v)
        .map_err(|_| Error::new(line, tr("Couleur hors de la plage de 32 bits")))?;
    let [red, green, blue, _] = n.to_le_bytes();
    Ok([red, green, blue])
}

impl Engine<'_, '_> {
    fn reflected_path(&mut self, value: &Value, parent: &str, at: Place) -> Result<String> {
        let path = self.object_path(value, parent, at)?;
        if !self.memory.reflection.fields.contains_key(&path) {
            return Err(Error::new(
                at.line,
                say!("Champ non disponible « {path} »" => "Field unavailable “{path}”"),
            ));
        }
        Ok(path)
    }

    pub(super) fn core_text(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<String> {
        let line = at.line;
        let s = match (&name[PREFIX.len()..], args) {
            ("formatted_value", [field]) => {
                let path = self.reflected_path(field, parent, at)?;
                self.memory.reflection.fields[&path].value.as_str()
            }
            ("get_attribute_argument", [field, attr, index]) => {
                let path = self.reflected_path(field, parent, at)?;
                let key = self.pattern_string(attr, parent, at)?;
                let i = self.value(index, parent, at)?;
                match self
                    .memory
                    .reflection
                    .attributes
                    .get(&path)
                    .and_then(|m| m.get(&key))
                {
                    None => "",
                    Some(Some(s)) if i == 0 => s.as_str(),
                    _ => {
                        return Err(Error::data(
                            line,
                            tr("Indice d’argument d’attribut hors limites"),
                        ));
                    }
                }
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
                ));
            }
        };
        self.budget.charge(line, s.len() + 32)?;
        Ok(s.to_owned())
    }

    pub(super) fn core_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Numeric> {
        let op = &name[PREFIX.len()..];
        let line = at.line;
        let invalid = || {
            Error::new(
                line,
                say!("Fonction ou arguments non pris en charge « {name} »" => "Unsupported function or arguments “{name}”"),
            )
        };
        let n = match (op, args) {
            ("array_index", []) => i128::from(self.memory.reflection.index),
            ("get_endian", []) => {
                if at.big {
                    1
                } else {
                    2
                }
            }
            ("set_endian", [order]) => {
                self.memory.reflection.big = match self.value(order, parent, at)? {
                    0 => cfg!(target_endian = "big"),
                    1 => true,
                    2 => false,
                    _ => return Err(invalid()),
                };
                self.memory.reflection.endian_version += 1;
                self.bits.endian();
                0
            }
            ("has_attribute", [field, attr]) => {
                let path = self.reflected_path(field, parent, at)?;
                let key = self.pattern_string(attr, parent, at)?;
                self.memory
                    .reflection
                    .attributes
                    .get(&path)
                    .is_some_and(|m| m.contains_key(&key))
                    .into()
            }
            ("member_count" | "is_valid_enum", [field]) => {
                let path = self.reflected_path(field, parent, at)?;
                let info = &self.memory.reflection.fields[&path];
                if op == "member_count" {
                    info.count as i128
                } else {
                    let ty = self.resolve(&info.ty, line)?;
                    matches!((self.program.types.get(ty),info.number),(Some(Definition::Enum{names,..}),Some(n)) if names.contains_key(&n)).into()
                }
            }
            ("has_member", [field, member]) => {
                let path = self.reflected_path(field, parent, at)?;
                let key = self.pattern_string(member, parent, at)?;
                let direct = if key.starts_with('[')
                    && key.ends_with(']')
                    && key[1..key.len() - 1].parse::<u64>().is_ok()
                {
                    format!("{path}{key}")
                } else if key.is_empty() || key.contains(['.', '[', ']']) {
                    return Ok(Numeric::Int(0));
                } else {
                    format!("{path}.{key}")
                };
                self.memory.reflection.fields.contains_key(&direct).into()
            }
            ("set_display_name" | "set_pattern_comment" | "set_pattern_color", [field, value]) => {
                let path = self.reflected_path(field, parent, at)?;
                self.budget.charge(line, path.len() + 192)?;
                if op == "set_pattern_color" {
                    let rgb = color(self.value(value, parent, at)?, line)?;
                    self.memory
                        .reflection
                        .changes
                        .entry(path)
                        .or_default()
                        .color = Some(rgb);
                } else {
                    let s = self.pattern_string(value, parent, at)?;
                    self.budget.charge(line, s.len())?;
                    let update = self.memory.reflection.changes.entry(path).or_default();
                    if op == "set_display_name" {
                        update.label = Some(s);
                    } else {
                        update.comment = Some(s);
                    }
                }
                0
            }
            ("set_pattern_palette_colors", [_, ..]) => {
                let mut palette = Vec::new();
                for item in self.pattern_values(args, parent, at)? {
                    let crate::language::EnvValue::Integer(n) = item else {
                        return Err(invalid());
                    };
                    palette.push(color(u64::try_from(n).map_err(|_| invalid())?, line)?);
                }
                if palette.is_empty() {
                    return Err(invalid());
                }
                self.memory.reflection.palette = palette;
                self.memory.reflection.cursor = 0;
                0
            }
            ("reset_pattern_palette", []) => {
                self.memory.reflection.cursor = 0;
                0
            }
            ("execute_function", [f, rest @ ..]) => {
                let target = self.pattern_string(f, parent, at)?;
                // Only functions defined by this parsed model are eligible.
                if !self.program.functions.contains_key(&target) {
                    return Err(Error::new(
                        line,
                        say!("Fonction de modèle inconnue « {target} »" => "Unknown template function “{target}”"),
                    ));
                }
                return self.call(&target, rest, parent, at);
            }
            _ => return Err(invalid()),
        };
        Ok(Numeric::Int(n))
    }
}
