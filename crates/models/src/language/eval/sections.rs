mod decompress;
use super::*;
use crate::language::{Section, Sections, VirtualFile};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::ops::Range;

const LIMIT: u64 = 8 << 20;
const COPY_BUDGET: u64 = 64 << 20;

#[derive(Default, Clone)]
pub(super) struct Memory {
    pub(super) files: files::Handles,
    pub(super) reflection: reflection::Reflection,
    pub output: Sections,
    next: u64,
    copied: u64,
    spans: BTreeMap<String, (u64, Range<u64>)>,
    pub(super) decoded: BTreeMap<String, String>,
    // Keep the high half of u128 separate from the signed expression engine.
    pub(super) wide: BTreeMap<String, u128>,
    pub(super) reals: BTreeMap<String, f64>,
}

fn invalid(line: usize) -> Error {
    Error::new(line, tr("Section calculée inconnue ou supprimée"))
}

impl Memory {
    pub(super) fn restore(&mut self, mut previous: Self) {
        previous.copied = self.copied;
        *self = previous;
    }
    pub(super) fn index(
        &mut self,
        field: &Field,
        id: u64,
        budget: &mut Budget<'_>,
        line: usize,
        reflect: bool,
    ) -> Result<()> {
        if self
            .spans
            .get(&field.path)
            .is_some_and(|(section, range)| *section == id && range == &field.range)
        {
            return Ok(());
        }
        if reflect {
            self.reflection.record(field, budget, line)?;
        }
        budget.charge(line, field.path.len() + 96)?;
        self.spans
            .insert(field.path.clone(), (id, field.range.clone()));
        for child in &field.children {
            self.index(child, id, budget, line, reflect)?;
        }
        Ok(())
    }

    fn get(&self, id: u64, line: usize) -> Result<&Section> {
        self.output.computed.get(&id).ok_or_else(|| invalid(line))
    }

    pub(super) fn slice(&self, id: u64, range: Range<u64>, line: usize) -> Result<Vec<u8>> {
        let data = &self.get(id, line)?.data;
        if range.start > range.end || range.end > data.len() as u64 {
            return Err(Error::data(line, tr("Lecture hors de la section")));
        }
        Ok(data[range.start as usize..range.end as usize].to_vec())
    }

    pub(super) fn add_field(&mut self, id: u64, field: Field, line: usize) -> Result<()> {
        self.output
            .computed
            .get_mut(&id)
            .ok_or_else(|| invalid(line))?
            .fields
            .push(field);
        Ok(())
    }

    pub(super) fn reserve_copy(&mut self, n: u64, line: usize) -> Result<()> {
        self.copied = self.copied.saturating_add(n);
        if n > LIMIT || self.copied > COPY_BUDGET {
            return Err(Error::new(
                line,
                tr("Copies limitées à 8 Mio par bloc et 64 Mio par analyse"),
            ));
        }
        Ok(())
    }

    fn writable(&mut self, id: u64, line: usize) -> Result<&mut Section> {
        if id == 0 {
            return Err(Error::new(
                line,
                tr("La section principale est en lecture seule"),
            ));
        }
        let section = self
            .output
            .computed
            .get_mut(&id)
            .ok_or_else(|| invalid(line))?;
        if !section.fields.is_empty() || self.output.files.values().any(|f| f.section == id) {
            return Err(Error::new(
                line,
                tr("Terminez les copies avant de placer des champs dans la section"),
            ));
        }
        Ok(section)
    }

    fn resize(&mut self, id: u64, size: u64, line: usize, budget: &mut Budget<'_>) -> Result<()> {
        if size > LIMIT {
            return Err(Error::new(line, tr("Section limitée à 8 Mio")));
        }
        let data = &mut self.writable(id, line)?.data;
        budget.charge(line, (size as usize).saturating_sub(data.len()))?;
        data.resize(size as usize, 0);
        Ok(())
    }

    fn write(
        &mut self,
        id: u64,
        offset: u64,
        bytes: &[u8],
        line: usize,
        budget: &mut Budget<'_>,
    ) -> Result<()> {
        let end = offset
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| Error::new(line, tr("Position hors limites")))?;
        let size = self.writable(id, line)?.data.len() as u64;
        if end > size {
            self.resize(id, end, line, budget)?;
        }
        self.writable(id, line)?.data[offset as usize..end as usize].copy_from_slice(bytes);
        Ok(())
    }

    pub(super) fn validate_path(&self, path: &str, line: usize) -> Result<()> {
        if self.output.files.len() >= 512 || !crate::language::valid_virtual_name(path) {
            return Err(Error::new(
                line,
                tr("Chemin virtuel non valide ou limite de fichiers atteinte"),
            ));
        }
        let entries = &self.output.files;
        let prefix = format!("{path}/");
        if self.files.directory(path)
            || entries.contains_key(path)
            || path
                .match_indices('/')
                .any(|(i, _)| entries.contains_key(&path[..i]))
            || entries
                .range(prefix.clone()..)
                .next()
                .is_some_and(|(key, _)| key.starts_with(&prefix))
        {
            return Err(Error::new(line, tr("Chemin virtuel déjà occupé")));
        }
        Ok(())
    }
}

impl Engine<'_, '_> {
    pub(super) fn base(&self, at: Place) -> u64 {
        if at.section == 0 {
            self.request.range.start
        } else {
            0
        }
    }

