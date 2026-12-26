//! Copie autonome du projet enregistré, sans changer les chemins de la session.
#[cfg(test)]
mod tests;
mod ui;
use super::{Document, Manifest, Tab, explorer, storage};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};
pub(super) use ui::Export;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

#[derive(PartialEq, Eq)]
struct Stamp {
    size: u64,
    time: SystemTime,
    #[cfg(unix)]
    id: (u64, u64),
}
impl Stamp {
    fn read(path: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let m = path.symlink_metadata()?;
        if !m.is_file() {
            return Err(io::Error::other("Fichier ordinaire requis"));
        }
        Ok(Self {
            size: m.len(),
            time: m.modified()?,
            #[cfg(unix)]
            id: (m.dev(), m.ino()),
        })
    }
}
struct Entry {
    source: PathBuf,
    target: PathBuf,
    stamp: Stamp,
}
impl Entry {
    fn check(&self) -> io::Result<()> {
        if Stamp::read(&self.source).is_ok_and(|s| s == self.stamp) {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Source modifiée ou absente · {}",
                self.source.display()
            )))
        }
    }
}

struct Plan {
    data: Manifest,
    files: Vec<Entry>,
    directories: Vec<PathBuf>,
    total: u64,
}
fn problem(path: &Path, e: impl std::fmt::Display) -> io::Error {
    io::Error::other(format!("{} — {e}", path.display()))
}
fn report(progress: Progress<'_>, done: u64, total: u64) -> io::Result<()> {
    if progress(done, total.max(1)) {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Interrupted, "Export annulé"))
    }
}
fn blocked(tabs: &[Tab]) -> BTreeMap<PathBuf, &'static str> {
    let mut issues = BTreeMap::new();
    for tab in tabs {
        if let Some(path) = tab.source_path() {
            let reason = if tab.doc.dirty() {
                "Enregistrez les modifications en attente"
            } else if tab.save.is_some() || tab.loading {
                "Opération en cours"
            } else if tab.external || tab.doc.changed_on_disk() {
                "Rechargez la source modifiée sur disque"
            } else {
                continue;
            };
            issues.insert(
                path.canonicalize().unwrap_or_else(|_| path.to_owned()),
                reason,
            );
        }
    }
    issues
}

