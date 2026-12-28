use super::{Folder, Job, PathBuf};
use crate::identify::matches_name;
use crate::interface::tr;
use eframe::egui::Context;
use std::{collections::HashMap, fs, io, time::SystemTime};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    #[default]
    Project,
    Open,
    Favorites,
    Projects,
    Recent,
    Annotated,
    Directory,
    Sync(usize),
}
impl Section {
    pub const MAIN: [Self; 7] = [
        Self::Project,
        Self::Open,
        Self::Favorites,
        Self::Projects,
        Self::Recent,
        Self::Annotated,
        Self::Directory,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Project => tr("Contenu du projet"),
            Self::Open => tr("Onglets ouverts"),
            Self::Favorites => tr("Fichiers favoris"),
            Self::Projects => tr("Projets récents"),
            Self::Recent => tr("Fichiers récents"),
            Self::Annotated => tr("Fichiers annotés"),
            Self::Directory => tr("Parcourir un dossier"),
            Self::Sync(_) => tr("Dossier synchronisé"),
        }
    }
}
#[derive(Default)]
pub struct Listing {
    pub paths: Vec<PathBuf>,
    pub skipped: usize,
    pub truncated: bool,
}
pub(super) fn list(
    folder: &Folder,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Listing> {
    let mut listing = Listing::default();
    let mut stack = vec![folder.path.clone()];
    let masks: Vec<_> = folder
        .mask
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    let mut seen = 0;
    while let Some(dir) = stack.pop() {
        let items = match fs::read_dir(&dir) {
            Ok(items) => items,
            Err(e) if dir == folder.path => return Err(e),
            Err(_) => {
                listing.skipped += 1;
                continue;
            }
        };
        for item in items {
            if !progress(seen, 100000) {
                return Err(io::Error::other(tr("Parcours annulé")));
            }
            seen += 1;
            if seen > 100000 || listing.paths.len() >= 20000 {
                listing.truncated = true;
                return Ok(listing);
            }
            let Ok(item) = item else {
                listing.skipped += 1;
                continue;
            };
            let Ok(kind) = item.file_type() else {
                listing.skipped += 1;
                continue;
            };
            if kind.is_dir() && folder.recursive && !super::is_trash(&item.path()) {
                stack.push(item.path());
            }
            if kind.is_file()
                && !super::is_project(&item.path())
                && (masks.is_empty()
                    || masks
                        .iter()
                        .any(|m| matches_name(m, &item.file_name().to_string_lossy())))
            {
                listing.paths.push(item.path());
            }
        }
    }
    Ok(listing)
}

#[derive(Default)]
pub struct Explorer {
    pub section: Section,
    pub filter: String,
    pub root: Option<Folder>,
    pub results: Listing,
    pub issue: Option<String>,
    scan: Option<Job<Listing>>,
    pub dates: HashMap<PathBuf, SystemTime>,
    fetching: Option<Job<HashMap<PathBuf, SystemTime>>>,
}
impl Explorer {
    pub fn select(&mut self, section: Section) {
        self.section = section;
        self.filter.clear();
        self.reset();
    }
    pub fn reset(&mut self) {
        self.scan = None;
        self.issue = None;
        self.results = Listing::default();
        self.dates.clear();
        self.fetching = None;
    }
    pub fn scan(&mut self, folder: Folder) {
        self.reset();
        self.scan = Some(Job::named(tr("Analyse des dossiers"), move |progress| {
            list(&folder, progress)
        }));
    }
    pub fn scanning(&self) -> bool {
        self.scan.is_some()
    }
    pub fn poll(&mut self, ctx: &Context) {
        if let Some(r) = Job::poll(&mut self.scan) {
            match r {
                Ok(l) => self.results = l,
                Err(e) => self.issue = Some(e.to_string()),
            }
        }
        if let Some(Ok(dates)) = Job::poll(&mut self.fetching) {
            self.dates.extend(dates);
        }
        if self.scan.is_some() || self.fetching.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
    pub fn prepare_dates<'a>(&mut self, paths: impl Iterator<Item = &'a PathBuf>) {
        if self.fetching.is_some() {
            return;
        }
        let missing: Vec<_> = paths
            .filter(|p| !self.dates.contains_key(*p))
            .cloned()
            .collect();
        if !missing.is_empty() {
            self.fetching = Some(Job::named(tr("Chargement des fichiers"), move |progress| {
                let mut dates = HashMap::new();
                let total = missing.len() as u64;
                for (i, p) in missing.into_iter().enumerate() {
                    if !progress(i as u64, total) {
                        break;
                    }
                    let time = p
                        .metadata()
                        .and_then(|m| m.modified())
                        .unwrap_or(SystemTime::UNIX_EPOCH);
                    dates.insert(p, time);
                }
                Ok(dates)
            }));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refresh_globs_recursion_and_cancellation() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::create_dir(root.join("sub"))?;
        for p in ["a.BIN", "ab.BIN", "b.txt", "sub/c.dat", "p.hfproj"] {
            fs::write(root.join(p), [])?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(root, root.join("sub/link"))?;
        let mut folder = Folder::new(root.to_owned());
        folder.mask = "?.bin;*.dat".into();
        assert_eq!(list(&folder, &mut |_, _| true)?.paths, [root.join("a.BIN")]);
        folder.recursive = true;
        assert_eq!(list(&folder, &mut |_, _| true)?.paths.len(), 2);
        fs::remove_file(root.join("a.BIN"))?;
        assert_eq!(
            list(&folder, &mut |_, _| true)?.paths,
            [root.join("sub/c.dat")]
        );
        assert!(list(&folder, &mut |_, _| false).is_err());
        Ok(())
    }
}
