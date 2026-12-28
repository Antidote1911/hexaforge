//! A journal holds the bytes introduced by edits. Unmodified spans stay on
//! the original backing file. Journal reads never write back to that file.
use super::{Access, Binding, Disk, Document, Edit, Snapshot, Version, storage};
use crate::language::tr;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufReader, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};

const MAGIC: &[u8; 8] = b"HFRJ\0\0\0\x01";
const HEADER_LIMIT: u32 = 65536;
const RECORD: u64 = 25;
const LABELS: &[&str] = &[
    "Modification restaurée",
    "Saisie hexadécimale",
    "Saisie de texte",
    "Collage",
    "Suppression",
    "Inversion d’un bit",
    "Édition dans l’inspecteur",
    "Remplacement",
    "Remplacer tout",
    "Remplissage",
    "Insertion",
    "Redimensionnement",
    "Insertion de fichier",
    "Écrasement par fichier",
    "Saisie numérique",
    "Fusion A vers B",
    "Fusion B vers A",
    "Correctif IPS",
    "Correctif IPS32",
    "Importer les différences",
    "Opération numérique",
    "Conversion de texte",
    "Duplication",
    "Déplacement de lignes",
    "Transformation du texte",
];
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        tr("Journal incomplet ou endommagé"),
    )
}
fn conflict() -> io::Error {
    io::Error::other(tr(
        "Le fichier d’origine a changé. La restauration est suspendue.",
    ))
}

#[derive(Clone)]
struct Change {
    edit: Edit,
    source: Snapshot,
    period: Option<u32>,
}
impl Change {
    fn new(edit: Edit, source: &Snapshot) -> Self {
        Self {
            edit,
            source: source.clone(),
            period: source.period(edit.offset, edit.added),
        }
    }
}
#[derive(Default, Clone)]
pub(crate) struct Base {
    // When the saved revision is abandoned by branching, keep only the
    // reverse edits needed to reach the common ancestor from disk.
    anchor: usize,
    prefix: Vec<Change>,
}
#[derive(Serialize, Deserialize)]
pub struct Info {
    original: Option<Binding>,
    pub title: String,
    pub cursor: u64,
    pub locked: bool,
    pub big: bool,
    #[serde(default)]
    pub base: u64,
    prefix: usize,
    count: usize,
    current: usize,
    checkpoint: Option<usize>,
    initial_len: u64,
}
impl Info {
    pub fn path(&self) -> Option<&Path> {
        self.original.as_ref().map(|b| b.path.as_path())
    }
    pub fn changed(&self) -> bool {
        self.original.as_ref().is_some_and(Binding::changed)
    }
    pub fn steps(&self) -> usize {
        self.current
    }
}
pub struct Plan {
    info: Info,
    changes: Vec<Change>,
    initial: Snapshot,
}
impl Document {
    fn rewind(&self, base: &mut Base) {
        while base.anchor > self.index {
            let edit = self.history[base.anchor].edit.unwrap();
            base.anchor -= 1;
            let inverse = Edit {
                removed: edit.added,
                added: edit.removed,
                ..edit
            };
            base.prefix
                .push(Change::new(inverse, &self.history[base.anchor].bytes));
        }
    }
    pub(super) fn before_branch(&mut self) {
        if self.index < self.recovery.anchor {
            let mut base = std::mem::take(&mut self.recovery);
            self.rewind(&mut base);
            self.recovery = base;
        }
    }
    pub(super) fn reset_recovery(&mut self) {
        self.recovery = Base::default();
        if let Some(i) = self
            .history
            .iter()
            .position(|v| v.revision == self.saved_revision)
        {
            self.recovery.anchor = i;
        } else {
            // A background save may finish after another branch was created.
            let initial = &self.history[0].bytes;
            self.recovery.prefix.push(Change::new(
                Edit {
                    label: LABELS[0],
                    offset: 0,
                    removed: self.saved_bytes.len(),
                    added: initial.len(),
                },
                initial,
            ));
        }
    }

