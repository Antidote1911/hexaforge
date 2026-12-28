use super::{Limits, Options};
use crate::interface::tr;
use hexaforge_core::recovery::{self, Info, Plan};
use std::{
    fs::{self, File, TryLockError},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Auto,
    Kept,
}
impl Category {
    fn folder(self, root: &Path) -> PathBuf {
        root.join(match self {
            Self::Auto => "auto",
            Self::Kept => "kept",
        })
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Interruption",
            Self::Kept => tr("Conservé"),
        }
    }
    fn limits(self, options: &Options) -> Limits {
        match self {
            Self::Auto => options.auto,
            Self::Kept => options.kept,
        }
    }
}

pub struct Entry {
    pub category: Category,
    pub path: PathBuf,
    pub modified: SystemTime,
    pub size: u64,
    pub info: io::Result<Info>,
    pub selected: bool,
    pub conflict: bool,
}

pub struct Live {
    pub path: PathBuf,
    file: File,
    pub retain: bool,
}
impl Drop for Live {
    fn drop(&mut self) {
        if !self.retain && !std::thread::panicking() {
            let _ = fs::remove_file(&self.path);
        }
        // A concurrent process launch can briefly inherit a duplicate descriptor.
        // Release ownership now, even if another descriptor has not closed yet.
        let _ = self.file.unlock();
    }
}
fn acquire(path: &Path) -> io::Result<Live> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other(tr("Journal non valide")));
    }
    let file = File::open(path)?;
    file.try_lock().map_err(|e| match e {
        TryLockError::WouldBlock => io::Error::new(
            io::ErrorKind::WouldBlock,
            tr("Ce document est actif dans une autre fenêtre"),
        ),
        TryLockError::Error(e) => e,
    })?;
    Ok(Live {
        path: path.to_owned(),
        file,
        retain: true,
    })
}
pub fn delete(path: &Path) -> io::Result<()> {
    let _guard = acquire(path)?;
    fs::remove_file(path)
}

pub fn load(
    path: &Path,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<(Live, Info, hexaforge_core::Document)> {
    let mut live = acquire(path)?;
    let (info, doc) = recovery::restore(&mut live.file, progress)?;
    Ok((live, info, doc))
}

fn journals(folder: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Ok(d) => d,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|s| s == "hfr") && entry.file_type()?.is_file() {
            paths.push(path);
        }
    }
    Ok(paths)
}
pub fn list(root: &Path) -> io::Result<Vec<Entry>> {
    let mut entries = vec![];
    for category in [Category::Auto, Category::Kept] {
        for path in journals(&category.folder(root))? {
            let mut handle = match acquire(&path) {
                Ok(live) => live,
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::WouldBlock | io::ErrorKind::NotFound
                    ) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            };
            let meta = handle.file.metadata()?;
            let info = recovery::inspect(&mut handle.file);
            let conflict = info.as_ref().is_ok_and(Info::changed);
            entries.push(Entry {
                category,
                path,
                modified: meta.modified()?,
                size: meta.len(),
                info,
                selected: false,
                conflict,
            });
        }
    }
    entries.sort_by_key(|e| std::cmp::Reverse(e.modified));
    Ok(entries)
}

pub fn write(
    root: &Path,
    category: Category,
    plan: Plan,
    options: &Options,
    old: Option<&Path>,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Live> {
    let dir = category.folder(root);
    fs::create_dir_all(&dir)?;
    let limits = category.limits(options);
    let max = limits.mib.saturating_mul(1 << 20);
    let mut tmp = tempfile::Builder::new()
        .prefix("writing-")
        .tempfile_in(&dir)?;
    tmp.as_file().try_lock()?;
    plan.write(tmp.as_file_mut(), max, progress)?;
    // Serialize the short quota check and publication across running instances.
    let guard = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(".quota"))?;
    guard.lock()?;
    let mut total = tmp.as_file().metadata()?.len();
    let mut count = 1;
    for path in journals(&dir)? {
        if old == Some(&path) {
            continue;
        }
        match path.metadata() {
            Ok(meta) => {
                count += 1;
                total = total.saturating_add(meta.len());
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        }
    }
    if count > limits.count || total > max {
        return Err(io::Error::other(tr(
            "Limite de récupération atteinte. Libérez de la place ou augmentez les limites.",
        )));
    }
    let path = tmp.path().with_extension("hfr");
    let file = tmp.persist_noclobber(&path).map_err(|e| e.error)?;
    #[cfg(unix)]
    if let Ok(folder) = File::open(dir) {
        let _ = folder.sync_all();
    }
    Ok(Live {
        path,
        file,
        retain: false,
    })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    fn retained_journal_is_immediately_available_with_a_duplicate_handle() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("journal.hfr");
        fs::write(&path, [])?;
        let live = acquire(&path)?;
        let _copy = live.file.try_clone()?;
        assert!(acquire(&path).is_err());
        drop(live);
        let _reopened = acquire(&path)?;
        Ok(())
    }
}
