use crate::Document;
use crate::language::tr;
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Persistent,
    Temporary,
    Discontinuous,
    Live,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unavailable {
    Gap,
    Denied,
    ReadError,
}
impl Unavailable {
    pub(crate) fn error(self) -> io::Error {
        match self {
            Self::Gap => io::Error::other(tr("Plage non mappée")),
            Self::Denied => io::Error::new(
                io::ErrorKind::PermissionDenied,
                tr("Accès interdit à cette plage"),
            ),
            Self::ReadError => io::Error::other(tr("Erreur de lecture dans cette plage")),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Gap => tr("Plage non mappée"),
            Self::Denied => "Lecture interdite",
            Self::ReadError => "Erreur de lecture",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Byte(u8),
    Unavailable(Unavailable),
}
impl Cell {
    pub fn byte(self) -> Option<u8> {
        if let Self::Byte(b) = self {
            Some(b)
        } else {
            None
        }
    }
    pub fn missing(self) -> Option<Unavailable> {
        if let Self::Unavailable(reason) = self {
            Some(reason)
        } else {
            None
        }
    }
}
impl Document {
    pub fn source_kind(&self) -> SourceKind {
        if self.live || self.snapshot().is_block() {
            SourceKind::Live
        } else if self.snapshot().has_gaps() {
            SourceKind::Discontinuous
        } else if self.path().is_some() {
            SourceKind::Persistent
        } else {
            SourceKind::Temporary
        }
    }
    pub fn following(&self) -> bool {
        self.live
    }
    pub fn can_follow(&self) -> bool {
        self.path().is_some() && self.history_len() == 1 && !self.dirty()
    }
    /// Following is opt-in. No undo or redo state can be discarded by a refresh.
    pub fn follow(&mut self, active: bool) -> io::Result<()> {
        if active {
            if !self.can_follow() {
                return Err(io::Error::other(tr(
                    "Le suivi exige un fichier ouvert sans historique d’édition",
                )));
            }
            self.refresh_source()?;
        }
        self.live = active;
        Ok(())
    }
    pub fn poll_source(&mut self) -> io::Result<bool> {
        if self.live {
            self.refresh_source()
        } else {
            Ok(false)
        }
    }
    fn refresh_source(&mut self) -> io::Result<bool> {
        if !self.changed_on_disk() {
            return Ok(false);
        }
        let path = self
            .path()
            .ok_or_else(|| io::Error::other(tr("Fichier indisponible")))?;
        let mut next = Self::open(path)?;
        if next.changed_on_disk() {
            return Err(io::Error::other(tr("Fichier en cours de modification")));
        }
        next.live = self.live;
        next.locked = self.locked;
        let pins = self.pins();
        next.history[0].pins = pins.map(|p| p.filter(|p| *p < next.len()));
        next.history[0].revision = self.next_revision;
        next.saved_revision = self.next_revision;
        next.next_revision = self
            .next_revision
            .checked_add(1)
            .ok_or_else(|| io::Error::other(tr("Trop de révisions")))?;
        *self = next;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Access, Capabilities, Snapshot};
    use std::fs;
    #[test]
    fn zero_gap_error_and_denied_are_distinct_and_never_fill_a_strict_read() -> io::Result<()> {
        use Unavailable::*;
        let bytes = Snapshot::bytes(vec![0])
            .concat(&Snapshot::unavailable(Gap, 2))?
            .concat(&Snapshot::unavailable(Denied, 1))?
            .concat(&Snapshot::unavailable(ReadError, 1))?
            .concat(&Snapshot::bytes(vec![3, 0]))?;
        assert_eq!(
            bytes.inspect(0..7)?,
            vec![
                Cell::Byte(0),
                Cell::Unavailable(Gap),
                Cell::Unavailable(Gap),
                Cell::Unavailable(Denied),
                Cell::Unavailable(ReadError),
                Cell::Byte(3),
                Cell::Byte(0)
            ]
        );
        assert_eq!(bytes.mapped_ranges(0..7)?, vec![0..1, 5..7]);
        assert_eq!(bytes.preview(0, 7)?, vec![0]);
        assert_eq!(
            bytes.slice(3..4).unwrap_err().kind(),
            io::ErrorKind::PermissionDenied
        );
        assert!(bytes.slice(0..7).is_err());
        assert_eq!(bytes.subrange(3..7)?.inspect(0..4)?, bytes.inspect(3..7)?);
        assert!(bytes.inspect(4..8).is_err());
        let d = Document::from_source(
            bytes,
            Capabilities {
                save_as: false,
                ..Access::ReadOnly.capabilities()
            },
        )?;
        assert_eq!(d.source_kind(), SourceKind::Discontinuous);
        Ok(())
    }
    #[test]
    fn truncation_preserves_readable_prefix_and_reports_missing_suffix() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input");
        fs::write(&path, b"abcde")?;
        let d = Document::open(&path)?;
        fs::write(&path, b"ab")?;
        let window = d.snapshot().inspect(0..5)?;
        assert_eq!(window[..2], [Cell::Byte(b'a'), Cell::Byte(b'b')]);
        assert_eq!(window[2..], [Cell::Unavailable(Unavailable::ReadError); 3]);
        assert!(d.snapshot().slice(0..5).is_err());
        Ok(())
    }
    #[test]
    fn following_refreshes_by_revision_and_never_discards_document_history() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input");
        let mut temp = Document::default();
        assert_eq!(temp.source_kind(), SourceKind::Temporary);
        assert!(temp.follow(true).is_err());
        fs::write(&path, b"abcdef")?;
        let mut d = Document::open(&path)?;
        assert_eq!(d.source_kind(), SourceKind::Persistent);
        d.pin(false, 1)?;
        d.pin(true, 5)?;
        d.follow(true)?;
        assert_eq!(d.source_kind(), SourceKind::Live);
        assert!(!d.can_lock() && !d.capabilities().editable());
        assert!(d.save_plan(&path).is_err());
        assert!(d.replace(0..1, vec![42], "Test").is_err());
        assert!(!d.poll_source()?);
        fs::write(&path, b"abc")?;
        assert!(d.poll_source()?);
        assert_eq!(d.revision(), 1);
        assert_eq!(d.pins(), [Some(1), None]);
        assert!(!d.dirty());
        fs::remove_file(&path)?;
        assert!(d.poll_source().is_err());
        assert_eq!(d.revision(), 1);
        fs::write(&path, b"new source")?;
        assert!(d.poll_source()?);
        assert_eq!(d.snapshot().slice(0..d.len())?, b"new source");
        d.follow(false)?;
        d.replace(0..1, vec![42], "Test")?;
        assert!(d.follow(true).is_err());
        d.undo();
        assert!(!d.dirty() && d.redo_edit().is_some());
        assert!(d.follow(true).is_err());
        Ok(())
    }
}
