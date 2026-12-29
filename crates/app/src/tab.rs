use crate::interface::tr;
use crate::{grid::Grid, job::Job};
use hexaforge_core::{Document, records};
use hexaforge_editor::Cursor;
use hexaforge_search::Matches;
use std::{
    io,
    ops::Range,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SearchOptions {
    pub upwards: bool,
    pub from_cursor: bool,
    pub wrap: bool,
    pub whole_word: bool,
    pub live: bool,
    pub count: bool,
    pub limited: bool,
    pub max_rows: u64,
}
impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            upwards: false,
            from_cursor: false,
            wrap: true,
            whole_word: false,
            live: false,
            count: false,
            limited: false,
            max_rows: 10000,
        }
    }
}
#[derive(Default)]
pub struct Search {
    pub groups: crate::find::groups::Groups,
    pub options: SearchOptions,
    pub pending: Option<std::time::Instant>,
    pub notice: Option<&'static str>,
    pub query: String,
    pub settings: crate::query::Settings,
    pub replace: bool,
    pub pad: bool,
    pub report: Option<crate::substitution::Report>,
    pub resume: Option<(u64, u64, bool)>,
    pub replacement: String,
    pub scope: Option<Range<u64>>,
    pub big: bool,
    pub within: bool,
    pub hits: std::sync::Arc<Matches>,
    pub included: hexaforge_search::Selection,
    pub index: Option<u64>,
    /// Parcourir une recherche approximative par adresse et non par score.
    pub by_address: bool,
    pub page: u64,
    pub width: u64,
    pub scroll: bool,
    pub job: Option<Job<Matches>>,
    revision: u64,
}
impl Search {
    pub fn clear(&mut self) {
        self.groups.stash(&self.hits, &mut self.included);
        self.job = None;
        self.pending = None;
        self.report = None;
        self.resume = None;
        self.notice = None;
        self.hits = Default::default();
        self.included.all(true);
        self.index = None;
        self.page = 0;
        self.scroll = false;
        self.width = 0;
    }
    pub fn start(
        &mut self,
        doc: &Document,
        selection: Option<Range<u64>>,
        big: bool,
    ) -> io::Result<()> {
        if self.revision != doc.revision() {
            self.groups.invalidate();
            self.scope = None;
        }
        self.clear();
        let query = self.settings.compile(&self.query, big)?;
        let range = if self.within {
            let range = self
                .scope
                .clone()
                .or(selection)
                .ok_or_else(|| io::Error::other(tr("Sélectionnez une plage à examiner")))?;
            self.scope = Some(range.clone());
            range
        } else {
            self.scope = None;
            0..doc.len()
        };
        self.width = query.width() as u64;
        self.revision = doc.revision();
        self.big = big;
        self.remember();
        let source = doc.snapshot().clone();
        let options = self.scan_options();
        self.job = Some(Job::named(
            tr("Recherche dans le document"),
            move |progress| query.scan(&source, range, options, progress),
        ));
        Ok(())
    }
    pub fn scan_options(&self) -> hexaforge_search::Options {
        let (resolved, _) = self.settings.resolve(&self.query, self.big);
        let opt = self.options;
        let whole_word = if opt.whole_word && resolved.mode == crate::query::Mode::Text {
            use crate::query::Encoding::*;
            use hexaforge_search::Encoding as E;
            Some(match resolved.encoding {
                Utf8 => E::Utf8,
                Utf16Le => E::Utf16Le,
                Utf16Be => E::Utf16Be,
                Latin1 => E::Latin1,
                Legacy(page) => E::Legacy(page),
            })
        } else {
            None
        };
        hexaforge_search::Options {
            alignment: self.settings.alignment,
            whole_word,
            limit: if opt.count {
                Some(0)
            } else {
                opt.limited.then_some(opt.max_rows)
            },
        }
    }
    pub const ROWS_PER_PAGE: u64 = 1024;
    fn select_index(&mut self, idx: Option<u64>) {
        if let Some(i) = idx
            && self.index != idx
        {
            self.groups.current(&self.hits, i);
            self.page = i / Self::ROWS_PER_PAGE;
            self.scroll = true;
        }
        self.index = idx;
    }
    pub fn jump(&mut self, cursor: &mut Cursor, index: u64) {
        if let Some(offset) = self.hits.get(index) {
            self.notice = None;
            cursor.select(offset..offset + self.width);
            self.select_index(Some(index));
        }
    }
    /// Les meilleurs résultats d’une recherche approximative, s’ils guident le parcours.
    pub fn ranking(&self) -> Option<&hexaforge_search::Ranking> {
        self.hits
            .ranking
            .as_ref()
            .filter(|r| !self.by_address && !self.hits.is_empty() && !r.best.is_empty())
    }
    /// Une liste limitée peut omettre un bon résultat, qui n’a alors pas de rang.
    pub fn jump_ranked(&mut self, cursor: &mut Cursor, k: usize) {
        let Some(&(at, _)) = self.ranking().and_then(|r| r.best.get(k)) else {
            return;
        };
        self.notice = None;
        cursor.select(at..at + self.width);
        let index = self
            .hits
            .predecessor(at)
            .and_then(|(i, start)| (start == at).then_some(i));
        self.select_index(index);
        self.scroll = true;
    }
    pub fn ranked_at(&self, cursor: &Cursor) -> Option<usize> {
        let at = cursor.anchor.map_or(cursor.pos, |a| a.min(cursor.pos));
        self.ranking()?.best.iter().position(|b| b.0 == at)
    }
    fn at_cursor(&self, cursor: &Cursor) -> Option<(u64, u64, u64)> {
        let at = cursor.anchor.map_or(cursor.pos, |a| a.min(cursor.pos));
        self.hits.predecessor(at).map(|(i, start)| (i, start, at))
    }
    pub fn sync(&mut self, cursor: &Cursor) {
        let index = self
            .at_cursor(cursor)
            .and_then(|(i, start, at)| (at - start < self.width).then_some(i));
        self.select_index(index);
    }
    pub fn first(&mut self, cursor: &mut Cursor) {
        if self.hits.is_empty() {
            return;
        }
        if self.resume.is_none() && self.ranking().is_some() {
            self.jump_ranked(cursor, 0);
            return;
        }
        if let Some((pos, after, back)) = self.resume.take() {
            let index = if back {
                pos.checked_sub(self.width)
                    .and_then(|v| self.hits.predecessor(v))
                    .map(|v| v.0)
            } else {
                let next = pos + after;
                let rank = next
                    .checked_sub(1)
                    .and_then(|v| self.hits.predecessor(v))
                    .map_or(0, |v| v.0 + 1);
                (rank < self.hits.len()).then_some(rank)
            };
            if let Some(i) = index {
                self.jump(cursor, i);
            } else if self.options.wrap {
                self.jump(cursor, if back { self.hits.len() - 1 } else { 0 });
            } else {
                self.notice = Some(tr("Fin du parcours"));
            }
        } else if self.options.from_cursor {
            self.seek(cursor, self.options.upwards, true);
        } else {
            self.jump(
                cursor,
                if self.options.upwards {
                    self.hits.len() - 1
                } else {
                    0
                },
            );
        }
    }
    pub fn navigate(&mut self, cursor: &mut Cursor, prev: bool) {
        let Some(n) = self.ranking().map(|r| r.best.len()) else {
            return self.seek(cursor, prev, false);
        };
        let next = match self.ranked_at(cursor) {
            Some(k) if prev => k.checked_sub(1),
            Some(k) => Some(k + 1).filter(|&k| k < n),
            None => Some(0),
        };
        if let Some(k) = next {
            self.jump_ranked(cursor, k);
        } else if self.options.wrap {
            self.jump_ranked(cursor, if prev { n - 1 } else { 0 });
        } else {
            self.notice = Some(if prev {
                tr("Début des résultats")
            } else {
                tr("Fin des résultats")
            });
        }
    }
    fn seek(&mut self, cursor: &mut Cursor, prev: bool, inclusive: bool) {
        let n = self.hits.len();
        if n == 0 {
            return;
        }
        let idx = match self.at_cursor(cursor) {
            Some((i, start, at)) if prev && !inclusive && at - start < self.width => {
                i.checked_sub(1)
            }
            Some((i, _, _)) if prev => Some(i),
            Some((i, start, at)) if inclusive && at == start => Some(i),
            Some((i, _, _)) => (i + 1 < n).then_some(i + 1),
            None if prev => None,
            None => Some(0),
        };
        if let Some(i) = idx {
            self.jump(cursor, i);
        } else if self.options.wrap {
            self.jump(cursor, if prev { n - 1 } else { 0 });
        } else {
            self.notice = Some(if prev {
                tr("Début des résultats")
            } else {
                tr("Fin des résultats")
            });
        }
    }
    pub fn highlight(&self, pos: u64) -> bool {
        self.hits
            .predecessor(pos)
            .is_some_and(|(_, at)| pos - at < self.width)
    }
}
pub struct Mapping {
    pub options: records::ImportOptions,
    pub path: PathBuf,
    pub format: records::Format,
    pub regions: Vec<Range<u64>>,
    pub byte_count: u64,
}
#[derive(Default)]
pub struct Tab {
    pub(crate) process_map: Option<std::sync::Arc<crate::process_map::Map>>,
    pub(crate) device: Option<Box<crate::devices::Device>>,
    pub(crate) provider: Option<std::sync::Arc<crate::command_source::Plan>>,
    pub breakpoints: std::collections::BTreeSet<usize>,
    pub model_environment: std::sync::Arc<hexaforge_models::language::Environment>,
    pub model_inputs: std::sync::Arc<hexaforge_models::language::Environment>,
    pub profile: crate::profiles::Applied,
    pub columns: crate::columns::Columns,
    pub detection: crate::identify::Detection,
    pub(crate) offer: crate::catalogue::Offer,
    pub language: Option<hexaforge_models::language::Language>,
    #[cfg(target_os = "linux")]
    pub primary: Option<crate::clipboard::PrimaryEvent>,
    pub text: crate::text_view::View,
    pub charset: Option<std::sync::Arc<crate::charsets::Sheet>>,
    pub analysis: crate::analysis::Analysis,
    pub inspection: crate::inspector::Inspector,
    pub opening: crate::opening::Opening,
    pub loading: bool,
    pub alias: String,
    pub suggested_path: Option<PathBuf>,
    pub section: Option<crate::sections::Source>,
    pub id: crate::timeline::TabId,
    pub reason: Option<&'static str>,
    pub nav: crate::navigation::Navigation,
    pub book: crate::bookmarks::Book,
    pub base: crate::addressing::Base,
    pub protection: crate::recovery::Protection,
    pub mapping: Option<Mapping>,
    pub structure: crate::structure::Structure,
    pub graph: Box<crate::graph::Editor>,
    pub doc: Document,
    pub cursor: Cursor,
    pub grid: Grid,
    pub insertions: crate::grid::Insertions,
    pub big: bool,
    pub strings: crate::strings::Strings,
    pub constants: crate::constants::Search,
    pub expressions: crate::expressions::Expressions,
    pub search: Search,
    pub rules: crate::find::actions::Rules,
    pub colors: crate::color_rules::State,
    pub save: Option<Job<crate::documents::Completion>>,
    pub external: bool,
    pub follow_error: Option<String>,
    pub ignored: bool,
    pub disk_change: Option<hexaforge_core::DiskChange>,
    pub untitled: usize,
    pub explicit_blank: bool,
}
impl Tab {
    pub fn from_image(path: PathBuf, image: records::Image) -> Self {
        let mut tab = Self {
            doc: image.document,
            base: crate::addressing::Base(image.base),
            ..Default::default()
        };
        tab.cursor.go(image.regions[0].start, false, tab.doc.len());
        tab.mapping = Some(Mapping {
            options: image.options,
            path: path.canonicalize().unwrap_or(path),
            format: image.format,
            regions: image.regions,
            byte_count: image.byte_count,
        });
        tab
    }
    pub fn source_path(&self) -> Option<&Path> {
        self.doc
            .path()
            .or_else(|| self.mapping.as_ref().map(|m| m.path.as_path()))
    }
    pub fn title(&self) -> String {
        if self.alias.is_empty() {
            self.source_name()
        } else {
            self.alias.clone()
        }
    }
    pub fn source_name(&self) -> String {
        self.source_path()
            .or(self.suggested_path.as_deref())
            .and_then(Path::file_name)
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| format!("{} {}", crate::interface::tr("Sans titre"), self.untitled))
    }
    pub fn invalidate(&mut self) {
        self.insertions.observe(&self.doc);
        self.sync_columns();
        self.text.revision(self.doc.revision());
        self.strings.invalidate(self.doc.revision());
        self.constants.invalidate(self.doc.revision());
        self.rules.invalidate(self.doc.revision());
        self.colors.invalidate(self.doc.revision());
        self.detection
            .classification
            .invalidate(self.doc.snapshot());
        self.expressions.invalidate(self.doc.revision());
        self.invalidate_analysis();
        self.structure.invalidate(self.doc.revision());
        if self.doc.revision() != self.search.revision {
            self.search.scope = None;
            self.search.groups.invalidate();
            self.search.revision = self.doc.revision();
            self.search.clear();
        }
        if self.search.width != 0
            && self.search.big != self.big
            && (self.search.settings.mode != crate::query::Mode::Text
                || self.search.settings.suffixes)
        {
            self.search.clear();
        }
    }
    pub fn poll(&mut self) -> io::Result<()> {
        self.invalidate();
        self.rules.poll(&self.doc);
        self.colors.poll(&self.doc);
        self.detection.classification.poll();
        self.poll_analysis()?;
        self.poll_nav()?;
        if let Some(res) = Job::poll(&mut self.search.job) {
            self.search.hits = res.inspect_err(|_| self.search.clear())?.into();
            self.search.first(&mut self.cursor);
            self.reason = Some("Recherche");
        }
        Ok(())
    }
    pub fn start_search(&mut self) -> io::Result<()> {
        self.search
            .start(&self.doc, self.cursor.selection(self.doc.len()), self.big)
    }
    pub fn history(&mut self, redo: bool) {
        if self.cursor.cancel_partial() && !redo {
            return;
        }
        if let Some(edit) = if redo {
            self.doc.redo()
        } else {
            self.doc.undo()
        } {
            self.text.revision(self.doc.revision());
            self.cursor.go(edit.offset, false, self.doc.len());
        }
    }
}
pub fn hex_string(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(data.len() * 3);
    for v in data {
        if !s.is_empty() {
            s.push(' ');
        }
        write!(s, "{v:02X}").unwrap();
    }
    s
}
