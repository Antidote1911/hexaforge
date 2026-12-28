use crate::language::tr;
use crate::{Document, Snapshot, storage::Disk};
use std::{io, sync::Arc};

/// The file stays viewable through the paged reader while the background
/// worker prepares a detached snapshot of the same version.
pub struct Preload {
    disk: Arc<Disk>,
    size: u64,
}
pub struct Loaded {
    disk: Arc<Disk>,
    snapshot: Snapshot,
}
impl Preload {
    pub fn run(self, mut progress: impl FnMut(u64, u64) -> bool) -> io::Result<Loaded> {
        let mut snapshot = Snapshot::default();
        loop {
            if !progress(snapshot.len(), self.size) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Chargement en mémoire annulé, accès direct conservé"),
                ));
            }
            let n = (self.size - snapshot.len()).min(1 << 20) as usize;
            if n == 0 {
                break;
            }
            let mut buf = Vec::new();
            buf.try_reserve_exact(n).map_err(|_| {
                io::Error::other(tr("Mémoire insuffisante pour charger le fichier"))
            })?;
            buf.resize(n, 0);
            self.disk.read(snapshot.len(), &mut buf)?;
            snapshot = snapshot.concat(&Snapshot::bytes(buf))?;
        }
        self.disk.check()?;
        Ok(Loaded {
            disk: self.disk,
            snapshot,
        })
    }
}
impl Document {
    pub fn direct(&self) -> bool {
        self.current().disk.is_some()
    }
    pub fn preload(&self) -> io::Result<Preload> {
        let disk = self.current().disk.clone().ok_or_else(|| {
            io::Error::other(tr("Cette source n’est pas un fichier en accès direct"))
        })?;
        if self.history_len() != 1 || self.revision() != 0 || self.changed_on_disk() {
            return Err(io::Error::other(tr(
                "Le document doit être rechargé pour passer en mémoire",
            )));
        }
        Ok(Preload {
            disk,
            size: self.len(),
        })
    }
    pub fn finish_preload(&mut self, ready: Loaded) -> io::Result<()> {
        if self.history_len() != 1
            || self.revision() != 0
            || self.changed_on_disk()
            || !self
                .current()
                .disk
                .as_ref()
                .is_some_and(|file| Arc::ptr_eq(file, &ready.disk))
        {
            return Err(io::Error::other(tr(
                "Le document a changé pendant le chargement",
            )));
        }
        self.saved_bytes = ready.snapshot.clone();
        let initial = &mut self.history[0];
        initial.bytes = ready.snapshot;
        initial.disk = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn loaded_bytes_survive_external_changes_and_guard_saves() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("input");
        fs::write(&path, vec![42; (1 << 20) + 2])?;
        let mut doc = Document::open(&path)?;
        let ready = doc.preload()?.run(|_, _| true)?;
        doc.finish_preload(ready)?;
        assert!(!doc.direct() && !doc.dirty());
        doc.replace(1..2, vec![99], "Modifier")?;
        let saved = doc.save_plan(&path)?.run(|_, _| true)?;
        doc.finish_save(saved);
        assert!(!doc.direct());
        assert_eq!(fs::read(&path)?[1], 99);
        fs::write(&path, b"external")?;
        assert!(doc.changed_on_disk());
        assert_eq!(doc.snapshot().slice(doc.len() - 2..doc.len())?, [42; 2]);
        doc.replace(0..1, vec![7], "Modifier")?;
        assert!(
            doc.save_plan(&path)
                .and_then(|p| p.run(|_, _| true))
                .is_err()
        );
        assert_eq!(fs::read(&path)?, b"external");
        Ok(())
    }
    #[test]
    fn cancellation_and_stale_preloads_leave_the_open_tab_intact() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input");
        fs::write(&path, b"first")?;
        let mut doc = Document::open(&path)?;
        assert!(doc.preload()?.run(|_, _| false).is_err());
        let other = Document::open(&path)?.preload()?.run(|_, _| true)?;
        assert!(doc.finish_preload(other).is_err());
        let ready = doc.preload()?.run(|_, _| true)?;
        doc.replace(0..3, vec![0; 3], "Modifier")?;
        assert!(doc.finish_preload(ready).is_err());
        assert!(doc.direct() && doc.dirty());
        assert_eq!(doc.snapshot().slice(0..5)?, b"\0\0\0st");
        Ok(())
    }
}
