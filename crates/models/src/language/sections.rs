use crate::Field;
use std::{collections::BTreeMap, ops::Range};

/// Snapshots granted by the caller, addressed by virtual names or exact URLs.
#[derive(Default, Debug, Clone)]
pub struct Resources {
    pub files: BTreeMap<String, std::sync::Arc<[u8]>>,
    pub responses: BTreeMap<String, std::sync::Arc<[u8]>>,
    /// Names only, directly below the virtual working directory of a 010 run.
    pub listing: Option<BTreeMap<String, EntryKind>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Directory,
}
pub fn valid_name(path: &str) -> bool {
    path.len() <= 512
        && path.split('/').count() <= 16
        && !path
            .split('/')
            .any(|p| matches!(p, "" | "." | "..") || p.trim() != p)
        && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
}

/// Fields in a computed section use a zero-based address space independent of
/// the document. No path in this model is ever resolved on the host filesystem.
#[derive(Debug, Clone)]
pub struct Section {
    pub name: String,
    pub data: Vec<u8>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone)]
pub struct VirtualFile {
    /// False for files created in memory or changed after taking a snapshot.
    pub has_origin: bool,
    pub section: u64,
    pub range: Range<u64>,
    pub data: Vec<u8>,
}

#[derive(Default, Debug, Clone)]
pub struct Sections {
    pub computed: BTreeMap<u64, Section>,
    pub files: BTreeMap<String, VirtualFile>,
}
impl Sections {
    pub fn is_empty(&self) -> bool {
        self.computed.is_empty() && self.files.is_empty()
    }
}
