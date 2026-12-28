//! Publish only complete results. A failed or cancelled run leaves the inputs intact.
use crate::interface::tr;
use hexaforge_core::Snapshot;
use std::{
    fs::File,
    io::{self, Write},
    path::{Path, PathBuf},
    time::SystemTime,
};
use tempfile::{NamedTempFile, TempDir};

pub(super) const MAX_PARTS: usize = 10_000;
pub(super) type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

#[derive(Clone, Debug)]
pub(super) struct Input {
    pub path: PathBuf,
    pub size: u64,
    modified: Option<SystemTime>,
}

impl Input {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let meta = path.metadata().map_err(|e| at(&path, e))?;
        if !meta.is_file() {
            return Err(at(&path, io::Error::other(tr("Fichier ordinaire attendu"))));
        }
        Ok(Self {
            path,
            size: meta.len(),
            modified: meta.modified().ok(),
        })
    }
    pub(super) fn check(&self) -> io::Result<()> {
        let now = Self::open(self.path.clone())?;
        if now.size != self.size || now.modified != self.modified {
            return Err(at(
                &self.path,
                io::Error::other(tr("Fichier modifié depuis sa sélection")),
            ));
        }
        Ok(())
    }
}

fn at(path: &Path, e: io::Error) -> io::Error {
    io::Error::new(e.kind(), format!("{} — {e}", path.display()))
}

fn destination(path: &Path) -> io::Result<&Path> {
    let dir = path
        .parent()
        .filter(|_| path.file_name().is_some())
        .ok_or_else(|| io::Error::other(tr("Nom de destination attendu")))?;
    match path.symlink_metadata() {
        Ok(_) => Err(at(
            path,
            io::Error::new(io::ErrorKind::AlreadyExists, tr("Destination déjà occupée")),
        )),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        }),
        Err(e) => Err(at(path, e)),
    }
}

pub(super) fn count(size: u64, step: u64) -> io::Result<usize> {
    if size == 0 || step == 0 {
        return Err(io::Error::other(tr(
            "Le document et la taille des parties doivent être non nuls",
        )));
    }
    let count = size.div_ceil(step);
    if count > MAX_PARTS as u64 {
        return Err(io::Error::other(tr(
            "Plus de 10 000 parties. Augmentez la taille choisie.",
        )));
    }
    Ok(count as usize)
}

pub(super) fn total(parts: &[Input]) -> io::Result<u64> {
    if !(1..=MAX_PARTS).contains(&parts.len()) {
        return Err(io::Error::other(tr(
            "Choisissez entre 1 et 10 000 fichiers",
        )));
    }
    parts.iter().try_fold(0u64, |sum, p| {
        sum.checked_add(p.size)
            .ok_or_else(|| io::Error::other(tr("Taille cumulée trop grande")))
    })
}

pub(super) struct ResultFiles {
    pub path: PathBuf,
    pub size: u64,
    pub parts: Vec<Input>,
}

struct Writer<'a> {
    buffer: Vec<u8>,
    progress: &'a mut Progress<'a>,
    done: u64,
    total: u64,
}

impl<'a> Writer<'a> {
    fn new(total: u64, progress: &'a mut Progress<'a>) -> Self {
        Self {
            buffer: vec![0; 1 << 20],
            progress,
            done: 0,
            total,
        }
    }
    fn tick(&mut self) -> io::Result<()> {
        if (self.progress)(self.done, self.total) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Opération annulée"),
            ))
        }
    }
    fn copy(
        &mut self,
        input: &Snapshot,
        mut start: u64,
        end: u64,
        output: &mut File,
    ) -> io::Result<()> {
        self.tick()?;
        while start < end {
            let n = (end - start).min(self.buffer.len() as u64);
            let block = &mut self.buffer[..n as usize];
            input.read(start, block)?;
            output.write_all(block)?;
            self.done += n;
            start += n;
            self.tick()?;
        }
        Ok(())
    }
}

pub(super) fn split(
    source: Snapshot,
    directory: PathBuf,
    step: u64,
    progress: &mut Progress<'_>,
) -> io::Result<ResultFiles> {
    let size = source.len();
    let n = count(size, step)?;
    if source.has_gaps() {
        return Err(io::Error::other(tr(
            "Choisissez une source sans trou d’adressage",
        )));
    }
    let parent = destination(&directory)?;
    source.check_sources()?;
    let staging = TempDir::new_in(parent)?;
    let digits = n.to_string().len().max(3);
    let mut parts = Vec::with_capacity(n);
    let mut writer = Writer::new(size, progress);
    for index in 1..=n {
        let name = format!("part.{index:0digits$}");
        let tmp = staging.path().join(&name);
        let mut file = File::create_new(&tmp)?;
        let start = writer.done;
        writer.copy(
            &source,
            start,
            start.saturating_add(step).min(size),
            &mut file,
        )?;
        file.sync_all()?;
        drop(file);
        let mut entry = Input::open(tmp)?;
        entry.path = directory.join(name);
        parts.push(entry);
    }
    source.check_sources()?;
    writer.tick()?;
    // The staging directory is on the destination volume. Windows rename
    // refuses to replace a directory, Unix needs an explicit no-replace move.
    #[cfg(windows)]
    std::fs::rename(staging.path(), &directory)?;
    #[cfg(not(windows))]
    hexaforge_core::move_new(staging.path(), &directory)?;
    let _ = staging.keep();
    Ok(ResultFiles {
        path: directory,
        size,
        parts,
    })
}

