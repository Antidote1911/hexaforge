//! Hash the original stream as it arrives. A live source may change between
//! reads, and a generated export cannot always be replayed.
use super::{Stamp, conflict};
use crate::Snapshot;
use crate::language::tr;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const BLOCK: usize = 1024 * 1024;

pub(super) struct StagedFile {
    tmp: NamedTempFile,
    hash: Sha256,
    len: u64,
}

impl StagedFile {
    pub(super) fn new(destination: &Path) -> io::Result<Self> {
        Ok(Self {
            tmp: NamedTempFile::new_in(destination.parent().unwrap())?,
            hash: Sha256::new(),
            len: 0,
        })
    }

    pub(super) fn write_snapshot(
        &mut self,
        snapshot: &Snapshot,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        let size = snapshot.len();
        let mut buf = vec![0; size.min(BLOCK as u64) as usize];
        while self.len < size {
            check_progress(progress(self.len, size))?;
            let n = (size - self.len).min(BLOCK as u64) as usize;
            let block = &mut buf[..n];
            snapshot.read(self.len, block)?;
            // Sparse holes still contribute their logical zero bytes to the hash.
            if block.chunks(8192).all(|c| c == &[0u8; 8192][..c.len()]) {
                self.tmp.seek(SeekFrom::Current(n as i64))?;
                self.record(block);
            } else {
                self.write_all(block)?;
            }
        }
        self.tmp.as_file().set_len(size)
    }

    fn record(&mut self, bytes: &[u8]) {
        self.hash.update(bytes);
        self.len += bytes.len() as u64;
    }

    pub(super) fn verify(
        self,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<(NamedTempFile, File)> {
        check_progress(progress(0, self.len))?;
        self.tmp.as_file().sync_all()?;
        let mut file = self.tmp.reopen()?;
        let stamp = Stamp::new(&file.metadata()?)?;
        if stamp.len != self.len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                tr("Taille écrite incorrecte"),
            ));
        }
        let mut hash = Sha256::new();
        let mut buf = vec![0; self.len.min(BLOCK as u64) as usize];
        let mut offset = 0;
        while offset < self.len {
            let n = (self.len - offset).min(BLOCK as u64) as usize;
            file.read_exact(&mut buf[..n])?;
            hash.update(&buf[..n]);
            offset += n as u64;
            check_progress(progress(offset, self.len))?;
        }
        if hash.finalize() != self.hash.finalize() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                tr("Le contenu relu diffère des données à enregistrer"),
            ));
        }
        // Also detect a replacement or a write to an already verified block.
        if Stamp::at(self.tmp.path())? != Some(stamp) {
            return Err(conflict());
        }
        Ok((self.tmp, file))
    }
}

impl Write for StagedFile {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.tmp.write(buf)?;
        self.record(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.tmp.flush()
    }
}

fn check_progress(proceed: bool) -> io::Result<()> {
    if proceed {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Enregistrement annulé"),
        ))
    }
}
