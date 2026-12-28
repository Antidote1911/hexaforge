use super::*;
use hexaforge_core::language::tr;

fn reserve(f: &Field, depth: usize, at: Place, budget: &mut Budget<'_>) -> Result<()> {
    budget.field(
        at.line,
        depth,
        &f.path,
        f.range.start.saturating_sub(at.lower),
    )?;
    budget.charge(
        at.line,
        f.type_name.len() + f.name.len() + f.label().len() + f.value.len() + f.comment.len(),
    )?;
    for child in &f.children {
        reserve(child, depth + 1, at, budget)?;
    }
    Ok(())
}

impl Engine<'_, '_> {
    pub(super) fn insert_pattern(&mut self, args: &[Value], frame: &mut Frame) -> Result<()> {
        let line = frame.at.line;
        let [expr] = args else {
            return Err(Error::new(line, tr("Un champ à insérer attendu")));
        };
        let path = self.object_path(expr, &frame.parent, frame.at)?;
        let from = Field::by_path(&frame.fields, &path).ok_or_else(|| {
            Error::new(
                line,
                tr("Choisissez un membre déjà déclaré dans cette portée"),
            )
        })?;
        if from.name.starts_with('[')
            || frame.counts.contains_key(&from.name)
            || self.local_type(&from.name).is_some()
        {
            return Err(Error::new(
                line,
                tr("Nom de champ absent ou en double à l’insertion"),
            ));
        }
        let target = if frame.parent.is_empty() {
            from.name.clone()
        } else {
            format!("{}.{}", frame.parent, from.name)
        };
        if self.objects.contains_key(&target) {
            return Err(Error::new(line, tr("Nom de champ déjà utilisé")));
        }
        reserve(from, frame.at.depth, frame.at, self.budget)?;
        let mut copy = from.clone();
        self.rebind_copy(&mut copy, &path, &target, line)?;
        self.memory
            .index(&copy, frame.at.section, self.budget, line, true)?;
        frame.counts.insert(copy.name.clone(), 1);
        frame.fields.push(copy);
        self.memory
            .reflection
            .update_count(&frame.parent, frame.fields.len());
        Ok(())
    }

    fn rebind_copy(
        &mut self,
        field: &mut Field,
        prefix: &str,
        target: &str,
        line: usize,
    ) -> Result<()> {
        let suffix = field
            .path
            .strip_prefix(prefix)
            .ok_or_else(|| Error::new(line, tr("Chemin de champ incompatible avec l’insertion")))?;
        let path = format!("{target}{suffix}");
        let source = std::mem::replace(&mut field.path, path.clone());
        self.memory
            .reflection
            .copy_style(&source, &path, self.budget, line)?;
        if let Some(n) = self.values.get(&source).copied() {
            self.values.insert(path.clone(), n);
        }
        if let Some(n) = self.memory.wide.get(&source).copied() {
            self.memory.wide.insert(path.clone(), n);
        }
        if let Some(n) = self.memory.reals.get(&source).copied() {
            self.memory.reals.insert(path.clone(), n);
        }
        if let Some(text) = self.memory.decoded.get(&source) {
            self.budget.charge(line, text.len() + path.len())?;
            self.memory.decoded.insert(path, text.clone());
        }
        self.remember(field)?;
        for child in &mut field.children {
            self.rebind_copy(child, prefix, target, line)?;
        }
        Ok(())
    }
}
