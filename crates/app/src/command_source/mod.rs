//! User-configured providers are never restored from a project or a profile.
//! Loading creates a bounded local copy. Only a separate, reviewed submission
//! can write it back. A successful readback is required for a checkpoint.
mod process;
#[cfg(test)]
mod tests;
mod ui;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, job::Job, programs::command::hidden, timeline::TabId};
use hexaforge_core::{Access, Document, Snapshot};
use process::Call;
use std::{io, sync::Arc};

const LIMIT: u64 = 64 << 20;
const BLOCK: u64 = 1 << 20;
const LABELS: [&str; 5] = [
    "Taille",
    "Lecture",
    "Écriture",
    "Redimensionnement",
    "Sauvegarde",
];
type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

#[derive(Default)]
struct Draft {
    name: String,
    program: String,
    commands: [String; 5],
}

#[derive(Debug)]
pub(crate) struct Plan {
    name: String,
    size: Call,
    read: Call,
    write: Option<Call>,
    resize: Option<Call>,
    save: Option<Call>,
}

impl Draft {
    fn prepare(&self) -> io::Result<Plan> {
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 80 || self.name.chars().any(hidden) {
            return Err(io::Error::other(tr(
                "Nom de source requis, 80 caractères au maximum",
            )));
        }
        let parse = |i: usize, addr, sz| {
            if self.commands[i].trim().is_empty() {
                return Err(io::Error::other(say!(
                    "{} · commande requise" => "{} · command required",
                    tr(LABELS[i])
                )));
            }
            let line = format!("{} {}", self.program, self.commands[i]);
            Call::parse(&line, addr, sz)
                .map_err(|e| io::Error::other(format!("{} · {e}", tr(LABELS[i]))))
        };
        let optional = |i: usize, addr, sz| {
            (!self.commands[i].trim().is_empty())
                .then(|| parse(i, addr, sz))
                .transpose()
        };
        let size = parse(0, false, false)?;
        let read = parse(1, true, true)?;
        let write = optional(2, true, true)?;
        let resize = optional(3, false, true)?;
        let save = optional(4, false, false)?;
        if write.is_none() && (resize.is_some() || save.is_some()) {
            return Err(io::Error::other(tr(
                "Précisez la commande d’écriture avant le redimensionnement ou la sauvegarde.",
            )));
        }
        Ok(Plan {
            name: name.into(),
            size,
            read,
            write,
            resize,
            save,
        })
    }
}

fn parse_size(data: &[u8]) -> io::Result<u64> {
    let s = std::str::from_utf8(data).unwrap_or_default().trim_ascii();
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return Err(io::Error::other(tr(
            "La commande de taille doit renvoyer un entier décimal.",
        )));
    }
    s.parse::<u64>()
        .ok()
        .filter(|n| *n <= LIMIT)
        .ok_or_else(|| io::Error::other(tr("Source limitée à 64 Mio")))
}

impl Plan {
    fn access(&self) -> Access {
        if self.write.is_none() {
            Access::ReadOnly
        } else if self.resize.is_none() {
            Access::FixedSize
        } else {
            Access::Resizable
        }
    }

    fn calls(&self) -> [Option<&Call>; 5] {
        [
            Some(&self.size),
            Some(&self.read),
            self.write.as_ref(),
            self.resize.as_ref(),
            self.save.as_ref(),
        ]
    }

    fn length(&self, active: &mut dyn FnMut() -> bool) -> io::Result<u64> {
        parse_size(&self.size.run(0, 0, vec![], 64, active)?)
    }

    // Every response is exact, including the final partial block.
    fn inspect(
        &self,
        expected: Option<&Snapshot>,
        mut consume: impl FnMut(&[u8]),
        progress: &mut Progress<'_>,
    ) -> io::Result<()> {
        let stale = || {
            io::Error::other(tr(
                "La source externe ne correspond plus à la version attendue. Ouvrez-la dans un nouvel onglet.",
            ))
        };
        let len = self.length(&mut || progress(0, 1))?;
        if expected.is_some_and(|s| s.len() != len) {
            return Err(stale());
        }
        let mut start = 0;
        while start < len {
            let count = (len - start).min(BLOCK);
            let block = self
                .read
                .run(start, count, vec![], count as usize, &mut || {
                    progress(start, len)
                })?;
            if block.len() != count as usize {
                return Err(io::Error::other(say!(
                    "Lecture incomplète à {start} · {} / {count} octets" => "Incomplete read at {start} · {} / {count} bytes",
                    block.len()
                )));
            }
            if let Some(original) = expected
                && original.slice(start..start + count)? != block
            {
                return Err(stale());
            }
            consume(&block);
            start += count;
        }
        if self.length(&mut || progress(1, 1))? != len {
            return Err(stale());
        }
        Ok(())
    }

    fn load(&self, progress: &mut Progress<'_>) -> io::Result<Document> {
        let mut data = Vec::new();
        self.inspect(None, |block| data.extend_from_slice(block), progress)?;
        Ok(Document::from_bytes(data, self.access()))
    }

