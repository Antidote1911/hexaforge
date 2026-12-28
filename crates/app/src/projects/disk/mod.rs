//! Operations on the actual project directory, independent of virtual groups.
#[cfg(test)]
mod tests;
mod trash;
mod ui;

use super::{Document, Session, is_project};
use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::move_new;
use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    time::SystemTime,
};
use trash::Ticket;
pub(super) use ui::Manager;

const TRASH: &str = ".hexaforge-corbeille";
const MAX_ENTRIES: usize = 100_000;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

pub(crate) fn is_trash(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|p| p.eq_ignore_ascii_case(TRASH))
}

pub(super) fn checked_name(name: &str) -> io::Result<()> {
    let path = Path::new(name);
    if name.trim().is_empty()
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
        || path.file_name() != Some(path.as_os_str())
        || name.eq_ignore_ascii_case(".git")
        || is_trash(path)
        || is_project(path)
    {
        return Err(io::Error::other(tr("Nom invalide ou réservé au projet")));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Item {
    path: PathBuf,
    dir: bool,
    size: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64),
}
impl Item {
    fn read(path: &Path) -> io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        let m = fs::symlink_metadata(path)?;
        if !m.is_file() && !m.is_dir() {
            return Err(io::Error::other(say!(
                "Lien ou fichier spécial refusé · {}" => "Link or special file refused · {}",
                path.display()
            )));
        }
        Ok(Self {
            path: path.to_owned(),
            dir: m.is_dir(),
            size: m.len(),
            modified: m.modified()?,
            #[cfg(unix)]
            identity: (m.dev(), m.ino()),
        })
    }
    fn check(&self) -> io::Result<()> {
        if Self::read(&self.path).is_ok_and(|other| other == *self) {
            Ok(())
        } else {
            Err(io::Error::other(say!(
                "Entrée modifiée ou absente · {}" => "Entry modified or missing · {}",
                self.path.display()
            )))
        }
    }
    fn name(&self) -> &str {
        self.path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    }
}
#[derive(Clone)]
struct Root {
    path: PathBuf,
    manifest: PathBuf,
}
#[derive(Default)]
struct Listing {
    items: Vec<Item>,
    hidden: usize,
    last: Option<Ticket>,
    warning: Option<String>,
}

