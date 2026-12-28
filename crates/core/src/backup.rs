use crate::language::tr;
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug)]
pub enum Naming {
    Append(String),
    Replace(String),
    Keep,
}

#[derive(Clone, Debug)]
pub struct Backup {
    pub directory: Option<PathBuf>,
    pub naming: Naming,
    pub max_bytes: Option<u64>,
}

impl Backup {
    pub fn validate(&self) -> io::Result<()> {
        if let Naming::Append(s) | Naming::Replace(s) = &self.naming
            && (s.trim_matches('.').trim().is_empty() || s.contains(['/', '\\', '\0']))
        {
            return Err(io::Error::other(tr("Extension de sauvegarde invalide")));
        }
        if let Some(dir) = &self.directory
            && !dir.is_dir()
        {
            return Err(io::Error::other(tr(
                "Le dossier de sauvegarde n’existe pas",
            )));
        }
        Ok(())
    }
    pub(super) fn destination(&self, original: &Path) -> io::Result<PathBuf> {
        self.validate()?;
        let dir = self
            .directory
            .as_deref()
            .or_else(|| original.parent())
            .ok_or_else(|| io::Error::other(tr("Dossier introuvable")))?;
        let name = original
            .file_name()
            .ok_or_else(|| io::Error::other(tr("Nom de fichier manquant")))?;
        let mut path = dir.canonicalize()?.join(name);
        match &self.naming {
            Naming::Keep => {}
            Naming::Append(s) => {
                path.add_extension(s.trim_start_matches('.'));
            }
            Naming::Replace(s) => {
                path.set_extension(s.trim_start_matches('.'));
            }
        }
        // Never replace an unrelated file or an earlier backup, including a symlink.
        for n in 0..100_000 {
            let mut candidate = path.clone();
            if n > 0 {
                let mut unique = path.file_stem().unwrap().to_os_string();
                unique.push(format!(".{n}"));
                if let Some(ext) = path.extension() {
                    unique.push(".");
                    unique.push(ext);
                }
                candidate.set_file_name(unique);
            }
            match candidate.symlink_metadata() {
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(candidate),
                Err(e) => return Err(e),
                Ok(_) => {}
            }
        }
        Err(io::Error::other(tr("Aucun nom de sauvegarde disponible")))
    }
}
