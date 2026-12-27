//! Hold the selected file open across confirmation. No create, truncate,
//! recursive operation, link traversal at the leaf, or implicit active tab.
use crate::interface::tr;
use std::{
    fs::{self, File},
    io::{self, Read, Seek, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};

#[cfg(target_os = "linux")]
#[path = "unix.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::*;
    pub(super) struct Identity;
    pub(super) fn open(_: &Path) -> io::Result<File> {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
    impl Identity {
        pub(super) fn capture(_: &File, _: &Path) -> io::Result<Self> {
            Err(invalid())
        }
        pub(super) fn check(&self, _: &File, _: &Path, _: bool) -> io::Result<()> {
            Err(invalid())
        }
        pub(super) fn remove(&self, _: &File, _: &Path) -> io::Result<()> {
            Err(invalid())
        }
    }
}

const BLOCK: usize = 256 * 1024;
pub(super) fn changed() -> io::Error {
    io::Error::other(tr("Le fichier a changé. Vérifiez à nouveau la sélection."))
}
pub(super) fn invalid() -> io::Error {
    io::Error::other(tr(
        "Choisissez un fichier ordinaire modifiable, sans lien ni autre nom sur le disque.",
    ))
}

pub(super) struct Plan {
    pub path: PathBuf,
    pub size: u64,
    pub quick: bool,
    file: File,
    modified: SystemTime,
    identity: platform::Identity,
}

impl Drop for Plan {
    fn drop(&mut self) {
        // A concurrently forked process may still hold a duplicate descriptor
        // until exec. Release the lock so the file can be checked again.
        let _ = self.file.unlock();
    }
}

fn regular(meta: &fs::Metadata) -> io::Result<()> {
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn resolve(path: &Path) -> io::Result<PathBuf> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(invalid)?;
    if name.contains(':')
        || !path.is_absolute()
        || path.to_str().is_none_or(|s| {
            !s.ends_with(name)
                || s.chars().any(|c| {
                    c.is_control() || matches!(c,'\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                })
        })
    {
        return Err(io::Error::other(tr(
            "Utilisez un chemin absolu lisible, sans caractère de contrôle.",
        )));
    }
    let path = path
        .parent()
        .ok_or_else(invalid)?
        .canonicalize()?
        .join(name);
    regular(&path.symlink_metadata()?)?;
    Ok(path)
}

impl Plan {
    pub fn inspect(path: &Path, quick: bool) -> io::Result<Self> {
        let path = resolve(path)?;
        let file = platform::open(&path)?;
        let meta = file.metadata()?;
        regular(&meta)?;
        let identity = platform::Identity::capture(&file, &path)?;
        let plan = Self {
            path,
            size: meta.len(),
            quick,
            file,
            modified: meta.modified()?,
            identity,
        };
        plan.check(true)?;
        Ok(plan)
    }

    fn check(&self, before: bool) -> io::Result<()> {
        let meta = self.file.metadata()?;
        regular(&meta)?;
        if meta.len() != self.size || before && meta.modified()? != self.modified {
            return Err(changed());
        }
        self.identity.check(&self.file, &self.path, before)
    }

    pub fn confirm(
        self,
        typed: &str,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        if self.path.file_name().and_then(|n| n.to_str()) != Some(typed) {
            return Err(io::Error::other(tr(
                "Le nom saisi ne correspond pas au fichier.",
            )));
        }
        self.check(true)?;
        self.execute(progress).map_err(|e| io::Error::other(format!("{} · {e}",tr("Échec de l’effacement. Le contenu peut être partiellement ou entièrement réécrit."))))
    }

    fn execute(mut self, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()> {
        let total = self
            .size
            .saturating_mul(if self.quick { 1 } else { 2 })
            .max(1);
        let mut buf = vec![0u8; BLOCK];
        let mut done = 0;
        while done < self.size {
            let count = (self.size - done).min(BLOCK as u64) as usize;
            self.file.write_all(&buf[..count])?;
            done += count as u64;
            progress(done, total);
        }
        self.file.sync_all()?;
        self.check(false)?;
        let written = self.file.metadata()?.modified()?;
        if !self.quick {
            self.file.rewind()?;
            let mut read = 0;
            while read < self.size {
                let count = (self.size - read).min(BLOCK as u64) as usize;
                self.file.read_exact(&mut buf[..count])?;
                if buf[..count].iter().any(|&v| v != 0) {
                    return Err(io::Error::other(tr(
                        "La relecture a trouvé des octets non nuls. Le fichier est conservé.",
                    )));
                }
                read += count as u64;
                progress(done.saturating_add(read), total);
            }
        }
        self.check(false)?;
        if self.file.metadata()?.modified()? != written {
            return Err(changed());
        }
        self.identity.remove(&self.file, &self.path)?;
        drop(self);
        progress(total, total);
        Ok(())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn an_abandoned_plan_releases_its_lock_despite_an_inherited_descriptor() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("fichier");
        fs::write(&path, b"abc")?;
        let plan = Plan::inspect(&path, false)?;
        let inherited = plan.file.try_clone()?;
        assert!(Plan::inspect(&path, false).is_err());
        drop(plan);
        Plan::inspect(&path, false)?;
        drop(inherited);
        assert_eq!(fs::read(&path)?, b"abc");
        Ok(())
    }
}