    fn publish(
        &self,
        old: &Snapshot,
        new: &Snapshot,
        progress: &mut Progress<'_>,
    ) -> io::Result<()> {
        let write = self
            .write
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Source en lecture seule")))?;
        let size = new.len();
        if size > LIMIT {
            return Err(io::Error::other(tr("Source limitée à 64 Mio")));
        }
        self.access().capabilities().check_edit(old.len(), size)?;
        for cmd in self.calls().into_iter().flatten() {
            cmd.check()?;
        }
        old.check_sources()?;
        new.check_sources()?;
        self.inspect(Some(old), |_| {}, &mut |n, d| {
            progress(30 * n / d.max(1), 100)
        })?;
        let mut submit = || -> io::Result<()> {
            let resize = |active: &mut dyn FnMut() -> bool| -> io::Result<()> {
                self.resize
                    .as_ref()
                    .ok_or_else(|| io::Error::other(tr("Commande de redimensionnement absente")))?
                    .run(0, size, vec![], 0, active)?;
                Ok(())
            };
            if size > old.len() {
                resize(&mut || progress(30, 100))?;
            }
            let mut start = 0;
            while start < size {
                let end = (start + BLOCK).min(size);
                let before = old.slice(start.min(old.len())..end.min(old.len()))?;
                let after = new.slice(start..end)?;
                if let Some(range) = changed(&before, &after) {
                    let bytes = after[range.clone()].to_vec();
                    write.run(
                        start + range.start as u64,
                        bytes.len() as u64,
                        bytes,
                        0,
                        &mut || progress(30 + 38 * start / size, 100),
                    )?;
                }
                start = end;
            }
            if size < old.len() {
                resize(&mut || progress(68, 100))?;
            }
            if let Some(save) = &self.save {
                save.run(0, 0, vec![], 0, &mut || progress(69, 100))?;
            }
            self.inspect(Some(new), |_| {}, &mut |n, d| {
                progress(70 + 30 * n / d.max(1), 100)
            })?;
            new.check_sources()
        };
        submit().map_err(|e|io::Error::new(e.kind(),say!("{e} · L’état externe est à vérifier. Les écritures déjà effectuées ne sont pas annulées." => "{e} · Check the external state. Writes already made are not undone.")))
    }
}

fn changed(old: &[u8], new: &[u8]) -> Option<std::ops::Range<usize>> {
    let first = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let mut end = new.len();
    while end > first && old.get(end - 1) == Some(&new[end - 1]) {
        end -= 1;
    }
    (first < end).then_some(first..end)
}

struct Review {
    plan: Arc<Plan>,
    target: Option<(TabId, u64)>,
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    draft: Draft,
    review: Option<Review>,
    job: Option<Job<(Arc<Plan>, Document)>>,
    error: String,
}

impl Tool {
    pub fn toggle(&mut self) {
        if self.open {
            self.close()
        } else {
            self.open = true;
        }
    }
    fn close(&mut self) {
        self.job = None;
        self.review = None;
        self.open = false;
        self.error.clear();
    }
    pub fn review_write(&mut self, tab: &Tab) -> io::Result<()> {
        let plan = tab
            .provider
            .clone()
            .ok_or_else(|| io::Error::other(tr("Aucune commande associée")))?;
        if self.job.is_some() || tab.save.is_some() {
            return Err(io::Error::other(tr("Une opération est déjà en cours")));
        }
        if !tab.doc.capabilities().save {
            return Err(io::Error::other(tr("Écriture interdite sur cette source")));
        }
        if !tab.doc.dirty() {
            return Err(io::Error::other(tr("Aucune modification à transmettre")));
        }
        if tab.doc.len() > LIMIT {
            return Err(io::Error::other(tr("Source limitée à 64 Mio")));
        }
        self.error.clear();
        self.open = true;
        self.review = Some(Review {
            plan,
            target: Some((tab.id, tab.doc.revision())),
        });
        Ok(())
    }
    fn execute(&mut self, tab: &mut Tab) -> io::Result<()> {
        let Some(Review { plan, target }) = self.review.take() else {
            return Ok(());
        };
        if let Some((id, revision)) = target {
            if tab.id != id
                || tab.doc.revision() != revision
                || tab.save.is_some()
                || !tab.doc.dirty()
                || !tab.doc.capabilities().save
                || !tab.provider.as_ref().is_some_and(|p| Arc::ptr_eq(p, &plan))
            {
                return Err(io::Error::other(tr(
                    "Onglet ou données modifiés. Vérifiez à nouveau l’envoi.",
                )));
            }
            let old = tab.doc.saved().clone();
            let data = tab.doc.snapshot().clone();
            tab.save = Some(Job::blocking(
                crate::interface::tr("Écriture par commandes"),
                move |progress| {
                    plan.publish(&old, &data, progress)?;
                    Ok(crate::documents::Completion::Published { revision, data })
                },
            ));
            self.open = false;
        } else {
            self.job = Some(Job::named(
                crate::interface::tr("Lecture par commandes"),
                move |progress| {
                    let doc = plan.load(progress)?;
                    Ok((plan, doc))
                },
            ));
        }
        Ok(())
    }
}
