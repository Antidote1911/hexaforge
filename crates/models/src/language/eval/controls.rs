use super::*;
use crate::Control;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl Field {
    fn protect(&mut self) {
        self.read_only = true;
        self.kind = None;
        for child in &mut self.children {
            child.protect();
        }
    }

    fn remove_hidden(&mut self, paths: &mut std::collections::BTreeSet<String>) {
        self.children.retain_mut(|f| {
            if f.hidden {
                paths.insert(std::mem::take(&mut f.path));
                return false;
            }
            f.remove_hidden(paths);
            true
        });
        self.scattered = self.children.iter().any(|f| {
            f.scattered || f.range.start < self.range.start || f.range.end > self.range.end
        });
    }

    fn set_color(&mut self, style: &Attributes, line: usize) -> Result<()> {
        let n = self.children.len();
        if !matches!(n, 3 | 4)
            || self.range.end - self.range.start != n as u64
            || style.read.as_ref().is_some_and(|map| map.len() != n)
            || (style.write.is_some() && style.write != style.read)
        {
            return Err(Error::new(
                line,
                tr(
                    "Couleur attendue sur 3 ou 4 octets avec le même ordre de lecture et d’écriture",
                ),
            ));
        }
        let mut offsets = [0; 4];
        let mut rgba = [255; 4];
        let mut locked = style.read.is_some() && style.write.is_none();
        for i in 0..n {
            let channel = if let Some(map) = &style.read {
                self.children
                    .iter()
                    .find(|f| f.name == map[i])
                    .ok_or_else(|| {
                        Error::new(
                            line,
                            say!("Composante inconnue « {} »" => "Unknown component “{}”", map[i]),
                        )
                    })?
            } else {
                &self.children[i]
            };
            if channel.range.end - channel.range.start != 1
                || channel.bit_range.is_some()
                || channel.integer.is_none()
                || !self.range.contains(&channel.range.start)
            {
                return Err(Error::new(
                    line,
                    tr("Chaque composante de couleur doit occuper un octet entier"),
                ));
            }
            let offset = (channel.range.start - self.range.start) as u8;
            if offsets[..i].contains(&offset) {
                return Err(Error::new(line, tr("Composantes de couleur superposées")));
            }
            offsets[i] = offset;
            rgba[i] = channel.integer.unwrap() as u8;
            locked |= channel.read_only;
        }
        self.value = "#".to_owned();
        for v in &rgba[..n] {
            self.value.push_str(&format!("{v:02X}"));
        }
        self.color.copy_from_slice(&rgba[..3]);
        self.control = Some(Control::Color { rgba, offsets });
        if locked {
            self.protect();
        }
        Ok(())
    }
}

impl Engine<'_, '_> {
    pub(super) fn visible(mut self, mut root: Field) -> (Field, Box<super::super::Variables>) {
        self.memory
            .reflection
            .finish(&mut root, &mut self.memory.output);
        let mut hidden = std::collections::BTreeSet::new();
        root.remove_hidden(&mut hidden);
        if !hidden.is_empty() {
            self.recorded.retain(|local| {
                !local
                    .path
                    .match_indices(['.', '['])
                    .any(|(i, _)| hidden.contains(&local.path[..i]))
            });
        }
        (
            root,
            Box::new(super::super::Variables {
                locals: self.recorded,
                sections: self.memory.output,
                output: self.output,
                ..Default::default()
            }),
        )
    }

    pub(super) fn style(&self, d: &Declaration) -> Result<Attributes> {
        let mut style = if d.pointer.is_some() {
            Attributes::default()
        } else {
            d.attrs.clone()
        };
        let mut ty = &d.ty;
        // Placement and stride inference can query attributes before the type is resolved.
        for _ in 0..=self.budget.limits.depth.min(32) {
            if let Some(parent) = self.program.styles.get(ty) {
                style.inherit(parent);
            }
            match self.program.types.get(ty) {
                Some(Definition::Alias(target)) => ty = target,
                _ => {
                    if self.request.language == Language::Template {
                        self.display.apply(&mut style, ty);
                    }
                    return Ok(style);
                }
            }
        }
        Err(Error::new(
            d.line,
            tr("Cycle ou profondeur excessive dans les alias"),
        ))
    }

