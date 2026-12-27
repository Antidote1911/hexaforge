use super::*;
use rustix::fs::{Access, AtFlags, Mode, OFlags, accessat, mkdirat, openat, statat, unlinkat};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

pub(super) fn open(path: &Path) -> io::Result<File> {
    let flags = OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY;
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(flags.bits() as i32)
        .open(path)?;
    file.try_lock().map_err(|_| {
        io::Error::other(tr(
            "Impossible de verrouiller ce fichier pour une utilisation exclusive.",
        ))
    })?;
    Ok(file)
}

pub(super) struct Identity {
    directory: File,
    inode: (u64, u64),
    size: u64,
    change: (i64, i64),
}

impl Identity {
    pub(super) fn capture(file: &File, path: &Path) -> io::Result<Self> {
        let m = file.metadata()?;
        if m.nlink() != 1 {
            return Err(invalid());
        }
        let directory = File::open(path.parent().ok_or_else(invalid)?)?;
        accessat(
            &directory,
            ".",
            Access::WRITE_OK | Access::EXEC_OK,
            AtFlags::EACCESS,
        )?;
        Ok(Self {
            directory,
            inode: (m.dev(), m.ino()),
            size: m.len(),
            change: (m.ctime(), m.ctime_nsec()),
        })
    }

    pub(super) fn check(&self, file: &File, path: &Path, before: bool) -> io::Result<()> {
        let m = file.metadata()?;
        let current = path.symlink_metadata()?;
        let parent = path.parent().ok_or_else(invalid)?.metadata()?;
        let held = self.directory.metadata()?;
        if (parent.dev(), parent.ino()) != (held.dev(), held.ino())
            || !current.is_file()
            || (current.dev(), current.ino()) != self.inode
            || m.nlink() != 1
            || before && (m.ctime(), m.ctime_nsec()) != self.change
        {
            return Err(changed());
        }
        Ok(())
    }

    // unlinkat cannot require a particular inode. Move the entry into a new
    // private directory, check it there, and only then remove that entry.
    pub(super) fn remove(&self, file: &File, path: &Path) -> io::Result<()> {
        use rustix::fs::{RenameFlags, renameat_with};
        let parent = &self.directory;
        let name = path.file_name().ok_or_else(invalid)?;
        let mut nonce = [0u8; 16];
        getrandom::fill(&mut nonce).map_err(|e| io::Error::other(e.to_string()))?;
        let tmp = format!(".hexaforge-{:032x}", u128::from_le_bytes(nonce));
        mkdirat(parent, tmp.as_str(), Mode::RWXU)?;
        let result = (|| -> io::Result<()> {
            let private = openat(
                parent,
                tmp.as_str(),
                OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
                Mode::empty(),
            )?;
            self.check(file, path, false)?;
            renameat_with(parent, name, &private, "item", RenameFlags::NOREPLACE)?;
            let remove = (|| -> io::Result<()> {
                let current = statat(&private, "item", AtFlags::SYMLINK_NOFOLLOW)?;
                if (current.st_dev, current.st_ino) != self.inode
                    || current.st_nlink != 1
                    || current.st_size < 0
                    || current.st_size as u64 != self.size
                {
                    return Err(changed());
                }
                unlinkat(&private, "item", AtFlags::empty())?;
                Ok(())
            })();
            if let Err(error) = remove {
                // Never replace a new entry at the original name during recovery.
                if renameat_with(&private, "item", parent, name, RenameFlags::NOREPLACE).is_err() {
                    return Err(io::Error::other(format!(
                        "{error} · {} {tmp}/item",
                        tr("Entrée conservée dans")
                    )));
                }
                return Err(error);
            }
            Ok(())
        })();
        // Non-recursive by design, including after an unsuccessful restore.
        let _ = unlinkat(parent, tmp.as_str(), AtFlags::REMOVEDIR);
        result
    }
}