    pub fn recovery_plan(&self, title: String, cursor: u64, big: bool) -> io::Result<Plan> {
        if self.snapshot().has_gaps() || !self.dirty() {
            return Err(io::Error::other(tr("Aucune modification à protéger")));
        }
        let mut base = self.recovery.clone();
        self.rewind(&mut base);
        let prefix = base.prefix.len();
        let mut changes = base.prefix;
        let history = &self.history[base.anchor..];
        changes.extend(
            history
                .iter()
                .skip(1)
                .map(|v| Change::new(v.edit.unwrap(), &v.bytes)),
        );
        let initial = if self.binding.is_none() {
            self.saved_bytes.clone()
        } else {
            Snapshot::default()
        };
        let info = Info {
            base: 0,
            original: self.binding.clone(),
            title,
            cursor,
            big,
            locked: self.locked,
            prefix,
            count: changes.len(),
            current: self.index - base.anchor,
            checkpoint: history
                .iter()
                .position(|v| v.revision == self.saved_revision),
            initial_len: initial.len(),
        };
        Ok(Plan {
            info,
            changes,
            initial,
        })
    }
}
impl Plan {
    pub fn with_address_base(mut self, base: u64) -> Self {
        self.info.base = base;
        self
    }
    pub fn write(
        self,
        file: &mut File,
        max_bytes: u64,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        if self.info.changed() {
            return Err(conflict());
        }
        let header = serde_json::to_vec(&self.info)?;
        if header.len() > HEADER_LIMIT as usize {
            return Err(invalid());
        }
        let mut size = 16 + header.len() as u64 + self.initial.len();
        for change in &self.changes {
            size = size
                .checked_add(RECORD)
                .and_then(|n| {
                    n.checked_add(change.period.map_or(change.edit.added, |p| 4 + p as u64))
                })
                .ok_or_else(invalid)?;
        }
        if size > max_bytes {
            return Err(io::Error::other(tr(
                "Journal trop volumineux pour la limite configurée",
            )));
        }
        file.rewind()?;
        file.set_len(0)?;
        let mut out = BufWriter::new(file);
        let mut hash = crc32fast::Hasher::new();
        let mut done = 0;
        let mut write = |bytes: &[u8]| -> io::Result<()> {
            if !progress(done, size) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Journal annulé"),
                ));
            }
            out.write_all(bytes)?;
            hash.update(bytes);
            done += bytes.len() as u64;
            Ok(())
        };
        write(MAGIC)?;
        write(&(header.len() as u32).to_le_bytes())?;
        write(&header)?;
        let mut buf = vec![0; 256 * 1024];
        for i in 0..=self.changes.len() {
            let (source, mut start, mut left) = if i == 0 {
                (&self.initial, 0, self.initial.len())
            } else {
                let change = &self.changes[i - 1];
                let e = change.edit;
                let label = LABELS.iter().position(|&s| s == e.label).unwrap_or(0) as u8;
                write(&[label | if change.period.is_some() { 0x80 } else { 0 }])?;
                write(&e.offset.to_le_bytes())?;
                write(&e.removed.to_le_bytes())?;
                write(&e.added.to_le_bytes())?;
                let size = if let Some(period) = change.period {
                    write(&period.to_le_bytes())?;
                    period as u64
                } else {
                    e.added
                };
                (&change.source, e.offset, size)
            };
            let portion = source.subrange(start..start + left)?;
            portion.check_sources()?;
            while left != 0 {
                let n = left.min(buf.len() as u64) as usize;
                source.read(start, &mut buf[..n])?;
                write(&buf[..n])?;
                start += n as u64;
                left -= n as u64;
            }
            portion.check_sources()?;
        }
        if self.info.changed() {
            return Err(conflict());
        }
        out.write_all(&hash.finalize().to_le_bytes())?;
        out.flush()?;
        out.get_ref().sync_all()?;
        if !progress(size, size) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Journal annulé"),
            ));
        }
        Ok(())
    }
}
fn read<const N: usize>(r: &mut impl Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    r.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub fn inspect(file: &mut File) -> io::Result<Info> {
    file.rewind()?;
    if &read::<8>(file)? != MAGIC {
        return Err(invalid());
    }
    let length = u32::from_le_bytes(read(file)?);
    if length > HEADER_LIMIT {
        return Err(invalid());
    }
    let mut header = vec![0; length as usize];
    file.read_exact(&mut header)?;
    let info: Info = serde_json::from_slice(&header)?;
    if info.prefix > info.count
        || info.current > info.count - info.prefix
        || info
            .checkpoint
            .is_some_and(|i| i > info.count - info.prefix)
        || info.original.is_some() && info.initial_len != 0
        || info.path().is_some_and(|p| !p.is_absolute())
    {
        return Err(invalid());
    }
    Ok(info)
}

pub fn restore(
    file: &mut File,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<(Info, Document)> {
    let size = file.metadata()?.len().checked_sub(4).ok_or_else(invalid)?;
    file.rewind()?;
    let mut hash = crc32fast::Hasher::new();
    let mut buf = vec![0; 256 * 1024];
    let mut pos = 0;
    while pos < size {
        if !progress(pos, size) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = (size - pos).min(buf.len() as u64) as usize;
        file.read_exact(&mut buf[..n])?;
        hash.update(&buf[..n]);
        pos += n as u64;
    }
    if u32::from_le_bytes(read(file)?) != hash.finalize() {
        return Err(invalid());
    }
    let info = inspect(file)?;
    if info.changed() {
        return Err(conflict());
    }
    let mut pos = file.stream_position()?;
    let available = size
        .checked_sub(pos)
        .and_then(|n| n.checked_sub(info.initial_len))
        .ok_or_else(invalid)?;
    if (info.count as u64) > available / RECORD {
        return Err(invalid());
    }
    // Reference the payload directly. A large insertion doesn't require a
    // second in-memory copy, and the handle survives journal rotation.
    let journal = storage::snapshot(&Disk::new(file.try_clone()?)?);
    let mut doc = if let Some(path) = info.path() {
        let doc = Document::open(path)?;
        if doc.binding != info.original {
            return Err(conflict());
        }
        doc
    } else {
        let initial = journal.subrange(pos..pos + info.initial_len)?;
        pos += info.initial_len;
        Document::from_source(initial, Access::Resizable.capabilities())?
    };
    file.seek(SeekFrom::Start(pos))?;
    let mut input = BufReader::new(file);
    for i in 0..info.count {
        if i % 1024 == 0 && !progress(pos, size) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let tag = read::<1>(&mut input)?[0];
        let label = *LABELS.get((tag & 0x7f) as usize).ok_or_else(invalid)?;
        let offset = u64::from_le_bytes(read(&mut input)?);
        let removed = u64::from_le_bytes(read(&mut input)?);
        let added = u64::from_le_bytes(read(&mut input)?);
        pos = pos.checked_add(RECORD).ok_or_else(invalid)?;
        let (data, end) = if tag & 0x80 != 0 {
            let n = u32::from_le_bytes(read(&mut input)?) as u64;
            let end = pos
                .checked_add(4 + n)
                .filter(|&end| end <= size)
                .ok_or_else(invalid)?;
            if n == 0 || n >= added || n > 1 << 20 {
                return Err(invalid());
            }
            let mut seed = vec![0; n as usize];
            input.read_exact(&mut seed)?;
            (Snapshot::repeated(seed, added)?, end)
        } else {
            let end = pos
                .checked_add(added)
                .filter(|&n| n <= size)
                .ok_or_else(invalid)?;
            if added != 0 {
                input.seek_relative(i64::try_from(added).map_err(|_| invalid())?)?;
            }
            (journal.subrange(pos..end)?, end)
        };
        let range = offset..offset.checked_add(removed).ok_or_else(invalid)?;
        let bytes = doc.snapshot().replace(range, data)?;
        let edit = Edit {
            label,
            offset,
            removed,
            added,
        };
        if i < info.prefix {
            doc.recovery.prefix.push(Change::new(edit, &bytes));
            doc.history[0].bytes = bytes;
        } else {
            let disk = doc.current().disk.clone();
            doc.history.push(Version {
                position_map: None,
                pins: Default::default(),
                revision: doc.next_revision,
                bytes,
                disk,
                edit: Some(edit),
            });
            doc.next_revision += 1;
            doc.index += 1;
        }
        pos = end;
    }
    if pos != size {
        return Err(invalid());
    }
    if info.changed() {
        return Err(conflict());
    }
    doc.saved_revision = info.checkpoint.map_or(u64::MAX, |i| i as u64);
    doc.index = info.current;
    doc.set_locked(info.locked);
    if !doc.dirty() {
        return Err(invalid());
    }
    if !progress(size, size) {
        return Err(io::ErrorKind::Interrupted.into());
    }
    Ok((info, doc))
}
