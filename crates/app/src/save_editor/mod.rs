//! Dedicated form for a single save file. Model code is immutable throughout
//! the session. The worker validates changes on snapshots before any edit.
mod source;
#[cfg(test)]
mod tests;
mod ui;
use crate::interface::tr;
use crate::{cli::pl, job::Job};
use hexaforge_core::{Document, Saved, Snapshot};
use hexaforge_editor::inspector::Kind;
use hexaforge_models::{Field, language};
use source::Model;
pub(crate) use source::{Launch, Source};
use std::{
    io,
    ops::Range,
    path::{Path, PathBuf},
};
pub(crate) use ui::run;

struct Table {
    fields: Vec<Field>,
    console: String,
}

struct Session {
    doc: Document,
    table: Table,
}

enum Update {
    Replace(Range<u64>, Vec<u8>),
    Restore(usize),
}

enum Done {
    Open(Box<Session>),
    Change {
        revision: u64,
        update: Update,
        table: Table,
    },
    Save(Box<Saved>, Option<Table>),
}

fn editable(field: &Field) -> Option<Kind> {
    if field.read_only
        || field.bit_range.is_some()
        || field.writer().is_some()
        || field.control.is_some()
        || field.scattered
    {
        return None;
    }
    let kind = field.kind?;
    let width = field.range.end.checked_sub(field.range.start)?;
    match kind {
        Kind::Uint(n) | Kind::Int(n) | Kind::Float(n)
            if (1..=8).contains(&width) && n as u64 == width =>
        {
            Some(kind)
        }
        _ => None,
    }
}

impl Model {
    fn read(
        &self,
        path: &Path,
        snapshot: &Snapshot,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Table> {
        let request = pl::request(Some(path), &self.path, snapshot.len());
        let report = language::evaluate(&self.code, snapshot, request, progress)
            .map_err(io::Error::other)?;
        if report.has_pages() {
            return Err(io::Error::other(tr(
                "Ce modèle comporte des champs différés · utilisez l’éditeur complet",
            )));
        }
        let mut fields = Vec::new();
        fn flatten(mut field: Field, fields: &mut Vec<Field>) {
            if field.children.is_empty() {
                fields.push(field);
            } else {
                for child in std::mem::take(&mut field.children) {
                    flatten(child, fields);
                }
            }
        }
        for f in report.root.children {
            flatten(f, &mut fields);
        }
        if fields.is_empty() {
            return Err(io::Error::other(tr(
                "Le modèle ne présente aucun champ pour cette sauvegarde",
            )));
        }
        let mut console = report.variables.output.text;
        for message in report
            .variables
            .warnings
            .iter()
            .chain(&report.variables.output.warnings)
        {
            console.push('\n');
            console.push_str(message);
        }
        Ok(Table { fields, console })
    }

    fn open(&self, path: &Path, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Session> {
        if !path.metadata()?.is_file() {
            return Err(io::Error::other(tr(
                "Fichier de sauvegarde ordinaire attendu",
            )));
        }
        let doc = Document::open(path)?;
        if self.remote.is_none()
            && self
                .path
                .canonicalize()
                .is_ok_and(|model| doc.path() == Some(&model))
        {
            return Err(io::Error::other(tr(
                "Choisissez une sauvegarde distincte du modèle",
            )));
        }
        let table = self.read(doc.path().unwrap(), doc.snapshot(), progress)?;
        Ok(Session { doc, table })
    }
}

impl Session {
    fn proposal(&self, index: usize, input: &str) -> io::Result<Update> {
        let field = self
            .table
            .fields
            .get(index)
            .ok_or_else(|| io::Error::other(tr("Champ introuvable")))?;
        let kind = editable(field)
            .filter(|_| self.doc.capabilities().overwrite)
            .ok_or_else(|| io::Error::other(tr("Champ en lecture seule")))?;
        let range = field.range.clone();
        let data = kind.encode(input, (range.end - range.start) as usize, field.big)?;
        if data == self.doc.snapshot().slice(range.clone())? {
            return Err(io::Error::other(tr("Valeur inchangée")));
        }
        Ok(Update::Replace(range, data))
    }

    fn validate(&self, model: Model, update: Update) -> io::Result<Job<Done>> {
        let revision = self.doc.revision();
        let snapshot = match &update {
            Update::Restore(i) => self
                .doc
                .history_snapshot(*i)
                .ok_or_else(|| io::Error::other(tr("Version introuvable")))?
                .clone(),
            Update::Replace(range, data) => self
                .doc
                .snapshot()
                .replace(range.clone(), Snapshot::bytes(data.clone()))?,
        };
        let path = self.doc.path().unwrap().to_owned();
        Ok(Job::spawn(move |progress| {
            let table = model.read(&path, &snapshot, progress)?;
            Ok(Done::Change {
                revision,
                update,
                table,
            })
        }))
    }

    fn save(&self, model: Model, target: Option<PathBuf>) -> io::Result<Job<Done>> {
        let plan = match &target {
            Some(path) => self.doc.save_plan(path)?.require_new()?,
            None => self.doc.save_plan(self.doc.path().unwrap())?,
        };
        let snapshot = self.doc.snapshot().clone();
        Ok(Job::spawn(move |progress| {
            let table = target
                .map(|p| model.read(&p, &snapshot, progress))
                .transpose()?;
            let saved = plan.run(progress)?;
            Ok(Done::Save(Box::new(saved), table))
        }))
    }

    fn commit(&mut self, done: Done) -> io::Result<()> {
        match done {
            Done::Change {
                revision,
                update,
                table,
            } => {
                if self.doc.revision() != revision {
                    return Err(io::Error::other(tr(
                        "Sauvegarde modifiée pendant la validation",
                    )));
                }
                match update {
                    Update::Restore(i) => self.doc.restore(i)?,
                    Update::Replace(range, data) => {
                        self.doc
                            .replace(range, data, tr("Modifier la sauvegarde"))?
                    }
                }
                self.table = table;
            }
            Done::Save(saved, table) => {
                self.doc.finish_save(*saved);
                if let Some(table) = table {
                    self.table = table;
                }
            }
            Done::Open(_) => return Err(io::Error::other(tr("Ouverture déjà effectuée"))),
        }
        Ok(())
    }
}
