use crate::{Snapshot, backup::Backup};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};
use tempfile::NamedTempFile;

const PAGE: usize = 64 * 1024;
const SLOTS: usize = 32;

struct Page {
    index: u64,
    bytes: Vec<u8>,
}
struct Reader {
    file: File,
    pages: [Option<Page>; SLOTS],
}

pub(crate) struct Disk {
    reader: Mutex<Reader>,
    stamp: Stamp,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Stamp {
    len: u64,
    time: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64),
}

/// Identity of one observed change. A missing or unreadable file has no stamp.
#[derive(Clone, PartialEq, Eq)]
pub struct DiskChange(Option<Stamp>);

impl Stamp {
    fn new(meta: &Metadata) -> io::Result<Self> {
        #[cfg(unix)]
        use std::os::unix::fs::MetadataExt;
        if !meta.is_file() {
            return Err(io::Error::other("Sélectionnez un fichier ordinaire"));
        }
        Ok(Self {
            len: meta.len(),
            time: meta.modified()?,
            #[cfg(unix)]
            identity: (meta.dev(), meta.ino()),
        })
    }

    fn at(path: &Path) -> io::Result<Option<Self>> {
        match fs::symlink_metadata(path) {
            Ok(meta) => Ok(Some(Self::new(&meta)?)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

impl Disk {
    pub(crate) fn new(file: File) -> io::Result<Arc<Self>> {
        let stamp = Stamp::new(&file.metadata()?)?;
        Ok(Arc::new(Self {
            stamp,
            reader: Mutex::new(Reader {
                file,
                pages: std::array::from_fn(|_| None),
            }),
        }))
    }

    pub(crate) fn check(&self) -> io::Result<()> {
        let meta = self.reader.lock().unwrap().file.metadata()?;
        if Stamp::new(&meta)? != self.stamp {
            return Err(conflict());
        }
        Ok(())
    }

    pub(crate) fn inspect(&self, offset: u64, out: &mut [u8], cells: &mut Vec<crate::Cell>) {
        use crate::{Cell, Unavailable};
        let mut reader = self.reader.lock().unwrap();
        let file = &mut reader.file;
        let mut done = 0;
        while done < out.len() {
            let at = offset + done as u64;
            let n = (out.len() - done).min(4096 - at as usize % 4096);
            let result = file
                .seek(SeekFrom::Start(at))
                .and_then(|_| file.read(&mut out[..n]));
            match result {
                Ok(size) if size > 0 => {
                    cells.extend(out[..size].iter().copied().map(Cell::Byte));
                    done += size;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                result => {
                    let reason =
                        if result.is_err_and(|e| e.kind() == io::ErrorKind::PermissionDenied) {
                            Unavailable::Denied
                        } else {
                            Unavailable::ReadError
                        };
                    cells.resize(cells.len() + n, Cell::Unavailable(reason));
                    done += n;
                }
            }
        }
    }
    pub(crate) fn read_sample(&self, offset: u64, out: &mut [u8]) -> io::Result<()> {
        let mut reader = self.reader.lock().unwrap();
        reader.file.seek(SeekFrom::Start(offset))?;
        reader.file.read_exact(out)
    }
    pub(crate) fn read(&self, mut offset: u64, mut out: &mut [u8]) -> io::Result<()> {
        let mut reader = self.reader.lock().unwrap();
        // Streaming scans bypass the cache, preserving pages around the cursor.
        if out.len() >= PAGE {
            reader.file.seek(SeekFrom::Start(offset))?;
            return reader.file.read_exact(out);
        }
        while !out.is_empty() {
            let index = offset / PAGE as u64;
            let slot = (index % SLOTS as u64) as usize;
            if reader.pages[slot]
                .as_ref()
                .is_none_or(|page| page.index != index)
            {
                let start = index * PAGE as u64;
                let mut bytes = vec![0; (self.stamp.len - start).min(PAGE as u64) as usize];
                reader.file.seek(SeekFrom::Start(start))?;
                reader.file.read_exact(&mut bytes)?;
                reader.pages[slot] = Some(Page { index, bytes });
            }
            let bytes =
                &reader.pages[slot].as_ref().unwrap().bytes[(offset % PAGE as u64) as usize..];
            let n = out.len().min(bytes.len());
            out[..n].copy_from_slice(&bytes[..n]);
            offset += n as u64;
            out = &mut out[n..];
        }
        Ok(())
    }
}

fn conflict() -> io::Error {
    io::Error::other("Le fichier a changé sur le disque. Vérifiez la source avant de poursuivre.")
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Binding {
    pub path: PathBuf,
    stamp: Stamp,
}

impl Binding {
    pub fn open(path: &Path) -> io::Result<(Self, Arc<Disk>, bool)> {
        let path = path.canonicalize()?;
        let meta = path.metadata()?;
        Stamp::new(&meta)?;
        let disk = Disk::new(File::open(&path)?)?;
        let readonly =
            meta.permissions().readonly() || OpenOptions::new().write(true).open(&path).is_err();
        Ok((
            Self {
                path,
                stamp: disk.stamp.clone(),
            },
            disk,
            readonly,
        ))
    }

    pub fn change(&self) -> Option<DiskChange> {
        let current = Stamp::at(&self.path).ok().flatten();
        (current.as_ref() != Some(&self.stamp)).then_some(DiskChange(current))
    }

    pub fn changed(&self) -> bool {
        self.change().is_some()
    }
}

pub struct SavePlan {
    path: PathBuf,
    expected: Option<Stamp>,
    snapshot: Snapshot,
    disk: Option<Arc<Disk>>,
    revision: u64,
}

pub struct Saved {
    pub(crate) binding: Binding,
    pub(crate) revision: u64,
    pub(crate) data: Snapshot,
    pub(crate) disk: Arc<Disk>,
    pub backup: Option<PathBuf>,
}

impl SavePlan {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
    pub(crate) fn restrict(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
    }

    pub(crate) fn new(
        path: &Path,
        binding: Option<&Binding>,
        snapshot: Snapshot,
        disk: Option<Arc<Disk>>,
        revision: u64,
    ) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let path = if path.try_exists()? {
            path.canonicalize()?
        } else {
            path
        };
        let expected = Stamp::at(&path)?;
        if let Some(b) = binding
            && b.path == path
            && Some(&b.stamp) != expected.as_ref()
        {
            return Err(conflict());
        }
        if expected.is_some()
            && (path.metadata()?.permissions().readonly()
                || OpenOptions::new().write(true).open(&path).is_err())
        {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Destination en lecture seule",
            ));
        }
        Ok(Self {
            path,
            expected,
            snapshot,
            disk,
            revision,
        })
    }

    fn check(&self) -> io::Result<()> {
        if self.expected != Stamp::at(&self.path)? {
            return Err(conflict());
        }
        if let Some(d) = &self.disk {
            d.check()?;
        }
        self.snapshot.check_sources()
    }

    /// The callback returns false to abort before the atomic replacement.
    pub fn run(self, progress: impl FnMut(u64, u64) -> bool) -> io::Result<Saved> {
        self.write(false, progress)
    }
    pub fn run_with_options(
        self,
        backup: Option<&Backup>,
        preserve_modified: bool,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Saved> {
        let size = self.snapshot.len();
        let (copy, prefix) =
            self.backup(backup, |n, total| progress(n, total.saturating_add(size)))?;
        let mut saved = self.write(preserve_modified, |n, _| {
            progress(n.saturating_add(prefix), size.saturating_add(prefix))
        })?;
        saved.backup = copy;
        Ok(saved)
    }

    fn backup(
        &self,
        backup: Option<&Backup>,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<(Option<PathBuf>, u64)> {
        let (Some(backup), Some(original)) = (backup, &self.expected) else {
            return Ok((None, 0));
        };
        if backup.max_bytes.is_some_and(|max| original.len > max) {
            return Ok((None, 0));
        }
        self.check()?;
        let target = backup.destination(&self.path)?;
        let file = Disk::new(File::open(&self.path)?)?;
        if file.stamp != *original {
            return Err(conflict());
        }
        let plan = Self {
            path: target.clone(),
            expected: None,
            snapshot: snapshot(&file),
            disk: Some(file),
            revision: 0,
        };
        plan.write(false, progress)?;
        Ok((Some(target), original.len))
    }
    fn write(
        self,
        preserve_modified: bool,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Saved> {
        self.check()?;
        let mut tmp = NamedTempFile::new_in(self.path.parent().unwrap())?;
        let size = self.snapshot.len();
        let mut buf = vec![0; 1024 * 1024];
        let mut offset = 0;
        loop {
            if !progress(offset, size) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    "Enregistrement annulé",
                ));
            }
            if offset == size {
                break;
            }
            let n = (size - offset).min(buf.len() as u64) as usize;
            let block = &mut buf[..n];
            self.snapshot.read(offset, block)?;
            // Preserve large holes when saving sparse images.
            if block.chunks(8192).all(|c| c == &[0u8; 8192][..c.len()]) {
                tmp.seek(SeekFrom::Current(n as i64))?;
            } else {
                tmp.write_all(block)?;
            }
            offset += n as u64;
        }
        tmp.as_file().set_len(size)?;
        self.commit(tmp, size, preserve_modified)
    }

    fn commit(self, tmp: NamedTempFile, size: u64, preserve_modified: bool) -> io::Result<Saved> {
        if self.expected.is_some() {
            let mut perms = self.path.metadata()?.permissions();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                perms.set_mode(perms.mode() & 0o777);
            }
            tmp.as_file().set_permissions(perms)?;
        }
        if preserve_modified && let Some(original) = &self.expected {
            tmp.as_file().set_modified(original.time)?;
        }
        tmp.as_file().sync_all()?;
        let disk = Disk::new(tmp.reopen()?)?;
        if disk.stamp.len != size {
            return Err(io::Error::other("Taille écrite incorrecte"));
        }
        self.check()?;
        if self.expected.is_none() {
            tmp.persist_noclobber(&self.path)
        } else {
            tmp.persist(&self.path)
        }
        .map_err(|e| e.error)?;
        #[cfg(unix)]
        if let Ok(dir) = File::open(self.path.parent().unwrap()) {
            let _ = dir.sync_all();
        }
        Ok(Saved {
            binding: Binding {
                path: self.path,
                stamp: disk.stamp.clone(),
            },
            revision: self.revision,
            data: self.snapshot,
            disk,
            backup: None,
        })
    }
}

pub(crate) fn snapshot(disk: &Arc<Disk>) -> Snapshot {
    Snapshot::file(disk.clone(), disk.stamp.len)
}

/// Write a generated stream atomically with the same destination checks as a document save.
pub struct Output(SavePlan);
impl Output {
    pub fn new(path: impl AsRef<Path>) -> io::Result<Self> {
        Ok(Self(SavePlan::new(
            path.as_ref(),
            None,
            Snapshot::default(),
            None,
            0,
        )?))
    }
    pub fn write(
        self,
        backup: Option<&Backup>,
        preserve_modified: bool,
        mut progress: impl FnMut(u64, u64) -> bool,
        produce: impl FnOnce(&mut dyn Write, &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()>,
    ) -> io::Result<Option<PathBuf>> {
        let plan = self.0;
        plan.check()?;
        let mut tmp = NamedTempFile::new_in(plan.path.parent().unwrap())?;
        {
            let mut out = io::BufWriter::new(tmp.as_file_mut());
            produce(&mut out, &mut progress)?;
            out.flush()?;
        }
        let size = tmp.as_file().metadata()?.len();
        let (copy, _) = plan.backup(backup, |_, _| progress(1, 1))?;
        if !progress(1, 1) {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "Export annulé"));
        }
        plan.commit(tmp, size, preserve_modified)?;
        Ok(copy)
    }
}
