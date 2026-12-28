//! Local catalogues. Reading a manifest never executes or writes its contents.
mod inventory;
pub(crate) mod launchers;
mod legacy;
mod lists;
mod review;
mod source;
mod store;
mod submission;
mod suggest;
pub(crate) use suggest::Offer;
#[cfg(test)]
mod tests;
mod ui;
mod watch;

use crate::interface::say;
use crate::interface::tr;
use crate::{config, job::Job};
use hexaforge_core::{
    Snapshot,
    checksum::{self, Algorithm},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_SOURCE: u64 = 32 << 20;
const MAX_MANIFEST: u64 = 4 << 20;
const MAX_ITEMS: usize = 4096;
const MAX_VERSIONS: usize = 8192;

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Model,
    Script,
    Library,
    Encoding,
    Node,
    Theme,
    Constants,
    Disassembler,
    Magic,
    Yara,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Model => "Modèles",
            Self::Script => "Scripts",
            Self::Library => "Bibliothèques",
            Self::Encoding => "Encodages",
            Self::Node => tr("Nœuds"),
            Self::Theme => "Thèmes",
            Self::Constants => "Constantes",
            Self::Disassembler => "Désassembleurs",
            Self::Magic => "Bases Magic",
            Self::Yara => "Règles YARA",
        }
    }
    fn folder(self) -> &'static str {
        match self {
            Self::Model => "models",
            Self::Script => "scripts",
            Self::Library => "includes",
            Self::Encoding => "encodings",
            Self::Node => "nodes",
            Self::Theme => "themes",
            Self::Constants => "constants",
            Self::Disassembler => "disassemblers",
            Self::Magic => "magic",
            Self::Yara => "yara",
        }
    }
    fn limit(self) -> u64 {
        match self {
            Self::Model | Self::Script | Self::Library => 1 << 20,
            Self::Node => 2 << 20,
            Self::Magic => 16 << 20,
            _ => 4 << 20,
        }
    }
    fn accepts(self, ext: &str) -> bool {
        match self {
            Self::Model => matches!(ext, "bt" | "pat" | "hexpat"),
            Self::Script => ext == "1sc",
            Self::Library => matches!(ext, "hexpat" | "pat" | "bt" | "h" | "hexlib"),
            Self::Encoding => matches!(ext, "tbl" | "json" | "hexenc"),
            Self::Node => ext == "hexnode",
            Self::Theme => matches!(ext, "json" | "hextheme"),
            Self::Constants => ext == "json",
            Self::Disassembler => matches!(ext, "json" | "hexdis" | "spec"),
            Self::Magic => matches!(ext, "mgc" | "magic"),
            Self::Yara => matches!(ext, "yar" | "yara"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    kind: Kind,
    filename: String,
}
impl Key {
    fn check(&self) -> io::Result<()> {
        let name = &self.filename;
        let (stem, ext) = name
            .rsplit_once('.')
            .ok_or_else(|| invalid(tr("Extension absente")))?;
        let prefix = stem
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if name.len() > 160
            || !name.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_. ".contains(&c))
            || matches!(prefix.trim(), "CON" | "PRN" | "AUX" | "NUL")
            || ["LPT", "COM"].iter().any(|d| {
                prefix
                    .trim()
                    .strip_prefix(d)
                    .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
            })
            || !self.kind.accepts(&ext.to_ascii_lowercase())
        {
            return Err(invalid(say!(
                "Nom de ressource ou extension incorrecte · {name}" => "Invalid resource name or extension · {name}"
            )));
        }
        Ok(())
    }
    fn relative(&self) -> PathBuf {
        Path::new(self.kind.folder()).join(&self.filename)
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Info {
    version: String,
    date: String,
    authors: String,
    category: String,
    description: String,
    requires: String,
    masks: String,
    signature: String,
    change_by: String,
    changes: String,
    permissions: Vec<String>,
}

#[derive(Clone, Debug)]
enum Payload {
    Embedded(&'static [u8]),
    Archive { path: Arc<Path>, member: String },
    Delta(String),
    Attached(Arc<[u8]>),
    Record,
    Unavailable,
}
#[derive(Clone, Debug)]
struct Release {
    info: Info,
    digest: String,
    payload: Payload,
}
impl Release {
    fn available(&self) -> bool {
        matches!(
            self.payload,
            Payload::Embedded(_) | Payload::Attached(_) | Payload::Archive { .. }
        )
    }
}
#[derive(Clone, Debug)]
struct Entry {
    key: Key,
    // Newest publication first. Version strings may be non-numeric.
    releases: Vec<Release>,
}

fn read_file(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() > max {
        return Err(invalid(say!(
            "Fichier ordinaire requis, limité à {} Kio · {}" => "Expected a regular file, up to {} KiB · {}",
            max / 1024,
            path.display()
        )));
    }
    read_limited(fs::File::open(path)?, max)
}
fn read_limited(input: impl Read, max: u64) -> io::Result<Vec<u8>> {
    let mut bytes = vec![];
    input.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.is_empty() || bytes.len() as u64 > max {
        return Err(invalid(tr("Ressource vide ou trop volumineuse")));
    }
    Ok(bytes)
}
fn digest(bytes: &[u8], alg: Algorithm) -> io::Result<String> {
    let source = Snapshot::bytes(bytes.to_vec());
    let report = checksum::calculate(&source, 0..source.len(), &[], &[alg], &mut |_, _| true)?;
    Ok(report.values[0].format(false))
}

use eframe::egui::Context;
use source::Source;
use store::{Action, Local, Roots, Status};

struct Row {
    entry: Entry,
    local: Local,
    search: String,
}
struct Contents {
    source: Source,
    roots: Roots,
    rows: Vec<Row>,
}
impl Contents {
    fn load(
        source: Source,
        roots: Roots,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let entries = source.load_in(&roots)?;
        Self::inspect(source, roots, entries, progress)
    }
    fn inspect(
        source: Source,
        roots: Roots,
        mut entries: Vec<Entry>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        entries.sort_by_cached_key(|e| e.key.filename.to_ascii_lowercase());
        let count = entries.len() as u64;
        let mut rows = Vec::with_capacity(entries.len());
        for (i, mut entry) in entries.into_iter().enumerate() {
            if !progress(i as u64, count) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Lecture interrompue"),
                ));
            }
            let local = Local::inspect(&roots, &entry);
            if source == Source::Inventory {
                inventory::describe(&mut entry, &local);
            }
            let info = &entry.releases[0].info;
            let search = format!(
                "{} {} {} {} {} {}",
                entry.key.filename,
                info.authors,
                info.description,
                info.category,
                info.masks,
                info.signature
            )
            .to_lowercase();
            rows.push(Row {
                entry,
                local,
                search,
            });
        }
        progress(count, count);
        Ok(Self {
            source,
            roots,
            rows,
        })
    }
}

#[derive(Default)]
struct Filters {
    query: String,
    kind: Option<Kind>,
    category: String,
    author: String,
    installed: bool,
    dated: bool,
}
impl Filters {
    fn apply(&self, rows: &[Row]) -> Vec<usize> {
        let needle = self.query.trim().to_lowercase();
        let mut matches: Vec<_> = rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| {
                let info = &row.entry.releases[0].info;
                (self.kind.is_none_or(|k| k == row.entry.key.kind)
                    && (self.category.is_empty() || info.category == self.category)
                    && (self.author.is_empty() || info.authors == self.author)
                    && (!self.installed || row.local.file.is_some())
                    && row.search.contains(&needle))
                .then_some(i)
            })
            .collect();
        matches.sort_by_cached_key(|&i| {
            let entry = &rows[i].entry;
            (
                std::cmp::Reverse(self.dated.then_some(&entry.releases[0].info.date)),
                entry.key.filename.to_ascii_lowercase(),
            )
        });
        matches
    }
}

#[derive(Clone)]
struct Plan {
    action: Action,
    merged: Option<Arc<str>>,
    items: Vec<(usize, usize)>,
}
#[derive(Default)]
struct Summary {
    changes: usize,
    errors: Vec<String>,
    canceled: bool,
}
impl Plan {
    fn apply(
        &self,
        contents: &Contents,
        opened: &BTreeSet<PathBuf>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Summary {
        let mut report = Summary::default();
        let count = self.items.len() as u64;
        for (step, &(id, index)) in self.items.iter().enumerate() {
            if !progress(step as u64, count) {
                report.canceled = true;
                break;
            }
            let row = &contents.rows[id];
            let entry = &row.entry;
            let path = contents.roots.profile.join(entry.key.relative());
            let result = if opened.contains(&path)
                || path.canonicalize().is_ok_and(|p| opened.contains(&p))
            {
                Err(invalid(tr(
                    "Fichier ouvert dans l’éditeur, fermez l’onglet avant de continuer",
                )))
            } else {
                store::apply(
                    &contents.roots,
                    entry,
                    index,
                    &row.local,
                    self.action,
                    self.merged.as_deref(),
                )
            };
            match result {
                Ok(()) => report.changes += 1,
                Err(e) => report.errors.push(format!("{} · {e}", entry.key.filename)),
            }
        }
        if !report.canceled {
            progress(count, count);
        }
        report
    }
}

#[derive(Default)]
pub(crate) struct Catalogue {
    open: bool,
    suggestions_off: bool,
    exchange: lists::Exchange,
    submission: Option<Box<submission::Form>>,
    monitor: watch::Monitor,
    file: String,
    data: Option<Arc<Contents>>,
    loading: Option<Job<Contents>>,
    working: Option<Job<Summary>>,
    comparing: Option<Job<review::Review>>,
    review: Option<review::Review>,
    filters: Filters,
    selected: usize,
    release: usize,
    plan: Option<Plan>,
    notice: String,
    errors: Vec<String>,
    open_file: Option<PathBuf>,
}

impl Catalogue {
    fn load(&mut self, source: Source) {
        if self.working.is_some() {
            return;
        }
        self.plan = None;
        self.review = None;
        self.comparing = None;
        // Resource folders are held in thread-local UI settings.
        let roots = Roots::current();
        self.loading = Some(Job::named("Lecture du catalogue", move |progress| {
            Contents::load(source, roots?, progress)
        }));
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.plan = None;
        if self.open && self.loading.is_none() && self.working.is_none() {
            self.reload();
        }
    }
    fn reload(&mut self) {
        self.load(
            self.data
                .as_ref()
                .map(|d| d.source.clone())
                .unwrap_or_default(),
        );
    }
    fn poll(&mut self, ctx: &Context) -> bool {
        let mut changed = self.exchange.poll(ctx);
        if changed {
            self.reload();
        }
        if let Some(result) = Job::poll(&mut self.working) {
            match result {
                Err(e) => self.errors = vec![e.to_string()],
                Ok(summary) => {
                    changed = summary.changes != 0;
                    self.notice = format!(
                        "{} {} · {} {}{}",
                        summary.changes,
                        crate::interface::tr(if summary.changes == 1 {
                            "opération réussie"
                        } else {
                            "opérations réussies"
                        }),
                        summary.errors.len(),
                        crate::interface::tr(if summary.errors.len() == 1 {
                            "échec"
                        } else {
                            "échecs"
                        }),
                        if summary.canceled {
                            tr(" · arrêté")
                        } else {
                            ""
                        }
                    );
                    self.errors = summary.errors;
                    self.reload();
                }
            }
        }
        if let Some(result) = Job::poll(&mut self.loading) {
            match result {
                Ok(data) => {
                    if self
                        .data
                        .as_ref()
                        .is_none_or(|old| old.source != data.source)
                    {
                        self.filters = Filters::default();
                        self.selected = 0;
                        self.release = 0;
                    } else if let Some(prev) =
                        self.data.as_ref().and_then(|d| d.rows.get(self.selected))
                    {
                        self.selected = data
                            .rows
                            .iter()
                            .position(|row| row.entry.key == prev.entry.key)
                            .unwrap_or_default();
                        self.release = 0;
                    }
                    self.data = Some(Arc::new(data));
                }
                Err(e) => self.errors.push(e.to_string()),
            }
        }
        if let Some(result) = Job::poll(&mut self.comparing) {
            match result {
                Ok(review) => self.review = Some(review),
                Err(e) => self.errors = vec![e.to_string()],
            }
        }
        if self.loading.is_some() || self.working.is_some() || self.comparing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(55));
        }
        changed
    }
}

impl crate::App {
    pub(crate) fn show_catalogue(&mut self, ctx: &Context, enabled: bool) {
        self.catalogue
            .monitor
            .poll(ctx, &self.services, &mut self.message);
        if self.catalogue.poll(ctx) {
            self.models.repository.refresh();
            if let Err(e) = self.library.refresh() {
                self.message = e.to_string();
            }
        }
        if let Some(plan) = self
            .catalogue
            .show(ctx, enabled, &self.tabs, &self.services)
            && let Some(data) = self.catalogue.data.clone()
        {
            let opened = self
                .tabs
                .iter()
                .filter_map(|t| t.source_path())
                .map(|p| p.canonicalize().unwrap_or_else(|_| p.to_owned()))
                .collect();
            self.catalogue.working = Some(Job::blocking(
                "Installation du catalogue",
                move |progress| Ok(plan.apply(&data, &opened, progress)),
            ));
        }
        if let Some(path) = self.catalogue.open_file.take() {
            self.open(path);
        }
    }
}
