//! Prepare a portable project privately. Publish its manifest after all writes succeed.
use super::{Manifest, storage};
use crate::interface::tr;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub(super) struct Stage(tempfile::TempDir);
impl Stage {
    pub fn new(dest: &Path) -> io::Result<Self> {
        if fs::read_dir(dest)?.next().is_some() {
            return Err(io::Error::other(tr(
                "Le dossier de destination doit être vide",
            )));
        }
        Ok(Self(
            tempfile::Builder::new()
                .prefix("sources-")
                .tempdir_in(dest)?,
        ))
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn publish(self, data: Manifest) -> io::Result<PathBuf> {
        let dest = self
            .path()
            .parent()
            .ok_or_else(|| io::Error::other(tr("Dossier parent absent")))?;
        for item in fs::read_dir(dest)? {
            if item?.path() != self.path() {
                return Err(io::Error::other(tr(
                    "Le dossier de destination a changé pendant la copie",
                )));
            }
        }
        let project = dest.join("hexaforge.hfproj");
        storage::write(&project, data, None)?;
        let _ = self.0.keep();
        Ok(project)
    }
}
