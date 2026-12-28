//! Paths stored in the portable profile are relative to the executable's directory.
//! Only known path fields are rewritten, never arbitrary strings in user data.
use crate::interface::say;
use crate::interface::tr;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::OnceLock,
};

static BASE: OnceLock<PathBuf> = OnceLock::new();

pub fn enable() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let base = exe
        .parent()
        .ok_or_else(|| io::Error::other(tr("Dossier de l’exécutable introuvable")))?;
    enable_in(base)
}

// The standalone UI tests run before GUI startup in a process-local temporary profile.
pub(crate) fn enable_in(base: &Path) -> io::Result<()> {
    let data = base.join("hexaforge-data");
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&data)?;
    tempfile::NamedTempFile::new_in(&data).map_err(|e| {
        io::Error::new(
            e.kind(),
            say!(
                "Dossier portable non accessible en écriture · {} — {e}" => "Portable folder is not writable · {} — {e}",
                data.display()
            ),
        )
    })?;
    BASE.set(base.to_owned())
        .map_err(|_| io::Error::other(tr("Mode portable déjà activé")))
}

pub fn data() -> Option<PathBuf> {
    BASE.get().map(|base| base.join("hexaforge-data"))
}

fn encode(base: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix(base) {
        Ok(rest) if rest.as_os_str().is_empty() => PathBuf::from("."),
        Ok(rest) if !rest.components().any(|c| c == Component::ParentDir) => rest.to_owned(),
        _ => path.to_owned(),
    }
}

fn decode(base: &Path, path: &Path) -> io::Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_owned());
    }
    if path.as_os_str().is_empty()
        || path
            .components()
            .any(|c| !matches!(c, Component::CurDir | Component::Normal(_)))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            tr("Chemin relatif portable hors du dossier de l’application"),
        ));
    }
    Ok(base.join(path))
}

pub fn store(path: &mut PathBuf) {
    if let Some(base) = BASE.get() {
        *path = encode(base, path);
    }
}

pub fn restore(path: &mut PathBuf) -> io::Result<()> {
    if let Some(base) = BASE.get() {
        *path = decode(base, path)?;
    }
    Ok(())
}

pub trait Paths {
    fn each(&mut self, f: impl FnMut(&mut PathBuf) -> io::Result<()>) -> io::Result<()>;
}

impl Paths for PathBuf {
    fn each(&mut self, mut f: impl FnMut(&mut PathBuf) -> io::Result<()>) -> io::Result<()> {
        f(self)
    }
}
impl Paths for Option<PathBuf> {
    fn each(&mut self, f: impl FnMut(&mut PathBuf) -> io::Result<()>) -> io::Result<()> {
        self.iter_mut().try_for_each(f)
    }
}
impl Paths for Vec<PathBuf> {
    fn each(&mut self, f: impl FnMut(&mut PathBuf) -> io::Result<()>) -> io::Result<()> {
        self.iter_mut().try_for_each(f)
    }
}

pub fn serialize<T: Paths + Clone + Serialize, S: Serializer>(
    value: &T,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    if BASE.get().is_none() {
        return value.serialize(serializer);
    }
    let mut stored = value.clone();
    stored
        .each(|p| {
            store(p);
            Ok(())
        })
        .map_err(serde::ser::Error::custom)?;
    stored.serialize(serializer)
}

pub fn deserialize<'de, T: Paths + Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    let mut value = T::deserialize(deserializer)?;
    value.each(restore).map_err(serde::de::Error::custom)?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_files_inside_the_bundle_move_with_it() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let source = temp.path().join("original");
        let target = temp.path().join("clé USB");
        let file = source.join("exemples/été.bin");
        assert_eq!(
            decode(&target, &encode(&source, &file))?,
            target.join("exemples/été.bin")
        );
        assert_eq!(decode(&target, &encode(&source, &source))?, target);
        let other = temp.path().join("ailleurs/objet.bin");
        assert_eq!(decode(&target, &encode(&source, &other))?, other);
        assert!(decode(&target, Path::new("../ailleurs")).is_err());
        assert!(decode(&target, Path::new("")).is_err());
        Ok(())
    }
}
