//! Bounded, read-only interpretation of binary model sources.
//! Inputs are snapshots. A model never resolves host paths or contacts a server.
pub mod api;
mod arithmetic;
pub mod debug;
mod describe;
pub use describe::{Description, Symbol, describe_pattern, describe_prepared};
mod editor;
pub use editor::{Bookmark, EditorState, Output, ProcessRegion};
mod environment;
pub use environment::{EnvValue, Environment};
mod eval;
pub use eval::{Writer, script};
pub mod include;
pub mod native;
mod pages;
pub use pages::Page;
mod parse;
mod sections;
mod string;
pub use parse::highlight;
pub use sections::{
    EntryKind, Resources, Section, Sections, VirtualFile, valid_name as valid_virtual_name,
};

use crate::{Field, Model, Report};
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::{
    fmt,
    ops::Range,
    path::Path,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Binding {
    Local,
    Input,
    Output { bytes: usize },
}

/// Last evaluated value at a declaration, scoped to its function or structure.
#[derive(Debug, Clone)]
pub struct LocalValue {
    pub binding: Binding,
    pub path: String,
    pub ty: String,
    pub value: i128,
    pub text: Option<String>,
    pub fixed: bool,
    pub line: usize,
}

/// A declaration is metadata only. The evaluator never opens native libraries.
#[derive(Debug, Clone)]
pub struct ExternalFunction {
    pub library: std::sync::Arc<str>,
    pub line: usize,
    pub result: String,
    pub parameters: Vec<String>,
}

#[derive(Default, Debug)]
pub struct Variables {
    replay: Option<Box<pages::Replay>>,
    pub locals: Vec<LocalValue>,
    pub sections: Sections,
    pub definitions: std::collections::BTreeMap<String, usize>,
    pub sources: include::LineMap,
    pub warnings: Vec<String>,
    pub output: Output,
    pub externals: std::collections::BTreeMap<String, ExternalFunction>,
}
impl Variables {
    /// Integer outputs use 8 little-endian bytes, or their full width above 64 bits.
    pub fn output_bytes(&self, name: &str) -> Option<Vec<u8>> {
        self.locals.iter().find_map(|v| {
            if let Binding::Output { bytes } = v.binding
                && v.path == name
            {
                return Some(v.value.to_le_bytes().get(..bytes)?.to_vec());
            }
            None
        })
    }
}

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
    pub resources: std::sync::Arc<Resources>,
    pub editor: std::sync::Arc<EditorState>,
    pub environment: std::sync::Arc<Environment>,
    pub inputs: std::sync::Arc<Environment>,
    pub language: Language,
    pub placement: Option<Placement>,
    pub range: Range<u64>,
    pub revision: u64,
    pub big: bool,
    pub limits: Limits,
}
impl Request {
    pub fn new(language: Language, range: Range<u64>) -> Self {
        static DEFAULT: std::sync::LazyLock<std::sync::Arc<EditorState>> =
            std::sync::LazyLock::new(Default::default);
        Self {
            resources: Default::default(),
            editor: DEFAULT.clone(),
            environment: Default::default(),
            inputs: Default::default(),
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
    // Only data-dependent evaluation errors may be handled by a pattern.
    // Limits, cancellation, I/O failures and invalid programs always propagate.
    recoverable: bool,
    pub output: Option<Box<Output>>,
    pub included: Option<(std::path::PathBuf, usize)>,
    pub line: usize,
    pub message: String,
}
impl Error {
    fn data(line: usize, message: impl Into<String>) -> Self {
        Self {
            recoverable: true,
            ..Self::new(line, message)
        }
    }
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            recoverable: false,
            output: None,
            included: None,
            line,
            message: message.into(),
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}",
            hexaforge_core::say!("Ligne {} — {}" => "Line {} — {}", self.line, self.message)
        )
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

struct Budget<'a> {
    debugger: Option<&'a mut dyn debug::Debugger>,
    consent: Option<&'a mut dyn native::Consent>,
    start: Instant,
    limits: Limits,
    bytes: usize,
    fields: usize,
    total: u64,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
}
impl Budget<'_> {
    /// Keep a cancellation or timeout diagnostic when an editor operation
    /// reports only that its progress callback returned false.
    fn operation<T>(
        &mut self,
        line: usize,
        run: impl FnOnce(&mut dyn FnMut(u64, u64) -> bool) -> std::io::Result<T>,
    ) -> Result<T> {
        let mut failure = None;
        let result = run(&mut |pos, _| {
            if let Err(e) = self.check(line, pos) {
                failure = Some(e);
                return false;
            }
            true
        });
        if let Some(e) = failure {
            return Err(e);
        }
        result.map_err(|e| Error::new(line, e.to_string()))
    }

    fn check(&mut self, line: usize, done: u64) -> Result<()> {
        if self.start.elapsed() >= self.limits.time {
            return Err(Error::new(line, tr("Temps d’évaluation dépassé")));
        }
        if !(self.progress)(done.min(self.total), self.total) {
            return Err(Error::new(line, tr("Évaluation interrompue")));
        }
        Ok(())
    }
    fn charge(&mut self, line: usize, n: usize) -> Result<()> {
        self.bytes = self.bytes.saturating_add(n);
        if self.bytes > self.limits.memory {
            return Err(Error::new(line, tr("Budget mémoire du modèle dépassé")));
        }
        Ok(())
    }
    fn field(&mut self, line: usize, depth: usize, path: &str, pos: u64) -> Result<()> {
        if depth > self.limits.depth.min(32) {
            return Err(Error::new(
                line,
                tr("Profondeur maximale du modèle dépassée"),
            ));
        }
        self.fields += 1;
        if self.fields > self.limits.fields.min(100_000) {
            return Err(Error::new(line, tr("Nombre maximal de champs dépassé")));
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
    if code.contains('#') || request.language == Language::Pattern && code.contains("import") {
        let source = include::prepare(code, &include::Sources::new(), request.language).map_err(
            |issue| match issue {
                include::Issue::Invalid(error) => error,
                include::Issue::Include(missing) => Error::new(
                    missing.root_line,
                    say!("Inclusion à autoriser · {}" => "Include requires permission · {}", missing.file.display()),
                ),
            },
        )?;
        return evaluate_prepared(&source, data, request, progress, debugger);
    }
    evaluate_window(
        code,
        data,
        request,
        progress,
        debugger,
        None,
        pages::Windows::new(),
    )
}

/// Evaluate a source prepared from explicitly supplied includes. This never
/// expands text emitted by a macro as a second set of directives.
pub fn evaluate_prepared<'a>(
    source: &include::Expanded,
    data: &Snapshot,
    request: Request,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
    debugger: Option<&'a mut dyn debug::Debugger>,
) -> Result<Report> {
    evaluate_interactive(source, data, request, progress, debugger, None)
}

