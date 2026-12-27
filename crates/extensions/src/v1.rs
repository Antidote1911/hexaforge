//! Interface version 1. Offsets returned by commands and inspectors are relative
//! to the supplied slice. A host translates them to its own address space.
mod registry;
pub use registry::{Entry, Module, Registry};

use std::{io, ops::Range, sync::Arc};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version {
    pub major: u16,
    pub minor: u16,
}

pub const API: Version = Version { major: 1, minor: 0 };
pub const MAX_INPUT: usize = 1 << 20;
pub const MAX_OUTPUT: usize = 8 << 20;
pub const MAX_ARGUMENT: usize = 4096;

/// A snapshot of the selection or document. No editor handle is exposed.
/// The progress callback returns false when work should stop.
pub struct Input<'a> {
    pub bytes: &'a [u8],
    pub offset: u64,
    pub big_endian: bool,
    pub argument: &'a str,
    pub progress: &'a mut dyn FnMut(u64, u64) -> bool,
}

impl Input<'_> {
    pub fn checkpoint(&mut self, done: u64, total: u64) -> io::Result<()> {
        if (self.progress)(done, total) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Opération interrompue",
            ))
        }
    }
}

/// A finite immutable byte source. A successful read must fill the entire buffer.
pub trait Source: Send + Sync {
    fn size(&self) -> u64;
    fn read_at(&self, offset: u64, dest: &mut [u8]) -> io::Result<()>;
}

pub trait Provider: Send + Sync {
    fn open(&self, argument: &str) -> io::Result<Box<dyn Source>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub label: String,
    pub value: String,
    pub range: Range<usize>,
}
pub trait Inspector: Send + Sync {
    /// Maximum number of bytes to request at the cursor.
    fn width(&self) -> usize;
    fn inspect(&self, input: &mut Input<'_>) -> io::Result<Vec<Reading>>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    Select(Range<usize>),
    Message(String),
}

pub trait Command: Send + Sync {
    /// Only the host can apply the proposed effect to the original document.
    fn execute(&self, input: &mut Input<'_>) -> io::Result<Effect>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}
pub trait View: Send + Sync {
    fn build(&self, input: &mut Input<'_>) -> io::Result<Table>;
}

/// Row-major, unmultiplied sRGB bytes in red, green, blue, alpha order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}
pub trait Renderer: Send + Sync {
    fn render(&self, input: &mut Input<'_>) -> io::Result<Image>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Measurement {
    pub value: String,
    pub unit: String,
}
pub trait Calculation: Send + Sync {
    fn compute(&self, input: &mut Input<'_>) -> io::Result<Measurement>;
}

pub trait Format: Send + Sync {
    fn encode(&self, input: &mut Input<'_>) -> io::Result<String>;
    fn decode(&self, input: &mut Input<'_>) -> io::Result<Vec<u8>>;
}

#[derive(Clone)]
pub enum Feature {
    Source(Arc<dyn Provider>),
    Inspector(Arc<dyn Inspector>),
    Command(Arc<dyn Command>),
    View(Arc<dyn View>),
    Renderer(Arc<dyn Renderer>),
    Calculation(Arc<dyn Calculation>),
    Format(Arc<dyn Format>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Encode,
    Decode,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    Bytes(Vec<u8>),
    Readings(Vec<Reading>),
    Effect(Effect),
    Table(Table),
    Image(Image),
    Measurement(Measurement),
    Text(String),
}
