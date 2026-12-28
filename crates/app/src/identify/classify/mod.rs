mod scan;
#[cfg(test)]
mod tests;
mod ui;

use crate::interface::say;
use crate::interface::tr;
use crate::{job::Job, theme::colors};
use eframe::egui::Color32;
use hexaforge_core::Snapshot;
use std::{io, ops::Range, path::PathBuf, sync::Arc};

#[derive(Default, Clone)]
struct Files {
    magic: Vec<PathBuf>,
    rules: Vec<PathBuf>,
}
impl Files {
    fn is_empty(&self) -> bool {
        self.magic.is_empty() && self.rules.is_empty()
    }
    fn add(&mut self, paths: Vec<PathBuf>, magic: bool) -> io::Result<()> {
        let (list, limit) = if magic {
            (&mut self.magic, 4)
        } else {
            (&mut self.rules, 16)
        };
        let mut new = list.clone();
        for path in paths {
            if !new.contains(&path) {
                new.push(path);
            }
            if new.len() > limit {
                return Err(io::Error::other(tr(
                    "Limite de 4 bases Magic et 16 fichiers YARA par onglet",
                )));
            }
        }
        *list = new;
        Ok(())
    }
}

struct Hit {
    variable: Arc<str>,
    range: Range<u64>,
}
struct Rule {
    file: String,
    index: usize,
    name: String,
    tags: String,
    description: String,
    matched: bool,
    hits: Vec<Hit>,
}
#[derive(Default)]
struct Report {
    range: Range<u64>,
    bases: Vec<String>,
    rules: Vec<Rule>,
    regions: Vec<Range<u64>>,
}
impl Report {
    fn index(&mut self) {
        let mut ranges: Vec<_> = self
            .rules
            .iter()
            .flat_map(|r| r.hits.iter().map(|h| h.range.clone()))
            .collect();
        ranges.sort_unstable_by_key(|r| r.start);
        self.regions.clear();
        for r in ranges {
            if let Some(prev) = self.regions.last_mut()
                && prev.end >= r.start
            {
                prev.end = prev.end.max(r.end);
            } else {
                self.regions.push(r);
            }
        }
    }
    fn overlaps(&self, r: Range<u64>) -> bool {
        let i = self.regions.partition_point(|prev| prev.end <= r.start);
        self.regions.get(i).is_some_and(|next| next.start < r.end)
    }
    fn matched(&self) -> usize {
        self.rules.iter().filter(|r| r.matched).count()
    }
}

#[derive(Default)]
pub(crate) struct Classification {
    pub visible: bool,
    files: Files,
    selection: bool,
    muted: bool,
    source: Option<Snapshot>,
    job: Option<Job<Report>>,
    report: Option<Report>,
    message: String,
    selected: usize,
    matches_only: bool,
}
impl Classification {
    fn clear(&mut self) {
        self.job = None;
        self.source = None;
        self.report = None;
        self.selected = 0;
        self.message.clear();
    }
    fn run(&mut self, source: &Snapshot, range: Range<u64>, name: String) {
        self.clear();
        self.source = Some(source.clone());
        let source = source.clone();
        let files = self.files.clone();
        self.job = Some(Job::named(
            format!("Classification · {name}"),
            move |progress| scan::analyze(&source, range, &files, progress),
        ));
    }
    pub fn invalidate(&mut self, source: &Snapshot) {
        if self
            .source
            .as_ref()
            .is_some_and(|previous| !previous.same_root(source))
        {
            self.clear();
            self.message = tr("Le contenu a changé. Relancez la classification.").into();
        }
    }
    pub fn poll(&mut self) {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(report) => self.report = Some(report),
                Err(e) => {
                    self.source = None;
                    self.message = e.to_string();
                }
            }
        }
    }
    pub fn highlight(&self, range: Range<u64>) -> Option<Color32> {
        if self.muted {
            return None;
        }
        self.report
            .as_ref()?
            .overlaps(range)
            .then(|| colors().value)
    }
    pub(super) fn properties(&self, rows: &mut Vec<(&'static str, String)>) {
        let Some(report) = &self.report else { return };
        rows.push((
            tr("Plage classée"),
            say!(
                "0x{:X} · {} octets" => "0x{:X} · {} bytes",
                report.range.start,
                report.range.end - report.range.start
            ),
        ));
        rows.extend(report.bases.iter().cloned().map(|s| (tr("Base Magic"), s)));
        if !report.rules.is_empty() {
            rows.push((
                tr("Règles YARA"),
                say!("{} sur {}" => "{} of {}", report.matched(), report.rules.len()),
            ));
            for rule in report.rules.iter().filter(|r| r.matched).take(16) {
                rows.push((
                    "Classification",
                    say!(
                        "{} · {} · {} plage(s)" => "{} · {} · ranges: {}",
                        rule.file,
                        rule.name,
                        rule.hits.len()
                    ),
                ));
            }
            if report.matched() > 16 {
                rows.push((
                    tr("Autres règles"),
                    say!(
                        "{} dans la fenêtre de classification" => "{} in the classification window",
                        report.matched() - 16
                    ),
                ));
            }
        }
    }
}