/// Only this entry point can request access to the pre-linked native functions.
/// The authorizer is borrowed just for this run and never retained by a report.
pub fn evaluate_interactive<'a>(
    source: &include::Expanded,
    data: &Snapshot,
    request: Request,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
    debugger: Option<&'a mut dyn debug::Debugger>,
    consent: Option<&'a mut dyn native::Consent>,
) -> Result<Report> {
    let mut report = evaluate_window(
        &source.code,
        data,
        request,
        progress,
        debugger,
        consent,
        pages::Windows::new(),
    )
    .map_err(|error| source.diagnostic(error))?;
    report.variables.sources = source.line_map();
    report.variables.warnings.clone_from(&source.warnings);
    Ok(report)
}

fn evaluate_window<'a>(
    code: &str,
    data: &Snapshot,
    request: Request,
    progress: &'a mut dyn FnMut(u64, u64) -> bool,
    debugger: Option<&'a mut dyn debug::Debugger>,
    consent: Option<&'a mut dyn native::Consent>,
    windows: pages::Windows,
) -> Result<Report> {
    if code.len() > MAX_SOURCE {
        return Err(Error::new(1, tr("Source du modèle limitée à 1 Mio")));
    }
    if request.range.start > request.range.end || request.range.end > data.len() {
        return Err(Error::new(1, tr("Plage hors du document")));
    }
    let total = request.range.end - request.range.start;
    environment::validate(&request.environment)?;
    environment::validate(&request.inputs)?;
    let mut budget = Budget {
        debugger,
        consent,
        start: Instant::now(),
        limits: request.limits,
        bytes: 0,
        fields: 0,
        total,
        progress,
    };
    budget.check(1, 0)?;
    budget.charge(1, code.len())?;
    let mut program = parse::parse(code, request.language, &mut budget)?;
    let definitions = std::mem::take(&mut program.definitions);
    let program = std::sync::Arc::new(program);
    budget.check(1, 0)?;
    data.check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    let (root, mut variables) = eval::read(&program, data, &request, &mut budget, &windows)?;
    data.check_sources()
        .map_err(|e| Error::new(1, e.to_string()))?;
    budget.check(1, total)?;
    variables.replay = root.has_pages().then(|| {
        Box::new(pages::Replay {
            code: code.into(),
            data: data.clone(),
            request: request.clone(),
            windows,
        })
    });
    variables.definitions = definitions;
    variables.externals = program.externals.clone();
    Ok(Report {
        variables,
        root,
        model: Model::Source(request.language),
        revision: request.revision,
    })
}
