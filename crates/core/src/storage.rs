mod staged;

use crate::language::tr;
use crate::{Snapshot, backup::Backup};
use staged::StagedFile;
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};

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
    metadata: Metadata,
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
            return Err(io::Error::other(tr("Sélectionnez un fichier ordinaire")));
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
        let metadata = file.metadata()?;
        let stamp = Stamp::new(&metadata)?;
        Ok(Arc::new(Self {
            stamp,
            metadata,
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
    io::Error::other(tr(
        "Le fichier a changé sur le disque. Vérifiez la source avant de poursuivre.",
    ))
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Binding {
    pub path: PathBuf,
    stamp: Stamp,
}

impl Binding {
    pub(crate) fn metadata<'a>(&self, disk: &'a Disk) -> Option<&'a Metadata> {
        (self.stamp == disk.stamp).then_some(&disk.metadata)
    }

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

fn writable_permissions(path: &Path) -> io::Result<fs::Permissions> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() {
        return Err(conflict());
    }
    let perms = meta.permissions();
    if perms.readonly() || OpenOptions::new().write(true).open(path).is_err() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            tr("Destination en lecture seule"),
        ));
    }
    Ok(perms)
}

impl SavePlan {
    /// Require a new destination. The commit will also reject a file created
    /// between planning and publication.
    pub fn require_new(self) -> io::Result<Self> {
        if self.expected.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                tr("Choisissez un nouveau nom de fichier"),
            ));
        }
        Ok(self)
    }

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
        if expected.is_some() {
            writable_permissions(&path)?;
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

    /// Return false to abort before the atomic replacement. Writing and
    /// verification each account for half of the document's logical size.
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
        let mut staged = StagedFile::new(&self.path)?;
        staged.write_snapshot(&self.snapshot, |n, total| progress(n / 2, total))?;
        self.commit(staged, preserve_modified, |n, total| {
            progress(total.midpoint(n), total)
        })
    }

    fn commit(
        self,
        staged: StagedFile,
        preserve_modified: bool,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Saved> {
        let (tmp, file) = staged.verify(progress)?;
        if let Some(original) = &self.expected {
            // Keep the temporary private during verification and recheck write
            // access in case the destination became read-only in the meantime.
            let perms = writable_permissions(&self.path)?;
            #[cfg(unix)]
            let perms = {
                use std::os::unix::fs::PermissionsExt;
                fs::Permissions::from_mode(perms.mode() & 0o777)
            };
            tmp.as_file().set_permissions(perms)?;
            if preserve_modified {
                tmp.as_file().set_modified(original.time)?;
            }
            tmp.as_file().sync_all()?;
        }
        let disk = Disk::new(file)?;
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

impl Snapshot {
    /// Publish an exact byte range as a new raw image. A failed read or a
    /// canceled job leaves no partial destination or document checkpoint.
    pub fn image(
        &self,
        path: impl AsRef<Path>,
        range: std::ops::Range<u64>,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        if range.is_empty() {
            return Err(io::Error::other(tr("Plage d’image vide")));
        }
        let data = self.subrange(range)?;
        if data.has_gaps() {
            return Err(io::Error::other(tr(
                "Une image exige une plage entièrement lisible",
            )));
        }
        SavePlan::new(path.as_ref(), None, data, None, 0)?
            .require_new()?
            .run(progress)?;
        Ok(())
    }

    /// Open a regular file for reading without probing write access or
    /// creating any document state. Reads use the usual bounded disk cache.
    pub fn open_read_only(path: impl AsRef<Path>) -> io::Result<Self> {
        let path = path.as_ref();
        Stamp::new(&path.metadata()?)?;
        Ok(snapshot(&Disk::new(File::open(path)?)?))
    }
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
        let mut staged = StagedFile::new(&plan.path)?;
        {
            let mut out = io::BufWriter::new(&mut staged);
            produce(&mut out, &mut |n, total| {
                progress(n, total.max(1).saturating_mul(2))
            })?;
            out.flush()?;
        }
        let (copy, _) = plan.backup(backup, |_, _| progress(1, 2))?;
        plan.commit(staged, preserve_modified, |n, total| {
            if n == total {
                progress(1, 1)
            } else {
                progress(total.saturating_add(n), total.saturating_mul(2))
            }
        })?;
        Ok(copy)
    }
}