pub(super) fn combine(
    parts: &[Input],
    output: PathBuf,
    progress: &mut Progress<'_>,
) -> io::Result<ResultFiles> {
    let size = total(parts)?;
    let parent = destination(&output)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    let mut writer = Writer::new(size, progress);
    for part in parts {
        part.check()?;
        let source = Snapshot::open_read_only(&part.path).map_err(|e| at(&part.path, e))?;
        if source.len() != part.size {
            return Err(at(
                &part.path,
                io::Error::other(tr("Taille du fichier modifiée")),
            ));
        }
        writer.copy(&source, 0, part.size, tmp.as_file_mut())?;
        source.check_sources()?;
        part.check()?;
    }
    tmp.as_file().sync_all()?;
    writer.tick()?;
    tmp.persist_noclobber(&output)
        .map_err(|e| at(&output, e.error))?;
    Ok(ResultFiles {
        path: output,
        size,
        parts: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn go(_: u64, _: u64) -> bool {
        true
    }

    #[test]
    fn exact_and_partial_parts_recombine_in_the_selected_order() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let source = Snapshot::bytes(b"abcdefg".to_vec());
        let target = root.path().join("été.parts");
        let mut result = split(source.clone(), target.clone(), 3, &mut go)?;
        assert_eq!(fs::read(target.join("part.001"))?, b"abc");
        assert_eq!(fs::read(target.join("part.003"))?, b"g");
        assert_eq!(result.parts.len(), 3);
        let path = root.path().join("complet");
        let combined = combine(&result.parts, path.clone(), &mut go)?;
        assert_eq!(combined.size, source.len());
        assert_eq!(fs::read(&path)?, b"abcdefg");
        result.parts.swap(1, 2);
        let next = root.path().join("autre");
        combine(&result.parts, next.clone(), &mut go)?;
        assert_eq!(fs::read(&next)?, b"abcgdef");
        assert!(combine(&result.parts, path.clone(), &mut go).is_err());
        assert!(split(source.clone(), target, 4, &mut go).is_err());
        assert_eq!(fs::read(path)?, b"abcdefg");
        let exact = split(source, root.path().join("exact"), 7, &mut go)?;
        assert_eq!(exact.parts.len(), 1);
        assert_eq!(exact.parts[0].size, 7);
        Ok(())
    }

    #[test]
    fn cancellation_and_changed_files_do_not_publish_partial_data() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let source = Snapshot::bytes(vec![0xAA; 3_000_000]);
        let target = root.path().join("pieces");
        let e = split(source.clone(), target.clone(), 1_000_000, &mut |done, _| {
            done < 1_300_000
        })
        .err()
        .unwrap();
        assert_eq!(e.kind(), io::ErrorKind::Interrupted);
        assert_eq!(root.path().read_dir()?.count(), 0);
        let result = split(source, target, 1_000_000, &mut go)?;
        let path = root.path().join("resultat");
        assert!(combine(&result.parts, path.clone(), &mut |done, _| done < 1_300_000).is_err());
        assert!(!path.exists());
        fs::write(&result.parts[2].path, b"modification")?;
        assert!(combine(&result.parts, path, &mut go).is_err());
        assert_eq!(root.path().read_dir()?.count(), 1);
        Ok(())
    }

    #[test]
    fn concurrent_destinations_are_preserved() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let target = root.path().join("autre");
        assert!(
            split(
                Snapshot::bytes(vec![0, 1, 2]),
                target.clone(),
                2,
                &mut |_, _| {
                    if !target.exists() {
                        fs::create_dir(&target).unwrap();
                    }
                    true
                }
            )
            .is_err()
        );
        assert_eq!(target.read_dir()?.count(), 0);
        let file = root.path().join("donnees");
        fs::write(&file, b"abcd")?;
        let output = root.path().join("resultat");
        let inputs = [Input::open(file)?];
        assert!(
            combine(&inputs, output.clone(), &mut |_, _| {
                if !output.exists() {
                    fs::write(&output, b"avant").unwrap();
                }
                true
            })
            .is_err()
        );
        assert_eq!(fs::read(output)?, b"avant");
        Ok(())
    }

    #[test]
    fn invalid_or_excessive_sizes_are_rejected_without_writing() {
        assert!(count(1, 0).is_err());
        assert!(count(0, 1).is_err());
        assert!(count(10001, 1).is_err());
        assert_eq!(count(u64::MAX, u64::MAX - 1).unwrap(), 2);
        assert_eq!(count(5 << 30, (4 << 30) - 1).unwrap(), 2);
        assert!(total(&[]).is_err());
    }
}
