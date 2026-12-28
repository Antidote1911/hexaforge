use crate::Document;
use crate::language::tr;
use std::{
    io,
    path::{Component, Path, PathBuf},
};

impl Document {
    /// Move the backing file within its directory. Keep the same open file and
    /// snapshots so saved and dirty versions remain reversible across a rename.
    pub fn rename_file(&mut self, name: &Path) -> io::Result<PathBuf> {
        if !matches!(name.components().next(), Some(Component::Normal(_)))
            || name.file_name() != Some(name.as_os_str())
        {
            return Err(io::Error::other(tr(
                "Saisissez un nom de fichier sans chemin",
            )));
        }
        let binding = self
            .binding
            .as_mut()
            .ok_or_else(|| io::Error::other(tr("Document sans fichier associé")))?;
        if self.live || binding.changed() {
            return Err(io::Error::other(tr(
                "Vérifiez le fichier sur disque et arrêtez le suivi avant de le renommer",
            )));
        }
        let next = binding.path.with_file_name(name);
        if next == binding.path {
            return Ok(next);
        }
        move_new(&binding.path, &next)?;
        binding.path = next.clone();
        Ok(next)
    }
}
/// Move a file or directory without replacing an existing entry.
#[cfg(any(target_os = "linux", target_os = "android", target_vendor = "apple"))]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    use rustix::fs::{CWD, RenameFlags, renameat_with};
    Ok(renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE)?)
}
#[cfg(not(any(target_os = "linux", target_os = "android", target_vendor = "apple")))]
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::hard_link(from, to)?;
    std::fs::remove_file(from)
        .map_err(|e| io::Error::other(say!("Deux noms existent pour le même fichier · {e}" => "Two names exist for the same file · {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn move_keeps_undo_pins_dirty_state_and_save_destination() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("before");
        fs::write(&path, b"hello")?;
        let mut d = Document::open(&path)?;
        d.pin(false, 2)?;
        d.replace(0..1, b"J".to_vec(), "Essai")?;
        let original = d.saved().clone();
        let new = d.rename_file(Path::new("après avec espace"))?;
        assert!(!path.exists() && d.dirty() && !d.changed_on_disk());
        assert_eq!(fs::read(&new)?, b"hello");
        assert_eq!(d.pins()[0], Some(2));
        d.undo().unwrap();
        assert!(!d.dirty());
        assert_eq!(d.snapshot().slice(0..5)?, b"hello");
        d.redo().unwrap();
        let saved = d.save_plan(&new)?.run(|_, _| true)?;
        d.finish_save(saved);
        assert_eq!(fs::read(&new)?, b"Jello");
        assert_eq!(original.slice(0..5)?, b"hello");
        assert!(!d.dirty() && !path.exists());
        Ok(())
    }
    #[test]
    fn rename_refuses_collisions_paths_and_changed_sources() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let old = dir.path().join("old");
        fs::write(&old, b"a")?;
        fs::write(dir.path().join("other"), b"b")?;
        let mut d = Document::open(&old)?;
        for name in [
            "",
            "..",
            ".",
            "/tmp/test",
            "relative/name",
            "other",
            "name/",
        ] {
            assert!(d.rename_file(Path::new(name)).is_err(), "{name}");
        }
        assert_eq!(fs::read(dir.path().join("other"))?, b"b");
        fs::write(&old, b"new")?;
        assert!(d.rename_file(Path::new("test")).is_err());
        assert_eq!(fs::read(&old)?, b"new");
        Ok(())
    }
}
