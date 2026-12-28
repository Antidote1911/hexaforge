use super::*;
use crate::interface::tr;
use std::io::Write;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Ticket {
    pub to: PathBuf,
    saved: Item,
}

impl Root {
    fn bin(&self, create: bool) -> io::Result<PathBuf> {
        self.directory(&self.path)?;
        let bin = self.path.join(TRASH);
        if create {
            match fs::create_dir(&bin) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        let m = fs::symlink_metadata(&bin)?;
        if !m.is_dir() || bin.canonicalize()? != bin {
            return Err(io::Error::other(tr("Corbeille inaccessible ou symbolique")));
        }
        Ok(bin)
    }

    pub(super) fn trash(&self, item: &Item) -> io::Result<()> {
        let rel = self.relative(&item.path)?;
        let bin = self.bin(true)?;
        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let slot = tempfile::Builder::new()
            .prefix(&format!("entree-{timestamp:032}-"))
            .tempdir_in(&bin)?;
        let mut info = fs::File::create_new(slot.path().join("origine.json"))?;
        serde_json::to_writer(
            &mut info,
            &(self.manifest.file_name().unwrap().to_string_lossy(), rel),
        )?;
        info.flush()?;
        info.sync_all()?;
        item.check()?;
        // Never put the original inside a directory subject to automatic cleanup.
        let slot = slot.keep();
        if let Err(e) = move_new(&item.path, &slot.join("contenu")) {
            let _ = fs::remove_file(slot.join("origine.json"));
            let _ = fs::remove_dir(slot);
            return Err(e);
        }
        Ok(())
    }

    pub(super) fn last(&self, progress: Progress<'_>) -> io::Result<Option<Ticket>> {
        let bin = match self.bin(false) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            other => other?,
        };
        let mut slots = vec![];
        for (i, entry) in fs::read_dir(bin)?.enumerate() {
            if i >= MAX_ENTRIES {
                return Err(io::Error::other(tr("Trop d’entrées dans la corbeille")));
            }
            check(progress, 0, 1)?;
            let entry = entry?;
            if entry.file_type()?.is_dir()
                && entry.file_name().to_string_lossy().starts_with("entree-")
            {
                slots.push(entry.path());
            }
        }
        slots.sort_unstable();
        for path in slots.into_iter().rev() {
            check(progress, 0, 1)?;
            let ticket = path.join("origine.json");
            if !ticket
                .symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= 65536)
            {
                continue;
            }
            let Ok((project, relative)) =
                serde_json::from_slice::<(String, PathBuf)>(&fs::read(ticket)?)
            else {
                continue;
            };
            if Some(project.as_ref()) != self.manifest.file_name()
                || relative.is_absolute()
                || relative.as_os_str().is_empty()
            {
                continue;
            }
            let to = self.path.join(relative);
            if self.relative(&to).is_err() {
                continue;
            }
            if let Ok(saved) = Item::read(&path.join("contenu")) {
                return Ok(Some(Ticket { to, saved }));
            }
        }
        Ok(None)
    }
    pub(super) fn restore(&self, ticket: &Ticket) -> io::Result<()> {
        self.destination(&ticket.to)?;
        if self.last(&mut |_, _| true)?.as_ref() != Some(ticket) {
            return Err(io::Error::other(tr(
                "La corbeille a changé · actualisez le dossier",
            )));
        }
        let slot = ticket.saved.path.parent().unwrap();
        move_new(&ticket.saved.path, &ticket.to)?;
        let _ = fs::remove_file(slot.join("origine.json"));
        let _ = fs::remove_dir(slot);
        Ok(())
    }
}