    pub(super) fn section_place(&self, id: u64, at: Place) -> Result<Place> {
        if id == 0 {
            Ok(Place {
                section: 0,
                lower: self.request.range.start,
                upper: self.request.range.end,
                ..at
            })
        } else {
            let size = self.memory.get(id, at.line)?.data.len() as u64;
            Ok(Place {
                section: id,
                pos: 0,
                lower: 0,
                upper: size,
                ..at
            })
        }
    }

    pub(super) fn span(
        &mut self,
        arg: &Value,
        parent: &str,
        at: Place,
    ) -> Result<(u64, Range<u64>)> {
        let path = match arg {
            Value::Name(name) => name.clone(),
            Value::Indexed(name, indices) => {
                let mut path = name.clone();
                for (index, suffix) in indices {
                    let i = self.value(index, parent, at)?;
                    path.push_str(&format!("[{i}]{suffix}"));
                }
                path
            }
            _ => return Err(Error::new(at.line, tr("Référence de champ attendue"))),
        };
        let scoped = (!parent.is_empty()).then(|| format!("{parent}.{path}"));
        scoped
            .as_ref()
            .and_then(|p| self.memory.spans.get(p))
            .or_else(|| self.memory.spans.get(&path))
            .cloned()
            .ok_or_else(|| {
                Error::new(
                    at.line,
                    say!("Champ non disponible « {path} »" => "Field unavailable “{path}”"),
                )
            })
    }

    pub(super) fn span_bytes(
        &mut self,
        id: u64,
        range: Range<u64>,
        line: usize,
    ) -> Result<Vec<u8>> {
        self.memory.reserve_copy(range.end - range.start, line)?;
        if id == 0 {
            self.source
                .slice(range)
                .map_err(|e| Error::new(line, e.to_string()))
        } else {
            self.memory.slice(id, range, line)
        }
    }

    pub(super) fn section_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let line = at.line;
        if at.section != 0 && name != "builtin::std::mem::get_section_size" {
            return Err(Error::new(
                line,
                tr("Opération de section indisponible pendant sa lecture"),
            ));
        }
        if let Some(codec) = name
            .strip_prefix("builtin::hex::dec::")
            .and_then(|n| n.strip_suffix("_decompress"))
        {
            return self.decompress(codec, args, parent, at);
        }
        match (name, args) {
            ("builtin::std::mem::create_section", [Value::Text(label)]) => {
                if self.memory.next >= 128
                    || label.trim().is_empty()
                    || label.len() > 256
                    || label.chars().any(char::is_control)
                {
                    return Err(Error::new(
                        line,
                        tr("Nom de section non valide ou limite de 128 sections atteinte"),
                    ));
                }
                self.budget.charge(line, 256 + label.len())?;
                self.memory.next += 1;
                let id = self.memory.next;
                self.memory.output.computed.insert(
                    id,
                    Section {
                        name: label.clone(),
                        data: vec![],
                        fields: vec![],
                    },
                );
                return Ok(i128::from(id));
            }
            ("builtin::std::mem::get_section_size", [section]) => {
                let id = self.value(section, parent, at)?;
                let place = self.section_place(id, at)?;
                return Ok(i128::from(place.upper - place.lower));
            }
            ("builtin::std::mem::set_section_size", [section, size]) => {
                let id = self.value(section, parent, at)?;
                let size = self.value(size, parent, at)?;
                self.memory.resize(id, size, line, self.budget)?;
            }
            ("builtin::std::mem::delete_section", [section]) => {
                let id = self.value(section, parent, at)?;
                self.memory.writable(id, line)?;
                self.memory.output.computed.remove(&id);
            }
            ("builtin::std::mem::copy_to_section", [from, start, to, offset, len]) => {
                let from = self.value(from, parent, at)?;
                let start = self.value(start, parent, at)?;
                let id = self.value(to, parent, at)?;
                let offset = self.value(offset, parent, at)?;
                let n = self.value(len, parent, at)?;
                self.memory.reserve_copy(n, line)?;
                let mut loc = self.section_place(from, at)?;
                loc.pos = loc
                    .lower
                    .checked_add(start)
                    .ok_or_else(|| Error::new(line, tr("Adresse de section hors limites")))?;
                let data = self.bytes(loc, n)?;
                self.memory.write(id, offset, &data, line, self.budget)?;
            }
            ("builtin::std::mem::copy_value_to_section", [arg, to, offset]) => {
                let id = self.value(to, parent, at)?;
                let offset = self.value(offset, parent, at)?;
                let bytes = self.pattern_data(arg, parent, at)?;
                self.memory.write(id, offset, &bytes, line, self.budget)?;
            }
            ("builtin::hex::core::add_virtual_file", [Value::Text(path), arg]) => {
                self.memory.validate_path(path, line)?;
                let (section, range) = self.span(arg, parent, at)?;
                let n = range.end - range.start;
                if n > LIMIT {
                    return Err(Error::new(line, tr("Fichier virtuel limité à 8 Mio")));
                }
                self.budget.charge(line, n as usize + path.len() + 128)?;
                let data = self.span_bytes(section, range.clone(), line)?;
                self.memory.output.files.insert(
                    path.clone(),
                    VirtualFile {
                        has_origin: true,
                        section,
                        range,
                        data,
                    },
                );
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Fonction ou arguments non pris en charge « {name} »" => "Unsupported function or arguments “{name}”"),
                ));
            }
        }
        Ok(0)
    }
}
