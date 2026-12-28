//! Binary documents with immutable snapshots, branching undo history and atomic saves.
pub mod charset;
pub mod checksum;
pub mod comparison;
pub mod ebcdic;
pub mod language;
pub mod patch;
mod pins;
mod preload;
mod rename;
pub use pins::PositionMap;
pub use preload::{Loaded, Preload};
pub use rename::move_new;
pub mod records;
pub mod recovery;
pub mod scratch;
mod source;
pub mod statistics;
mod storage;
pub use source::{Cell, SourceKind, Unavailable};
mod tree;

pub use storage::{DiskChange, Output, SavePlan, Saved};
pub use tree::Snapshot;

use crate::language::tr;
use std::{io, ops::Range, path::Path, sync::Arc};
use storage::{Binding, Disk};

mod access;
pub mod backup;
pub use access::{Access, Capabilities};

#[derive(Clone, Copy, Debug)]
pub struct Edit {
    pub label: &'static str,
    pub offset: u64,
    pub removed: u64,
    pub added: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct HistoryStep {
    pub revision: u64,
    pub edit: Option<Edit>,
    pub saved: bool,
}

struct Version {
    position_map: Option<Arc<dyn PositionMap>>,
    pins: [Option<u64>; 2],
    revision: u64,
    bytes: Snapshot,
    disk: Option<Arc<Disk>>,
    edit: Option<Edit>,
}

pub struct Document {
    live: bool,
    binding: Option<Binding>,
    history: Vec<Version>,
    index: usize,
    next_revision: u64,
    saved_revision: u64,
    saved_bytes: Snapshot,
    capabilities: Capabilities,
    locked: bool,
    recovery: recovery::Base,
}

impl Default for Document {
    fn default() -> Self {
        Self::from_bytes(Vec::new(), Access::Resizable)
    }
}

impl Document {
    fn initial(
        bytes: Snapshot,
        disk: Option<Arc<Disk>>,
        binding: Option<Binding>,
        capabilities: Capabilities,
    ) -> Self {
        Self {
            live: false,
            binding,
            capabilities,
            locked: false,
            recovery: recovery::Base::default(),
            saved_bytes: bytes.clone(),
            history: vec![Version {
                position_map: None,
                pins: Default::default(),
                revision: 0,
                bytes,
                disk,
                edit: None,
            }],
            index: 0,
            next_revision: 1,
            saved_revision: 0,
        }
    }

    pub fn from_bytes(bytes: Vec<u8>, access: Access) -> Self {
        Self::initial(Snapshot::bytes(bytes), None, None, access.capabilities())
    }

    pub fn from_source(bytes: Snapshot, capabilities: Capabilities) -> io::Result<Self> {
        if !capabilities.read {
            return Err(access::denied(tr("Lecture interdite sur cette source")));
        }
        if bytes.has_gaps()
            && (capabilities.editable() || capabilities.save || capabilities.save_as)
        {
            return Err(access::denied(tr(
                "Les espaces discontinus sont en lecture seule et sans export brut",
            )));
        }
        Ok(Self::initial(bytes, None, None, capabilities))
    }

    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        let (binding, disk, readonly) = Binding::open(path.as_ref())?;
        let access = if readonly {
            Access::ReadOnly
        } else {
            Access::Resizable
        };
        Ok(Self::initial(
            storage::snapshot(&disk),
            Some(disk),
            Some(binding),
            access.capabilities(),
        ))
    }

