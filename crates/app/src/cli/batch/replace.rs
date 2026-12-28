use super::*;
use crate::interface::tr;
use crate::transfer::format::Format;
use hexaforge_search::{self as search, Encoding, Options, Substitutions};

#[derive(Default)]
pub(super) struct Rule {
    before: Vec<u8>,
    after: Vec<u8>,
    pub all: bool,
    ignore_case: bool,
    whole: bool,
    wildcard: bool,
}

fn bytes(value: &str, hex: bool) -> io::Result<Vec<u8>> {
    if hex {
        Format::Hex.decode(value)
    } else {
        Ok(value.as_bytes().to_vec())
    }
}

impl Rule {
    pub(super) fn new(from: &str, to: &str, hex: bool) -> io::Result<Self> {
        Self {
            before: bytes(from, hex)?,
            after: bytes(to, hex)?,
            ..Self::default()
        }
        .checked()
    }
    fn checked(self) -> io::Result<Self> {
        if self.before.is_empty() || self.before.len() > 1 << 20 || self.after.len() > 1 << 20 {
            return Err(io::Error::other(tr(
                "Motif vide ou remplacement supérieur à 1 Mio",
            )));
        }
        Ok(self)
    }
    pub(super) fn legacy(raw: &str) -> io::Result<Self> {
        let mut rule = Self {
            ignore_case: true,
            ..Self::default()
        };
        let mut pad = false;
        let mut fields = [String::new(), String::new()];
        let mut part = 0;
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            match c {
                ':' if part == 0 => part = 1,
                ':' => return Err(io::Error::other(tr("Séparateur de remplacement en trop"))),
                '\\' => match chars.next() {
                    Some('m') => rule.ignore_case = false,
                    Some('w') => rule.whole = true,
                    Some('p') => pad = true,
                    Some('a') => rule.all = true,
                    Some('*') => rule.wildcard = true,
                    Some('\'') => fields[part].push('"'),
                    Some(c @ ('\\' | ':')) => fields[part].push(c),
                    _ => {
                        return Err(io::Error::other(tr(
                            "Échappement de remplacement non reconnu",
                        )));
                    }
                },
                _ => fields[part].push(c),
            }
        }
        if part == 0 {
            return Err(io::Error::other(tr(
                "Remplacement attendu · -replace:AVANT:APRÈS",
            )));
        }
        let parse = |s: &str| match s.strip_suffix(",h") {
            Some(raw) => bytes(raw, true),
            None => bytes(s, false),
        };
        if fields[0].ends_with(",h") {
            rule.ignore_case = false;
            if rule.wildcard {
                return Err(io::Error::other(tr(
                    "Utilisez des octets exacts en hexadécimal",
                )));
            }
        }
        rule.before = parse(&fields[0])?;
        rule.after = parse(&fields[1])?;
        if pad && rule.after.len() < rule.before.len() {
            rule.after.resize(rule.before.len(), 0);
        }
        rule.checked()
    }

    fn stage(
        &self,
        doc: &Document,
        cache: &Cache,
    ) -> io::Result<Option<(std::ops::Range<u64>, Snapshot, u64)>> {
        let source = doc.snapshot();
        let range = 0..doc.len();
        let width = self.before.len();
        let hits = if !self.whole && !self.ignore_case && !self.wildcard {
            search::scan(source, range, &self.before, |_, _| true)?
        } else {
            let options = Options {
                alignment: 1,
                limit: None,
                whole_word: self.whole.then_some(Encoding::Utf8),
            };
            search::scan_by(
                source,
                range,
                width,
                options,
                |window| {
                    if self.wildcard {
                        window.iter().zip(&self.before).all(|(a, b)| {
                            *b == b'?' || a == b || self.ignore_case && a.eq_ignore_ascii_case(b)
                        })
                    } else if self.ignore_case {
                        window.eq_ignore_ascii_case(&self.before)
                    } else {
                        window == self.before
                    }
                },
                |_, _| true,
            )?
        };
        if hits.is_empty() {
            return Ok(None);
        }
        let plan = Substitutions::plan(
            &hits,
            width as u64,
            self.after.len() as u64,
            source.len(),
            false,
            |_, _| true,
        )?;
        let range = plan.range();
        let replacement =
            plan.prepare(source, self.after.clone(), cache, 32 << 20, None, |_, _| {
                true
            })?;
        doc.capabilities()
            .check_edit(range.end - range.start, replacement.len())?;
        source.check_sources()?;
        Ok(Some((range, replacement, plan.count())))
    }
}
impl Batch {
    pub(super) fn replace(&mut self, rule: Rule, out: &mut dyn Write) -> io::Result<()> {
        self.current()?;
        let mut staged = vec![];
        for (i, w) in self.docs.iter().enumerate() {
            if (rule.all || i == self.active)
                && let Some(edit) = rule.stage(&w.doc, &self.cache)?
            {
                staged.push((i, edit));
            }
        }
        let mut count = 0u128;
        for (i, (range, bytes, n)) in staged {
            self.equal = None;
            self.docs[i]
                .doc
                .replace_snapshot(range, bytes, tr("Remplacement du lot"))?;
            count += u128::from(n);
        }
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("Remplacements · {count}" => "Replacements · {count}")
        )
    }
}
