//! Archives a profile so that the next launch starts from default values.
//! Nothing is erased: the files move to a new folder of the same profile.
use super::TEMPORARY;
use crate::interface::say;
use std::{
    ffi::{OsStr, OsString},
    fs, io,
    path::{Path, PathBuf},
};

const PREFIX: &str = "avant-reinitialisation-";
/// Its presence asks the next launch to archive the whole profile.
const MARK: &str = "reinitialisation-demandee";

/// A temporary profile disappears by itself.
pub(crate) fn available() -> bool {
    TEMPORARY.get().is_none()
}
pub(crate) fn planned(dir: &Path) -> bool {
    dir.join(MARK).is_file()
}
pub(crate) fn plan(dir: &Path, enabled: bool) -> io::Result<()> {
    if enabled {
        fs::create_dir_all(dir)?;
        return fs::write(dir.join(MARK), "");
    }
    match fs::remove_file(dir.join(MARK)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
/// Runs a planned reset before any setting is read.
pub(crate) fn at_startup(dir: &Path) -> io::Result<Option<PathBuf>> {
    if !planned(dir) {
        return Ok(None);
    }
    // A failure must not repeat at every launch.
    plan(dir, false)?;
    everything(dir)
}
pub(crate) fn everything(dir: &Path) -> io::Result<Option<PathBuf>> {
    let mut names = Vec::new();
    match fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                let name = entry?.file_name();
                if name != MARK && !name.as_encoded_bytes().starts_with(PREFIX.as_bytes()) {
                    names.push(name);
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    names.sort();
    let backup = relocate(dir, &names)?;
    plan(dir, false)?;
    Ok(backup)
}
pub(crate) fn relocate(dir: &Path, names: &[OsString]) -> io::Result<Option<PathBuf>> {
    if names.is_empty() {
        return Ok(None);
    }
    // Keep the archive even on failure. Never drop a TempDir holding user files.
    let backup = tempfile::Builder::new()
        .prefix(PREFIX)
        .tempdir_in(dir)?
        .keep();
    for (i, name) in names.iter().enumerate() {
        if let Err(error) = fs::rename(dir.join(name), backup.join(name)) {
            for previous in names[..i].iter().rev() {
                let _ = hexaforge_core::move_new(&backup.join(previous), &dir.join(previous));
            }
            return Err(io::Error::other(say!(
                "Échec sur {} · {error} · archive conservée dans {}" => "Failed on {} · {error} · archive kept in {}",
                AsRef::<OsStr>::as_ref(name).to_string_lossy(),
                backup.display()
            )));
        }
    }
    Ok(Some(backup))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_reset_archives_the_whole_profile_only_when_asked() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let dir = tmp.path();
        assert!(everything(&dir.join("absent"))?.is_none());
        fs::write(dir.join("bookmarks.json"), "signets")?;
        fs::create_dir(dir.join("themes"))?;
        fs::write(dir.join("themes/nuit.json"), "thème")?;
        assert!(at_startup(dir)?.is_none());
        plan(dir, true)?;
        plan(dir, false)?;
        assert!(!planned(dir) && at_startup(dir)?.is_none());
        assert!(dir.join("bookmarks.json").exists());

        plan(dir, true)?;
        let first = at_startup(dir)?.unwrap();
        assert_eq!(fs::read_to_string(first.join("bookmarks.json"))?, "signets");
        assert_eq!(fs::read_to_string(first.join("themes/nuit.json"))?, "thème");
        assert!(!planned(dir));
        // Only the archive is left, and it is never archived again.
        assert_eq!(fs::read_dir(dir)?.count(), 1);
        assert!(everything(dir)?.is_none());
        fs::write(dir.join("grid.json"), "{}")?;
        let second = everything(dir)?.unwrap();
        assert_ne!(first, second);
        assert!(first.exists() && second.join("grid.json").exists());
        Ok(())
    }
}
