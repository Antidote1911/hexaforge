//! Shared memory budget for staged edits. Larger blocks live in private,
//! anonymous temporary files until the last undo entry lets go of them.
use crate::language::tr;
use crate::{
    Snapshot,
    storage::{self, Binding, Disk},
};
use std::{
    io::{self, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Default, Clone)]
pub struct Cache(Arc<AtomicU64>);

pub(crate) struct Resident {
    pub bytes: Vec<u8>,
    budget: Cache,
    reserved: u64,
}
impl Drop for Resident {
    fn drop(&mut self) {
        self.budget.0.fetch_sub(self.reserved, Ordering::Relaxed);
    }
}
pub enum Input<'a> {
    Random(u64),
    File(&'a Path),
}

impl Cache {
    pub fn used(&self) -> u64 {
        self.0.load(Ordering::Relaxed)
    }
    fn reserve(&self, size: u64, limit: u64) -> Option<Resident> {
        let n = usize::try_from(size).ok()?;
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                used.checked_add(size).filter(|&n| n <= limit)
            })
            .ok()?;
        let mut item = Resident {
            bytes: vec![],
            budget: self.clone(),
            reserved: size,
        };
        item.bytes.try_reserve_exact(n).ok()?;
        Some(item)
    }
    pub fn stage(
        &self,
        input: Input<'_>,
        limit: u64,
        dir: Option<&Path>,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Snapshot> {
        let (size, disk) = match input {
            Input::Random(size) => (size, None),
            Input::File(path) => {
                let (binding, disk, _) = Binding::open(path)?;
                let size = storage::snapshot(&disk).len();
                (size, Some((binding, disk)))
            }
        };
        self.generate(size, limit, dir, |output| {
            let mut block = vec![0; size.min(1 << 20) as usize];
            let mut pos = 0;
            loop {
                if !progress(pos, size) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Préparation annulée"),
                    ));
                }
                if pos == size {
                    break;
                }
                let n = (size - pos).min(block.len() as u64) as usize;
                let bytes = &mut block[..n];
                match &disk {
                    Some((_, disk)) => disk.read(pos, bytes)?,
                    None => getrandom::fill(bytes).map_err(|e| io::Error::other(e.to_string()))?,
                }
                output.write_all(bytes)?;
                pos += n as u64;
            }
            if let Some((binding, disk)) = disk {
                disk.check()?;
                if binding.changed() {
                    return Err(io::Error::other(tr(
                        "Le fichier à insérer a changé pendant la lecture",
                    )));
                }
            }
            Ok(())
        })
    }

    /// Build an immutable snapshot with an exact size, spilling to a private
    /// temporary file if the shared memory budget is exhausted.
    pub fn generate(
        &self,
        size: u64,
        limit: u64,
        dir: Option<&Path>,
        write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
    ) -> io::Result<Snapshot> {
        let mismatch = || io::Error::other(tr("Taille du bloc généré incorrecte"));
        if let Some(mut memory) = self.reserve(size, limit) {
            write(&mut memory.bytes)?;
            if memory.bytes.len() as u64 != size {
                return Err(mismatch());
            }
            return Ok(Snapshot::resident(memory));
        }
        let mut file = if let Some(dir) = dir {
            tempfile::tempfile_in(dir)?
        } else {
            tempfile::tempfile()?
        };
        {
            let mut buffered = io::BufWriter::with_capacity(1 << 20, &mut file);
            write(&mut buffered)?;
            buffered.flush()?;
        }
        if file.metadata()?.len() != size {
            return Err(mismatch());
        }
        file.sync_data()?;
        Ok(storage::snapshot(&Disk::new(file)?))
    }
}
