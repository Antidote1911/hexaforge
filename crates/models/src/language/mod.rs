//! Bounded, read-only interpretation of binary model sources.
//! The evaluator receives only the supplied source text and document snapshot.
pub mod debug;
mod eval;
pub mod include;
mod parse;
pub use parse::highlight;

use crate::{Field, Model, Report};
use hexaforge_core::Snapshot;
use std::{
    fmt,
    ops::Range,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    Pattern,
    Template,
}
impl Language {
    pub fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
            "bt" => Some(Self::Template),
            "hexpat" | "pat" => Some(Self::Pattern),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Pattern => "Pattern Language",
            Self::Template => "Binary Template",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Pattern => "hexpat",
            Self::Template => "bt",
        }
    }
}
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub fields: usize,
    pub depth: usize,
    pub value_bytes: usize,
    pub memory: usize,
    pub time: Duration,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            fields: 20_000,
            depth: 24,
            value_bytes: 4096,
            memory: 16 << 20,
            time: Duration::from_secs(3),
        }
    }
}
pub const MAX_SOURCE: usize = 1 << 20;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub ty: String,
    pub count: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Request {
    pub language: Language,
    pub placement: Option<Placement>,
    pub range: Range<u64>,
    pub revision: u64,
    pub big: bool,
    pub limits: Limits,
}
impl Request {
    pub fn new(language: Language, range: Range<u64>) -> Self {
        Self {
            language,
            range,
            revision: 0,
            placement: None,
            big: false,
            limits: Limits::default(),
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct Error {
    pub included: Option<(std::path::PathBuf, usize)>,
    pub line: usize,
    pub message: String,
}
impl Error {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            included: None,
            line,
            message: message.into(),
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ligne {} — {}", self.line, self.message)
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

struct Budget<'a> {
    debugger: Option<&'a mut dyn debug::Debugger>,
    start: Instant,
    limits: Limits,
    bytes: usize,
    fields: usize,
    total: u64,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
}
impl Budget<'_> {
    fn check(&mut self, line: usize, done: u64) -> Result<()> {
        if self.start.elapsed() >= self.limits.time {
            return Err(Error::new(line, "Temps d’évaluation dépassé"));
        }
        if !(self.progress)(done.min(self.total), self.total) {
            return Err(Error::new(line, "Évaluation interrompue"));
        }
        Ok(())
    }
    fn charge(&mut self, line: usize, n: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > self.limits.memory {
            return Err(Error::new(line, "Budget mémoire du modèle dépassé"));
        }
        Ok(())
    }
    fn field(&mut self, line: usize, depth: usize, path: &str, pos: u64) -> Result<()> {
        if depth > self.limits.depth.min(32) {
            return Err(Error::new(line, "Profondeur maximale du modèle dépassée"));
        }
        self.fields += 1;
        if self.fields > self.limits.fields.min(100_000) {
            return Err(Error::new(line, "Nombre maximal de champs dépassé"));
        }
        self.charge(
            line,
            2 * std::mem::size_of::<Field>() + path.len() * 3 + 224,
        )?;
        if self.fields.is_multiple_of(32) {
            self.check(line, pos)?;
        }
        Ok(())
    }
}

pub fn evaluate(
    code: &str,
    data: &Snapshot,
    request: Request,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Report> {
    evaluate_with_debugger(code, data, request, progress, None)
}

pub fn evaluate_with_debugger<'a>(
    code: &str,
    data: &Snapshot,
    request: Request,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
    debugger: Option<&'a mut dyn debug::Debugger>,
) -> Result<Report> {
    if code.len() > MAX_SOURCE {
        return Err(Error::new(1, "Source du modèle limitée à 1 Mio"));
    }
    if request.range.start > request.range.end || request.range.end > data.len() {
        return Err(Error::new(1, "Plage hors du document"));
    }
    let total = request.range.end - request.range.start;
    let mut budget = Budget {
        debugger,
        start: Instant::now(),
        limits: request.limits,
        bytes: 0,
        fields: 0,
        total,
        progress,
    };
    budget.check(1, 0)?;
    budget.charge(1, code.len())?;
    let program = parse::parse(code, request.language, &mut budget)?;
    budget.check(1, 0)?;
    data.check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    let root = eval::read(&program, data, &request, &mut budget)?;
    data.check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    budget.check(1, total)?;
    Ok(Report {
        root,
        model: Model::Source(request.language),
        revision: request.revision,
    })
}
