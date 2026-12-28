use super::scan::{MAX_FILES, MAX_HITS, Report, Row, Source, Spec};
use crate::interface::tr;
use hexaforge_core::Output;
use hexaforge_search::Matches;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_CSV: u64 = 128 << 20;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

#[derive(Serialize, Deserialize, PartialEq)]
struct Entry {
    groupe: usize,
    fichier: String,
    nom: String,
    importation: String,
    taille: u64,
    occurrences: u64,
    adresse: Option<u64>,
    erreur: String,
}

fn check(progress: Progress<'_>, at: u64, total: u64) -> io::Result<()> {
    if progress(at, total) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Échange CSV annulé"),
        ))
    }
}

fn write(report: &Report, out: &mut dyn Write, progress: Progress<'_>) -> io::Result<()> {
    let mut csv = csv::Writer::from_writer(out);
    let mut done = 0;
    for (i, row) in report.rows.iter().enumerate() {
        let mut entry = Entry {
            groupe: i + 1,
            fichier: match row.source.path.as_ref() {
                None => String::new(),
                Some(path) => path
                    .to_str()
                    .ok_or_else(|| io::Error::other(tr("Chemin non représentable en UTF-8")))?
                    .to_owned(),
            },
            nom: row.source.name.clone(),
            importation: row
                .source
                .mapped
                .map(|m| serde_json::to_string(&m))
                .transpose()?
                .unwrap_or_default(),
            taille: report.width,
            occurrences: row.hits.total(),
            adresse: None,
            erreur: row.error.clone().unwrap_or_default(),
        };
        for j in 0..row.hits.len().max(1) {
            if j.is_multiple_of(1024) {
                check(progress, done, report.listed.max(1))?;
            }
            entry.adresse = row.hits.get(j);
            csv.serialize(&entry)?;
            done += u64::from(entry.adresse.is_some());
        }
    }
    csv.flush()?;
    check(progress, 1, 1)
}
pub(super) fn export(report: &Report, path: &Path, progress: Progress<'_>) -> io::Result<()> {
    if report.rows.is_empty() {
        return Err(io::Error::other(tr("Aucune ligne à exporter")));
    }
    let target = path.canonicalize().unwrap_or_else(|_| path.to_owned());
    if report
        .rows
        .iter()
        .any(|r| r.source.path.as_ref() == Some(&target))
    {
        return Err(io::Error::other(tr(
            "Choisissez une destination distincte des fichiers du résultat",
        )));
    }
    Output::new(path)?.write(None, false, progress, |out, progress| {
        write(report, out, progress)
    })?;
    Ok(())
}

fn inconsistent() -> io::Error {
    io::Error::other(tr("Groupe CSV incohérent ou adresses non ordonnées"))
}
fn append(report: &mut Report, entry: Entry, addresses: &[u64]) -> io::Result<()> {
    if report.rows.len() >= MAX_FILES
        || entry.groupe != report.rows.len() + 1
        || entry.taille == 0
        || (report.width != 0 && report.width != entry.taille)
        || (!entry.erreur.is_empty() && entry.occurrences > 0)
        || addresses
            .last()
            .is_some_and(|at| at.checked_add(entry.taille).is_none())
    {
        return Err(inconsistent());
    }
    report.width = entry.taille;
    let path = (!entry.fichier.is_empty()).then(|| PathBuf::from(entry.fichier));
    if path.as_ref().is_some_and(|p| !p.is_absolute()) {
        return Err(io::Error::other(tr(
            "Le chemin du résultat CSV doit être absolu",
        )));
    }
    let source = Source {
        name: entry.nom,
        path,
        live: None,
        stamp: None,
        mapped: if entry.importation.is_empty() {
            None
        } else {
            Some(serde_json::from_str(&entry.importation)?)
        },
    };
    let hits = Matches::from_offsets(addresses, entry.occurrences)?;
    let error = (!entry.erreur.is_empty()).then_some(entry.erreur);
    report.found += usize::from(hits.total() > 0);
    report.errors += usize::from(error.is_some());
    report.total += u128::from(entry.occurrences);
    report.examined += 1;
    report.rows.push(Row {
        source,
        hits,
        error,
    });
    Ok(())
}