    pub(super) fn decorate(
        &mut self,
        f: &mut Field,
        ty: &str,
        style: &Attributes,
        at: Place,
    ) -> Result<()> {
        let line = at.line;
        self.present(f, style, at)?;
        if self.request.language == Language::Template
            && style.warn != Some(false)
            && f.range.is_empty()
            && f.children.is_empty()
            && matches!(self.program.types.get(ty), Some(Definition::Group { .. }))
        {
            f.diagnostic = Some(tr("Structure ou union vide").into());
        }
        let width = f.range.end - f.range.start;
        let one_bit = f.bit_range.as_ref().is_some_and(|b| b.end - b.start == 1);
        let edit = style
            .edit
            .or((one_bit && !self.bits.checks_disabled).then_some(Edit::Check));
        if (style.read.is_some() || style.write.is_some())
            && !matches!(edit, Some(Edit::Color | Edit::None))
        {
            return Err(Error::new(
                line,
                tr("Les conversions de couleur nécessitent edit=color"),
            ));
        }
        match edit {
            Some(Edit::None) => f.protect(),
            Some(Edit::Check) => {
                let value = f
                    .integer
                    .filter(|_| f.bit_range.is_none() || one_bit)
                    .ok_or_else(|| {
                        Error::new(line, tr("Une case attend un entier ou un seul bit"))
                    })?;
                f.control = Some(Control::Check(value != 0));
                f.kind = None;
            }
            Some(Edit::Color) => f.set_color(style, line)?,
            Some(Edit::Flags) => {
                let Some(Definition::Enum { names, .. }) = self.program.types.get(ty) else {
                    return Err(Error::new(line, tr("edit=flags attend une énumération")));
                };
                if names.is_empty() || names.len() > 128 {
                    return Err(Error::new(
                        line,
                        tr("Une énumération de drapeaux doit contenir 1 à 128 entrées"),
                    ));
                }
                let bit_width = f
                    .bit_range
                    .as_ref()
                    .map_or(width * 8, |b| (b.end - b.start) as u64);
                let mask = u64::MAX >> (64 - bit_width);
                let value = f.integer.unwrap() as u64 & mask;
                f.value = self.flag_text(names, value, mask, line)?;
                f.control = Some(Control::Flags {
                    value,
                    names: names.clone(),
                });
            }
            None => (),
        }
        Ok(())
    }
}

impl Engine<'_, '_> {
    pub(super) fn flag_text(
        &mut self,
        names: &BTreeMap<i128, String>,
        value: u64,
        mask: u64,
        line: usize,
    ) -> Result<String> {
        let mut labels = Vec::new();
        let mut rest = value;
        for (&n, label) in names.iter() {
            let bits = u64::try_from(n)
                .ok()
                .filter(|v| *v <= mask)
                .ok_or_else(|| {
                    Error::new(line, tr("Drapeau hors de la largeur de l’énumération"))
                })?;
            if (bits == 0 && value == 0) || (bits != 0 && value & bits == bits) {
                labels.push(label.as_str());
                rest &= !bits;
            }
        }
        let cost = labels.iter().map(|s| s.len() + 3).sum::<usize>();
        if cost > self.budget.limits.value_bytes.min(65536) {
            return Err(Error::new(line, tr("Liste de drapeaux trop longue")));
        }
        self.budget.charge(line, cost + 32)?;
        let mut text = labels.join(" | ");
        if rest != 0 || text.is_empty() {
            if !text.is_empty() {
                text.push_str(" | ");
            }
            text.push_str(&format!("0x{rest:X}"));
        }

        Ok(text)
    }
}