fn read_model(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    let max = hexaforge_models::language::MAX_SOURCE;
    fs::File::open(path)?
        .take(max as u64 + 1)
        .read_to_string(&mut text)?;
    if text.len() > max {
        return Err(problem(path, "Modèle supérieur à 1 Mio"));
    }
    Ok(text)
}
fn includes(root: &Path, files: &BTreeSet<PathBuf>) -> io::Result<()> {
    use hexaforge_models::language::include::{self, Issue, Sources};
    let text = read_model(root)?;
    let mut known = Sources::new();
    loop {
        match include::expand(&text, &known) {
            Ok(_) => return Ok(()),
            Err(Issue::Invalid(e)) => return Err(problem(root, e)),
            Err(Issue::Include(request)) => {
                let file = root.with_file_name(&request.file);
                if !files.contains(&file) {
                    return Err(problem(
                        &file,
                        "Ajoutez ce fichier inclus au projet avant l’export",
                    ));
                }
                known.insert(request.file, read_model(&file)?);
            }
        }
    }
}
fn canonical(path: &Path) -> io::Result<PathBuf> {
    let path = path.canonicalize().map_err(|e| problem(path, e))?;
    if path.to_str().is_none() {
        return Err(problem(&path, "Chemin non représentable en JSON"));
    }
    Ok(path)
}
impl Plan {
    fn prepare(
        mut data: Manifest,
        project: &Path,
        blocked: BTreeMap<PathBuf, &'static str>,
        progress: Progress<'_>,
    ) -> io::Result<Self> {
        data.validate()?;
        report(progress, 0, 100)?;
        let mut files = BTreeSet::new();
        let mut roots = BTreeSet::new();
        let mut directories = Vec::new();
        let base = canonical(
            project
                .parent()
                .ok_or_else(|| io::Error::other("Projet sans dossier"))?,
        )?;
        for member in &mut data.members {
            member.path = canonical(&member.path)?;
            if !member.path.is_file() {
                return Err(problem(&member.path, "Fichier ordinaire requis"));
            }
            let parent = member.path.parent().unwrap().to_path_buf();
            roots.insert(if parent.starts_with(&base) {
                base.clone()
            } else {
                parent
            });
            files.insert(member.path.clone());
        }
        let count = data.folders.len() as u64;
        for (i, folder) in data.folders.iter_mut().enumerate() {
            folder.path = canonical(&folder.path)?;
            directories.push(folder.path.clone());
            roots.insert(if folder.path.starts_with(&base) {
                base.clone()
            } else {
                folder.path.clone()
            });
            let listing = explorer::list(folder, &mut |_, _| progress(i as u64, count.max(1) * 2))?;
            if listing.skipped != 0 || listing.truncated {
                return Err(problem(
                    &folder.path,
                    "Parcours incomplet du dossier synchronisé",
                ));
            }
            files.extend(listing.paths);
            if files.len() > 100_000 {
                return Err(io::Error::other("Export limité à 100 000 fichiers"));
            }
        }
        let mut parents = BTreeMap::new();
        for path in roots {
            if !path.ancestors().any(|a| parents.contains_key(a)) {
                parents.insert(path, format!("{:03}", parents.len() + 1));
            }
        }
        let relative = |path: &Path| -> io::Result<PathBuf> {
            let (root, key) = path
                .ancestors()
                .find_map(|p| parents.get(p).map(|k| (p, k)))
                .ok_or_else(|| problem(path, "Dossier de rattachement introuvable"))?;
            Ok(Path::new(key).join(path.strip_prefix(root).unwrap()))
        };
        let mut total = 0u64;
        let mut entries = Vec::new();
        let n = files.len() as u64;
        for (i, source) in files.iter().enumerate() {
            report(progress, n + i as u64, n * 2)?;
            if let Some(reason) = blocked.get(source) {
                return Err(problem(source, reason));
            }
            let stamp = Stamp::read(source).map_err(|e| problem(source, e))?;
            total = total
                .checked_add(stamp.size)
                .ok_or_else(|| io::Error::other("Taille cumulée trop grande"))?;
            entries.push(Entry {
                source: source.clone(),
                target: relative(source)?,
                stamp,
            });
        }
        if let Some((source, _)) = data.model {
            includes(&data.members[source].path, &files)?;
        }
        for member in &mut data.members {
            member.path = relative(&member.path)?;
            member.id = None;
            member.issue = None;
        }
        for folder in &mut data.folders {
            folder.path = relative(&folder.path)?;
        }
        data.relative = true;
        data.validate()?;
        Ok(Self {
            data,
            files: entries,
            directories,
            total,
        })
    }
    fn write(self, destination: &Path, progress: Progress<'_>) -> io::Result<PathBuf> {
        let dest = canonical(destination)?;
        if self.directories.iter().any(|p| dest.starts_with(p)) {
            return Err(io::Error::other(
                "Choisissez une destination hors des dossiers synchronisés",
            ));
        }
        if fs::read_dir(&dest)?.next().is_some() {
            return Err(io::Error::other("Le dossier de destination doit être vide"));
        }
        report(progress, 0, self.total)?;
        let stage = tempfile::Builder::new()
            .prefix("sources-")
            .tempdir_in(&dest)?;
        let mut data = self.data;
        for folder in &mut data.folders {
            folder.path = stage.path().join(&folder.path);
            fs::create_dir_all(&folder.path)?;
        }
        for member in &mut data.members {
            member.path = stage.path().join(&member.path);
        }
        let mut done = 0;
        for entry in &self.files {
            entry.check()?;
            let target = stage.path().join(&entry.target);
            fs::create_dir_all(target.parent().unwrap())?;
            if target.try_exists()? {
                return Err(problem(&target, "Conflit de noms à destination"));
            }
            let doc = Document::open(&entry.source)?;
            doc.save_plan(&target)?
                .run(|n, _| progress(done + n, self.total.max(1)))?;
            entry.check()?;
            done += entry.stamp.size;
        }
        for entry in &self.files {
            entry.check()?;
        }
        report(progress, self.total, self.total)?;
        for item in fs::read_dir(&dest)? {
            if item?.path() != stage.path() {
                return Err(io::Error::other(
                    "Le dossier de destination a changé pendant la copie",
                ));
            }
        }
        let project = dest.join("hexaforge.hfproj");
        storage::write(&project, data, None)?;
        let _ = stage.keep();
        Ok(project)
    }
}