pub(super) fn import(path: &Path, progress: Progress<'_>) -> io::Result<Report> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    if size > MAX_CSV {
        return Err(io::Error::other(tr("Import CSV limité à 128 Mio")));
    }
    let mut reader = csv::Reader::from_reader(file.take(MAX_CSV + 1));
    let mut report = Report {
        spec: Spec {
            input: tr("Résultats importés").into(),
            ..Spec::default()
        },
        imported: true,
        width: 0,
        rows: Vec::new(),
        total: 0,
        examined: 0,
        found: 0,
        errors: 0,
        listed: 0,
    };
    let mut previous: Option<Entry> = None;
    let mut addresses = Vec::new();
    let mut row = csv::StringRecord::new();
    let header = reader.headers()?.clone();
    while reader.read_record(&mut row)? {
        if reader.position().record().is_multiple_of(512) {
            check(progress, reader.position().byte(), size)?;
        }
        let mut entry: Entry = row.deserialize(Some(&header))?;
        let offset = entry.adresse.take();
        if previous.as_ref().is_some_and(|p| p.groupe != entry.groupe) {
            append(&mut report, previous.take().unwrap(), &addresses)?;
            addresses.clear();
        }
        if let Some(p) = &previous {
            if p != &entry || addresses.is_empty() || offset.is_none() {
                return Err(inconsistent());
            }
        } else {
            previous = Some(entry);
        }
        if let Some(at) = offset {
            if report.listed >= MAX_HITS {
                return Err(io::Error::other(tr(
                    "Plus d’un million d’adresses dans le CSV",
                )));
            }
            addresses.push(at);
            report.listed += 1;
        }
    }
    append(&mut report, previous.ok_or_else(inconsistent)?, &addresses)?;
    if reader.position().byte() != size {
        return Err(io::Error::other(tr(
            "Le fichier CSV a changé pendant la lecture",
        )));
    }
    report.spec.count = report.total > 0 && report.listed == 0;
    check(progress, 1, 1)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::super::scan::{Scope, run};
    use super::*;
    use std::fs;
    #[test]
    fn csv_preserves_groups_empty_files_counts_and_quoted_paths() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let input = dir.path().join("a,b\"c.bin");
        fs::write(&input, b"aaa")?;
        fs::write(dir.path().join("test.bin"), b"xx")?;
        for count in [false, true] {
            let spec = Spec {
                input: "61 61".into(),
                directory: dir.path().to_owned(),
                scope: Scope::Directory,
                count,
                masks: "*.bin".into(),
                empty: true,
                ..Spec::default()
            };
            let r = run(spec, vec![], None, &mut |_, _| true)?;
            let csv = dir.path().join("liste.csv");
            assert!(export(&r, &input, &mut |_, _| true).is_err());
            export(&r, &csv, &mut |_, _| true)?;
            let result = import(&csv, &mut |_, _| true)?;
            assert_eq!(result.total, 2);
            assert_eq!(result.width, 2);
            assert_eq!(result.rows.len(), 2);
            assert_eq!(result.rows[0].source.path.as_ref(), Some(&input));
            assert_eq!(result.rows[0].hits.get(1), (!count).then_some(1));
            assert!(result.imported);
        }
        Ok(())
    }
    #[test]
    fn malformed_addresses_cannot_form_an_index() {
        for values in [&[2, 1][..], &[1, 1], &[1, 2, 3]] {
            assert!(Matches::from_offsets(values, 2).is_err());
        }
        let index = Matches::from_offsets(&[0, 1, 255, 1 << 36, u64::MAX - 1], 6).unwrap();
        assert_eq!(index.predecessor(1 << 36), Some((3, 1 << 36)));
        assert_eq!(index.get(4), Some(u64::MAX - 1));
        assert_eq!(index.total(), 6);
    }
}