    fn current(&self) -> &Version {
        &self.history[self.index]
    }
    pub fn path(&self) -> Option<&Path> {
        self.binding.as_ref().map(|b| b.path.as_path())
    }
    /// File information captured when this version was opened, without new I/O.
    pub fn file_metadata(&self) -> Option<&std::fs::Metadata> {
        self.binding
            .as_ref()?
            .metadata(self.current().disk.as_deref()?)
    }
    pub fn capabilities(&self) -> Capabilities {
        if self.live {
            Capabilities {
                save_as: false,
                ..Access::ReadOnly.capabilities()
            }
        } else if self.locked {
            Capabilities {
                save_as: self.capabilities.save_as,
                ..Access::ReadOnly.capabilities()
            }
        } else {
            self.capabilities
        }
    }
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }
    pub fn locked(&self) -> bool {
        self.locked
    }
    pub fn can_lock(&self) -> bool {
        !self.live && self.capabilities.editable()
    }
    pub fn history_index(&self) -> usize {
        self.index
    }
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
    /// Validate a proposed move in history without changing the active revision.
    pub fn history_snapshot(&self, index: usize) -> Option<&Snapshot> {
        self.history.get(index).map(|version| &version.bytes)
    }
    pub fn history_step(&self, index: usize) -> Option<HistoryStep> {
        let v = self.history.get(index)?;
        Some(HistoryStep {
            edit: v.edit,
            revision: v.revision,
            saved: v.revision == self.saved_revision,
        })
    }
    pub fn restore(&mut self, index: usize) -> io::Result<()> {
        if self.locked {
            return Err(access::denied(tr("Document verrouillé")));
        }
        if index >= self.history.len() {
            return Err(io::Error::other(tr("Version introuvable")));
        }
        self.index = index;
        Ok(())
    }
    pub fn snapshot(&self) -> &Snapshot {
        &self.current().bytes
    }
    pub fn saved(&self) -> &Snapshot {
        &self.saved_bytes
    }
    pub fn len(&self) -> u64 {
        self.snapshot().len()
    }
    pub fn is_empty(&self) -> bool {
        self.snapshot().is_empty()
    }
    pub fn revision(&self) -> u64 {
        self.current().revision
    }
    pub fn dirty(&self) -> bool {
        self.revision() != self.saved_revision
    }
    /// Record a verified external write on an unbound, editable document.
    /// A later edit can remain active while the submitted revision becomes
    /// the checkpoint for undo and for the provider's next comparison.
    pub fn finish_publication(&mut self, revision: u64, data: Snapshot) -> io::Result<()> {
        if self.binding.is_some()
            || self.live
            || !self.capabilities.save
            || !self
                .history
                .iter()
                .any(|v| v.revision == revision && v.bytes.same_root(&data))
        {
            return Err(io::Error::other(tr(
                "La version transmise n’est plus dans l’historique",
            )));
        }
        self.saved_revision = revision;
        self.saved_bytes = data;
        self.reset_recovery();
        Ok(())
    }
    pub fn disk_change(&self) -> Option<DiskChange> {
        self.binding.as_ref().and_then(Binding::change)
    }
    pub fn changed_on_disk(&self) -> bool {
        self.binding.as_ref().is_some_and(Binding::changed)
    }
    /// Étendue remplacée entre un instantané voisin et la révision active.
    pub fn transition_from(&self, source: &Snapshot) -> Option<Edit> {
        if self.index > 0 && self.history[self.index - 1].bytes.same_root(source) {
            return self.undo_edit();
        }
        let next = self.history.get(self.index + 1)?;
        if !next.bytes.same_root(source) {
            return None;
        }
        let e = next.edit?;
        Some(Edit {
            removed: e.added,
            added: e.removed,
            ..e
        })
    }
    pub fn undo_edit(&self) -> Option<Edit> {
        self.current().edit
    }
    pub fn redo_edit(&self) -> Option<Edit> {
        self.history.get(self.index + 1)?.edit
    }

    pub fn replace(
        &mut self,
        range: Range<u64>,
        data: Vec<u8>,
        label: &'static str,
    ) -> io::Result<()> {
        self.replace_snapshot(range, Snapshot::bytes(data), label)
    }

    pub fn replace_snapshot(
        &mut self,
        range: Range<u64>,
        data: Snapshot,
        label: &'static str,
    ) -> io::Result<()> {
        self.replace_mapped(range, data, label, None)
    }
    /// A composite edit can supply the exact movement of its internal offsets.
    pub fn replace_mapped(
        &mut self,
        range: Range<u64>,
        data: Snapshot,
        label: &'static str,
        position_map: Option<Arc<dyn PositionMap>>,
    ) -> io::Result<()> {
        if data.has_gaps() {
            return Err(io::Error::other(tr(
                "Impossible d’insérer une plage discontinue",
            )));
        }
        let removed = range
            .end
            .checked_sub(range.start)
            .filter(|_| range.end <= self.len())
            .ok_or_else(|| io::Error::other(tr("Plage d’édition invalide")))?;
        let added = data.len();
        self.capabilities().check_edit(removed, added)?;
        if added == removed
            && added <= 1 << 20
            && self.snapshot().slice(range.clone())? == data.slice(0..added)?
        {
            return Ok(());
        }
        let edit = Edit {
            offset: range.start,
            removed,
            added,
            label,
        };
        let bytes = self.snapshot().replace(range, data)?;
        let disk = self.current().disk.clone();
        self.before_branch();
        self.history.truncate(self.index + 1);
        self.history.push(Version {
            pins: self.adjusted_pins(edit, bytes.len(), position_map.as_deref()),
            position_map,
            bytes,
            disk,
            edit: Some(edit),
            revision: self.next_revision,
        });
        self.next_revision += 1;
        self.index += 1;
        Ok(())
    }

    pub fn undo(&mut self) -> Option<Edit> {
        if self.locked {
            return None;
        }
        let edit = self.undo_edit()?;
        self.index -= 1;
        Some(edit)
    }

    pub fn redo(&mut self) -> Option<Edit> {
        if self.locked {
            return None;
        }
        let edit = self.redo_edit()?;
        self.index += 1;
        Some(edit)
    }

    pub fn save_plan(&self, path: impl AsRef<Path>) -> io::Result<SavePlan> {
        let dest = path.as_ref();
        let same = self
            .path()
            .is_some_and(|p| dest == p || dest.canonicalize().is_ok_and(|d| d == p));
        if (same && !self.capabilities().save) || (!same && !self.capabilities().save_as) {
            return Err(access::denied(tr(
                "Enregistrement interdit sur cette source",
            )));
        }
        if !self.dirty() && self.changed_on_disk() {
            return Err(io::Error::other(tr(
                "Rechargez le fichier modifié avant de l’enregistrer",
            )));
        }
        SavePlan::new(
            path.as_ref(),
            self.binding.as_ref(),
            self.snapshot().clone(),
            self.current().disk.clone(),
            self.revision(),
        )
    }

    /// Stream a range into a separate file without moving the document's checkpoint.
    pub fn export_plan(&self, path: impl AsRef<Path>, range: Range<u64>) -> io::Result<ExportPlan> {
        if !self.capabilities().save_as {
            return Err(access::denied(tr("Export interdit sur cette source")));
        }
        let mut plan = self.save_plan(path.as_ref())?;
        if self.path().is_some_and(|p| p == plan.path()) {
            return Err(access::denied(tr(
                "Choisissez une destination distincte du fichier ouvert",
            )));
        }
        plan.restrict(self.snapshot().subrange(range)?);
        Ok(ExportPlan(plan))
    }

    /// Apply only to the document that issued this plan. A save is a checkpoint,
    /// not an edit. Undo can cross it, and new edits can branch before it.
    pub fn finish_save(&mut self, result: Saved) {
        if self.path() != Some(&result.binding.path) && self.revision() == result.revision {
            // A copy must no longer depend on its previous path. In-place saves
            // instead keep sharing the original file across all undo entries.
            let v = &mut self.history[self.index];
            v.bytes = storage::snapshot(&result.disk);
            v.disk = Some(result.disk);
            self.saved_bytes = v.bytes.clone();
        } else {
            self.saved_bytes = result.data;
        }
        self.binding = Some(result.binding);
        self.saved_revision = result.revision;
        self.reset_recovery();
        self.capabilities = Access::Resizable.capabilities();
    }
}

pub struct ExportPlan(SavePlan);
impl ExportPlan {
    pub fn run(
        self,
        backup: Option<&backup::Backup>,
        preserve_modified: bool,
        progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Option<std::path::PathBuf>> {
        Ok(self
            .0
            .run_with_options(backup, preserve_modified, progress)?
            .backup)
    }
}
