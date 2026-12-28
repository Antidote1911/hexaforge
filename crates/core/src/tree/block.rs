//! A device is a live read-only source. Keep a single handle for its lifetime,
//! perform sector-aligned reads and never retain old sectors across requests.
use super::{Snapshot, Source};
use crate::language::tr;
use crate::{Access, Cell, Document, Unavailable};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    sync::{Arc, Mutex},
};

const CHUNK: usize = 1 << 20;
pub(super) struct Reader {
    handle: Mutex<(File, Vec<u8>)>,
    sector: usize,
}

impl Document {
    /// The caller obtains a read-only handle and verifies its device identity.
    /// This document cannot be unlocked, resized or saved over a device.
    pub fn read_device(file: File, len: u64, sector: usize) -> io::Result<Self> {
        if !(128..=65536).contains(&sector)
            || !sector.is_power_of_two()
            || len == 0
            || !len.is_multiple_of(sector as u64)
        {
            return Err(io::Error::other(tr(
                "Taille de support ou de secteur invalide",
            )));
        }
        let reader = Reader {
            handle: Mutex::new((file, Vec::new())),
            sector,
        };
        let data = Snapshot::leaf(Source::Block(Arc::new(reader)), 0, len);
        let mut access = Access::ReadOnly.capabilities();
        access.save_as = false;
        Self::from_source(data, access)
    }
}

impl Reader {
    pub(super) fn read(&self, mut offset: u64, mut out: &mut [u8]) -> io::Result<()> {
        let mut state = self
            .handle
            .lock()
            .map_err(|_| io::Error::other(tr("Lecture du support interrompue")))?;
        let (file, storage) = &mut *state;
        while !out.is_empty() {
            let skip = (offset % self.sector as u64) as usize;
            let take = out.len().min(CHUNK - skip);
            let aligned = (skip + take).next_multiple_of(self.sector);
            if storage.len() < aligned + self.sector {
                storage.resize(aligned + self.sector, 0);
            }
            let start = storage.as_ptr().align_offset(self.sector);
            let buf = &mut storage[start..start + aligned];
            file.seek(SeekFrom::Start(offset - skip as u64))?;
            file.read_exact(buf)?;
            out[..take].copy_from_slice(&buf[skip..skip + take]);
            out = &mut out[take..];
            offset += take as u64;
        }
        Ok(())
    }
    pub(super) fn inspect(&self, mut offset: u64, mut buf: &mut [u8], cells: &mut Vec<Cell>) {
        while !buf.is_empty() {
            let n = buf
                .len()
                .min(self.sector - (offset % self.sector as u64) as usize);
            match self.read(offset, &mut buf[..n]) {
                Ok(()) => cells.extend(buf[..n].iter().copied().map(Cell::Byte)),
                Err(error) => {
                    let reason = if error.kind() == io::ErrorKind::PermissionDenied {
                        Unavailable::Denied
                    } else {
                        Unavailable::ReadError
                    };
                    cells.resize(cells.len() + n, Cell::Unavailable(reason));
                }
            }
            offset += n as u64;
            buf = &mut buf[n..];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SourceKind;
    use std::fs;
    #[test]
    fn unaligned_access_and_raw_images_preserve_exact_bytes() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("support.img");
        let raw: Vec<_> = (0..CHUNK + 8192).map(|i| (i % 251) as u8).collect();
        fs::write(&path, &raw)?;
        for sector in [512, 4096] {
            let mut doc = Document::read_device(File::open(&path)?, raw.len() as u64, sector)?;
            assert_eq!(doc.source_kind(), SourceKind::Live);
            assert!(!doc.capabilities().editable() && !doc.capabilities().save_as);
            assert!(doc.replace(0..1, vec![42], "essai").is_err());
            assert!(doc.save_plan(&path).is_err());
            let image = d.path().join(format!("plage-{sector}.img"));
            let end = doc.len() - 5;
            assert_eq!(doc.snapshot().slice(511..end)?, &raw[511..raw.len() - 5]);
            doc.snapshot().image(&image, 511..end, |_, _| true)?;
            assert_eq!(fs::read(&image)?, &raw[511..raw.len() - 5]);
            assert!(doc.snapshot().image(&image, 0..10, |_, _| true).is_err());
            assert_eq!(fs::read(&image)?, &raw[511..raw.len() - 5]);
            assert!(!doc.dirty());
        }
        assert_eq!(fs::read(&path)?, raw);
        Ok(())
    }
    #[test]
    fn failed_sectors_are_never_replaced_by_zeroes_in_an_image() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("support.img");
        let output = dir.path().join("plage.img");
        fs::write(&path, [11; 512])?;
        assert!(Document::read_device(File::open(&path)?, 513, 512).is_err());
        assert!(Document::read_device(File::open(&path)?, 512, 0).is_err());
        let doc = Document::read_device(File::open(&path)?, 1024, 512)?;
        assert_eq!(
            doc.snapshot().inspect(510..514)?,
            vec![
                Cell::Byte(11),
                Cell::Byte(11),
                Cell::Unavailable(Unavailable::ReadError),
                Cell::Unavailable(Unavailable::ReadError)
            ]
        );
        assert!(doc.snapshot().image(&output, 0..1024, |_, _| true).is_err());
        assert!(!output.exists());
        assert!(doc.snapshot().image(&output, 0..512, |_, _| false).is_err());
        assert!(!output.exists());
        assert!(
            doc.snapshot()
                .image(&output, 512..512, |_, _| true)
                .is_err()
        );
        assert!(
            doc.snapshot()
                .image(&output, 511..1025, |_, _| true)
                .is_err()
        );
        Ok(())
    }
}
