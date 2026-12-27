//! Immutable launch information. Models see only the metadata supplied by
//! their host. No filesystem, operating system or live UI handle is needed.
use std::ops::Range;

#[derive(Clone, Debug)]
pub struct Bookmark {
    pub name: String,
    pub ty: String,
    pub position: u64,
    pub array: Option<u64>,
    pub moving: bool,
    pub foreground: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
}

/// A readable slice of the captured process, relative to the analysed range.
#[derive(Clone, Debug)]
pub struct ProcessRegion {
    pub local: Range<u64>,
    pub address: u64,
    pub module: String,
}

#[derive(Clone, Debug)]
pub struct EditorState {
    pub document: String,
    /// Encoding and tab stops at launch, absent for a hexadecimal view.
    pub text: Option<hexaforge_editor::lines::Layout>,
    /// Provider-specific facts captured with this document.
    pub information: super::Environment,
    pub template: String,
    pub arguments: Vec<String>,
    /// Disjoint regions sorted by both local and process address.
    pub process_regions: std::sync::Arc<[ProcessRegion]>,
    pub bookmarks: Vec<Bookmark>,
    /// Addresses are relative to the start of the analysed range.
    pub cursor: u64,
    pub selection: Option<Range<u64>>,
    pub starting_address: u64,
    pub columns: u64,
    pub sector_size: u64,
    pub file_index: usize,
    pub file_count: usize,
    pub read_only: bool,
    /// The host explicitly permits the script to change the document length.
    pub resizable: bool,
    /// Only a manual host with a separate approval step may collect FPrintf.
    pub propose_output: bool,
    pub modified: bool,
    pub interactive: bool,
}
impl Default for EditorState {
    fn default() -> Self {
        Self {
            document: String::new(),
            text: None,
            information: Default::default(),
            template: String::new(),
            arguments: Vec::new(),
            process_regions: Default::default(),
            bookmarks: Vec::new(),
            cursor: 0,
            selection: None,
            starting_address: 0,
            columns: 16,
            sector_size: 512,
            file_index: 0,
            file_count: 1,
            read_only: true,
            resizable: false,
            propose_output: false,
            modified: false,
            interactive: false,
        }
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Output {
    pub text: String,
    pub warnings: Vec<String>,
    pub status: Option<String>,
    /// A proposed UTF-8 write to one other open document, never a path.
    pub file: Option<(usize, String)>,
}
