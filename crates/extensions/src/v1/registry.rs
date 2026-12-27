use super::*;
use std::collections::BTreeSet;

#[derive(Clone)]
pub struct Entry {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    /// Hint shown by the host. None hides the argument editor.
    pub argument: Option<&'static str>,
    pub feature: Feature,
}

pub struct Module {
    pub id: &'static str,
    pub api: Version,
    pub entries: Vec<Entry>,
}

#[derive(Default)]
pub struct Registry {
    modules: Vec<Module>,
}

fn invalid(text: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text)
}
fn identifier(s: &str) -> bool {
    (1..=96).contains(&s.len())
        && s.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_lowercase())
                && part
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
}

impl Registry {
    /// Registration is atomic. A new host accepts older minor versions in its major line.
    pub fn register(&mut self, module: Module) -> io::Result<()> {
        if module.api.major != API.major || module.api.minor > API.minor {
            return Err(invalid("Version d’interface incompatible"));
        }
        if !identifier(module.id)
            || self.modules.iter().any(|m| m.id == module.id)
            || module.entries.is_empty()
            || self.entries().count() + module.entries.len() > 1024
        {
            return Err(invalid("Module vide, en double ou incorrect"));
        }
        let mut ids: BTreeSet<_> = self.entries().map(|item| item.id).collect();
        for entry in &module.entries {
            if !identifier(entry.id)
                || !ids.insert(entry.id)
                || entry.label.trim().is_empty()
                || entry.label.len() > 128
                || entry.description.len() > 1024
                || entry.argument.is_some_and(|s| {
                    s.trim().is_empty() || s.len() > 128 || s.chars().any(char::is_control)
                })
                || entry
                    .label
                    .chars()
                    .chain(entry.description.chars())
                    .any(char::is_control)
            {
                return Err(invalid("Commande en double ou description incorrecte"));
            }
            if let Feature::Inspector(handler) = &entry.feature
                && !(1..=MAX_INPUT).contains(&handler.width())
            {
                return Err(invalid("Largeur d’inspection incorrecte"));
            }
        }
        self.modules.push(module);
        Ok(())
    }

    pub fn modules(&self) -> &[Module] {
        &self.modules
    }
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.modules.iter().flat_map(|m| m.entries.iter())
    }
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.entries().find(|e| e.id == id)
    }
}

impl Entry {
    /// Execute on a worker. Source bytes are read in bounded blocks, never on a UI thread.
    pub fn run(&self, mut input: Input<'_>, direction: Direction) -> io::Result<Output> {
        let n = input.bytes.len();
        if n > MAX_INPUT
            || self.argument.is_none() && !input.argument.is_empty()
            || input.argument.len() > MAX_ARGUMENT
            || input.offset.checked_add(n as u64).is_none()
        {
            return Err(invalid("Entrée de module hors limites"));
        }
        if direction == Direction::Decode && !matches!(self.feature, Feature::Format(_)) {
            return Err(invalid("Décodage réservé aux formats"));
        }
        input.checkpoint(0, n as u64)?;
        let result = match &self.feature {
            Feature::Source(provider) => {
                let source = provider.open(input.argument)?;
                let size = source.size();
                if size > MAX_OUTPUT as u64 {
                    return Err(invalid("Source supérieure à 8 Mio"));
                }
                let mut bytes = vec![0; size as usize];
                let mut offset = 0;
                for chunk in bytes.chunks_mut(65536) {
                    input.checkpoint(offset, size)?;
                    source.read_at(offset, chunk)?;
                    offset += chunk.len() as u64;
                }
                Output::Bytes(bytes)
            }
            Feature::Inspector(i) => {
                if n > i.width() {
                    return Err(invalid("Plage d’inspection trop large"));
                }
                Output::Readings(i.inspect(&mut input)?)
            }
            Feature::Command(c) => Output::Effect(c.execute(&mut input)?),
            Feature::View(v) => Output::Table(v.build(&mut input)?),
            Feature::Renderer(r) => Output::Image(r.render(&mut input)?),
            Feature::Calculation(c) => Output::Measurement(c.compute(&mut input)?),
            Feature::Format(f) => match direction {
                Direction::Encode => Output::Text(f.encode(&mut input)?),
                Direction::Decode => Output::Bytes(f.decode(&mut input)?),
            },
        };
        result.validate(n)?;
        input.checkpoint(1, 1)?;
        Ok(result)
    }
}

impl Output {
    fn validate(&self, n: usize) -> io::Result<()> {
        let range = |r: &Range<usize>| r.start < r.end && r.end <= n;
        let mut remaining = MAX_OUTPUT;
        let mut text = |s: &str| {
            if s.len() > 65536 || s.len() > remaining {
                return false;
            }
            remaining -= s.len();
            true
        };
        let ok = match self {
            Self::Bytes(b) => b.len() <= MAX_OUTPUT,
            Self::Text(s) => s.len() <= MAX_OUTPUT,
            Self::Effect(Effect::Select(r)) => range(r),
            Self::Effect(Effect::Message(s)) => text(s),
            Self::Measurement(m) => text(&m.value) && text(&m.unit),
            Self::Readings(rows) => {
                rows.len() <= 1024
                    && rows
                        .iter()
                        .all(|r| range(&r.range) && text(&r.label) && text(&r.value))
            }
            Self::Table(t) => {
                let cols = t.columns.len();
                (1..=32).contains(&cols)
                    && t.rows.len() <= 4096
                    && t.columns.iter().all(|c| text(c))
                    && t.rows
                        .iter()
                        .all(|row| row.len() == cols && row.iter().all(|c| text(c)))
            }
            Self::Image(i) => {
                (1..=4096).contains(&i.width)
                    && (1..=4096).contains(&i.height)
                    && i.rgba.len() <= MAX_OUTPUT
                    && i.rgba.len() == i.width * i.height * 4
            }
        };
        if !ok {
            return Err(invalid("Résultat de module invalide ou trop volumineux"));
        }
        Ok(())
    }
}