fn check(progress: Progress<'_>, done: u64, total: u64) -> io::Result<()> {
    if progress(done, total.max(1)) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Opération annulée"),
        ))
    }
}
impl Root {
    fn new(s: &Session) -> io::Result<Self> {
        let manifest = s.path.canonicalize()?;
        let path = manifest
            .parent()
            .ok_or_else(|| io::Error::other(tr("Projet sans dossier")))?
            .to_owned();
        Ok(Self { path, manifest })
    }
    fn relative<'a>(&self, path: &'a Path) -> io::Result<&'a Path> {
        let rel = path
            .strip_prefix(&self.path)
            .map_err(|_| io::Error::other(tr("Chemin hors du projet")))?;
        for component in rel.components() {
            let Component::Normal(name) = component else {
                return Err(io::Error::other(tr("Chemin invalide")));
            };
            checked_name(
                name.to_str()
                    .ok_or_else(|| io::Error::other(tr("Nom non UTF-8")))?,
            )?;
        }
        Ok(rel)
    }
    fn directory(&self, dir: &Path) -> io::Result<()> {
        self.relative(dir)?;
        if dir.canonicalize()? != dir || !dir.is_dir() {
            return Err(io::Error::other(tr("Dossier déplacé ou lien symbolique")));
        }
        Ok(())
    }
    fn validate(&self, path: &Path) -> io::Result<()> {
        if self.relative(path)?.as_os_str().is_empty() {
            return Err(io::Error::other(tr("La racine est protégée")));
        }
        self.directory(path.parent().unwrap())
    }
    fn destination(&self, path: &Path) -> io::Result<()> {
        self.validate(path)?;
        match fs::symlink_metadata(path) {
            Ok(_) => Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                tr("Nom déjà utilisé · choisissez un autre nom"),
            )),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
    }
    fn list(&self, dir: &Path, progress: Progress<'_>) -> io::Result<Listing> {
        self.directory(dir)?;
        let mut listing = Listing::default();
        for (i, entry) in fs::read_dir(dir)?.enumerate() {
            if i >= MAX_ENTRIES {
                return Err(io::Error::other(tr("Dossier de plus de 100 000 entrées")));
            }
            check(progress, i as u64, MAX_ENTRIES as u64)?;
            let path = entry?.path();
            if let Ok(item) = Item::read(&path)
                && checked_name(item.name()).is_ok()
            {
                listing.items.push(item);
            } else {
                listing.hidden += 1;
            }
        }
        listing
            .items
            .sort_by_cached_key(|e| (!e.dir, e.name().to_lowercase()));
        match self.last(progress) {
            Ok(ticket) => listing.last = ticket,
            Err(e) => listing.warning = Some(e.to_string()),
        }
        Ok(listing)
    }

    fn execute(&self, action: Action, progress: Progress<'_>) -> io::Result<Change> {
        check(progress, 0, 1)?;
        match action {
            Action::Create(path, dir) => {
                self.destination(&path)?;
                if dir {
                    fs::create_dir(&path)?;
                } else {
                    fs::File::create_new(&path)?;
                }
                Ok(Change::Created(path))
            }
            Action::Paste(item, to, moving) => {
                self.validate(&item.path)?;
                item.check()?;
                self.destination(&to)?;
                if to.starts_with(&item.path) {
                    return Err(io::Error::other(tr(
                        "Le dossier cible se trouve dans la source",
                    )));
                }
                if moving {
                    move_new(&item.path, &to)?;
                    Ok(Change::Moved(item.path, to))
                } else {
                    self.copy(&item, &to, progress)?;
                    Ok(Change::Created(to))
                }
            }
            Action::Trash(item) => {
                self.validate(&item.path)?;
                item.check()?;
                self.trash(&item)?;
                Ok(Change::Removed(item.path))
            }
            Action::Restore(ticket) => {
                self.restore(&ticket)?;
                Ok(Change::Restored(ticket.to))
            }
        }
    }

    fn copy(&self, source: &Item, to: &Path, progress: Progress<'_>) -> io::Result<()> {
        let mut items = vec![source.clone()];
        let mut total = 0u64;
        let mut i = 0;
        while i < items.len() {
            check(progress, 0, 1)?;
            if items[i].dir {
                self.directory(&items[i].path)?;
                for child in fs::read_dir(&items[i].path)? {
                    if items.len() >= MAX_ENTRIES {
                        return Err(io::Error::other(tr("Copie limitée à 100 000 entrées")));
                    }
                    check(progress, 0, 1)?;
                    let path = child?.path();
                    self.relative(&path)?;
                    items.push(Item::read(&path)?);
                }
            } else {
                total = total
                    .checked_add(items[i].size)
                    .ok_or_else(|| io::Error::other(tr("Taille cumulée trop grande")))?;
            }
            i += 1;
        }
        let stage = tempfile::Builder::new()
            .prefix(".hf-copie-")
            .tempdir_in(to.parent().unwrap())?;
        let target = stage.path().join("copie");
        let mut done = 0;
        for entry in &items {
            check(progress, done, total)?;
            self.validate(&entry.path)?;
            entry.check()?;
            let dest = if entry.path == source.path {
                target.clone()
            } else {
                target.join(entry.path.strip_prefix(&source.path).unwrap())
            };
            if entry.dir {
                fs::create_dir(dest)?;
            } else {
                let doc = Document::open(&entry.path)?;
                doc.save_plan(&dest)?
                    .run(|n, _| progress(done + n, total.max(1)))?;
                done += entry.size;
            }
        }
        for item in &items {
            item.check()?;
        }
        check(progress, total, total)?;
        self.destination(to)?;
        move_new(&target, to)
    }
}

#[derive(Clone)]
enum Action {
    Create(PathBuf, bool),
    Paste(Item, PathBuf, bool),
    Trash(Item),
    Restore(Ticket),
}
enum Change {
    Created(PathBuf),
    Moved(PathBuf, PathBuf),
    Removed(PathBuf),
    Restored(PathBuf),
}

/// Copies a single registered source, including files outside the project root.
pub(super) struct Import {
    root: Root,
    source: Item,
    pub to: PathBuf,
}
impl Import {
    pub fn new(session: &Session, path: &Path, name: &str) -> io::Result<Self> {
        checked_name(name)?;
        let root = Root::new(session)?;
        let source = Item::read(path)?;
        if source.dir || is_project(path) {
            return Err(io::Error::other(tr("Fichier de données attendu")));
        }
        let to = root.path.join(name);
        root.destination(&to)?;
        Ok(Self { root, source, to })
    }
    pub fn run(self, progress: Progress<'_>) -> io::Result<()> {
        self.source.check()?;
        self.root.directory(&self.root.path)?;
        let stage = tempfile::tempdir_in(&self.root.path)?;
        let temp = stage.path().join("source");
        Document::open(&self.source.path)?
            .save_plan(&temp)?
            .run(&mut *progress)?;
        self.source.check()?;
        self.root.destination(&self.to)?;
        check(progress, 1, 1)?;
        move_new(&temp, &self.to)
    }
}
