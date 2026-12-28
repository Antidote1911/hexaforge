use crate::language::tr;
use std::io;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Access {
    ReadOnly,
    FixedSize,
    Resizable,
}

/// Independent operations exposed by a data provider. A source must allow
/// reading to become an editor document. Export to a new file is distinct
/// from replacing the provider's original file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Capabilities {
    pub read: bool,
    pub overwrite: bool,
    pub insert: bool,
    pub delete: bool,
    pub resize: bool,
    pub save: bool,
    pub save_as: bool,
}
impl Access {
    pub const fn capabilities(self) -> Capabilities {
        let change_size = matches!(self, Self::Resizable);
        let write = !matches!(self, Self::ReadOnly);
        Capabilities {
            read: true,
            overwrite: write,
            insert: change_size,
            delete: change_size,
            resize: change_size,
            save: write,
            save_as: true,
        }
    }
}
impl Capabilities {
    pub fn can_insert(self) -> bool {
        self.insert && self.resize
    }
    pub fn can_delete(self) -> bool {
        self.delete && self.resize
    }
    pub fn editable(self) -> bool {
        self.overwrite || self.can_insert() || self.can_delete()
    }
    pub fn check_edit(self, removed: u64, added: u64) -> io::Result<()> {
        if !self.editable() {
            return Err(denied(tr("Document en lecture seule")));
        }
        if removed != added && !self.resize {
            return Err(denied(tr("Cette source ne peut pas changer de taille")));
        }
        if removed.min(added) > 0 && !self.overwrite {
            return Err(denied(tr("Écrasement interdit sur cette source")));
        }
        if added > removed && !self.insert {
            return Err(denied(tr("Insertion interdite sur cette source")));
        }
        if removed > added && !self.delete {
            return Err(denied(tr("Suppression interdite sur cette source")));
        }
        Ok(())
    }
}
pub(crate) fn denied(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, message)
}
