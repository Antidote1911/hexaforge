pub mod portable;
pub(crate) mod reset;
use crate::interface::tr;
use serde::{Serialize, de::DeserializeOwned};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

// Safe mode redirects only preferences. Recovery journals remain durable.
static TEMPORARY: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub(crate) fn temporary_profile() -> io::Result<tempfile::TempDir> {
    let dir = tempfile::Builder::new()
        .prefix("hexaforge-safe-")
        .tempdir()?;
    TEMPORARY
        .set(dir.path().to_owned())
        .map_err(|_| io::Error::other(tr("Profil temporaire déjà actif")))?;
    Ok(dir)
}

pub fn path(name: &str) -> io::Result<PathBuf> {
    if let Some(dir) = TEMPORARY.get() {
        return Ok(dir.join(name));
    }
    if let Some(data) = portable::data() {
        return Ok(data.join("config").join(name));
    }
    Ok(dirs::config_dir()
        .ok_or_else(|| io::Error::other(tr("Dossier de configuration introuvable")))?
        .join("hexaforge")
        .join(name))
}
pub fn load<T: Default + DeserializeOwned>(path: &Path) -> io::Result<T> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e),
    }
}
pub fn save(path: &Path, settings: &impl Serialize) -> io::Result<()> {
    write_atomic(path, |out| {
        serde_json::to_writer_pretty(&mut *out, settings)?;
        out.write_all(b"\n")
    })
}
pub(crate) fn write_atomic(
    path: &Path,
    write: impl FnOnce(&mut fs::File) -> io::Result<()>,
) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other(tr("Dossier de configuration introuvable")))?;
    fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    write(tmp.as_file_mut())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
