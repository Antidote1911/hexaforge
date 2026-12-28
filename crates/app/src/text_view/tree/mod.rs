mod analysis;
mod grammars;
mod template;
pub(crate) mod worker;
use super::{Index, Job, Syntax, code::Code};
use crate::interface::say;
use crate::{interface::tr, theme::*};
use eframe::egui::*;
use std::{
    ops::Range,
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
use worker::Report;

#[derive(Clone, PartialEq, Eq)]
struct Folder {
    path: PathBuf,
    count: usize,
}
pub(crate) fn grammar_files(
    dir: &std::path::Path,
) -> impl Iterator<Item = (&'static str, &'static str, PathBuf)> + '_ {
    Syntax::ALL.into_iter().filter_map(move |syntax| {
        let key = syntax.key()?;
        let file = worker::library(dir, key);
        file.is_file().then_some((key, syntax.name(), file))
    })
}

pub(crate) fn validate_grammar(
    dir: &std::path::Path,
    key: &str,
) -> std::io::Result<worker::Report> {
    if !grammar_files(dir).any(|(name, _, _)| name == key) {
        return Err(std::io::Error::other(say!(
            "Grammaire absente ou inconnue · {key}" => "Grammar missing or unknown · {key}"
        )));
    }
    let report = analysis::parse(Some(dir), key, " ", &mut |_, _| true)?;
    if report.abi == 0 || report.grammars.get(key) != Some(&report.abi) {
        return Err(std::io::Error::other(tr(
            "Interface de grammaire non reconnue",
        )));
    }
    Ok(report)
}

impl Folder {
    fn new(path: PathBuf) -> Self {
        let count = grammar_files(&path).count();
        Self { path, count }
    }
}
/// Number of languages analysed without choosing a folder.
pub(crate) const BUNDLED: usize = grammars::KEYS.len();

#[derive(Clone, PartialEq, Eq)]
enum Source {
    Bundled,
    Folder(Folder),
}
impl Source {
    fn dir(&self) -> Option<&std::path::Path> {
        match self {
            Self::Bundled => None,
            Self::Folder(f) => Some(&f.path),
        }
    }
}
#[derive(Default)]
pub(super) struct Tree {
    /// Keep the simple coloring in this view.
    simple: bool,
    template: template::Highlighter,
    pub open: bool,
    pending: Option<(Arc<Index>, Syntax, Source)>,
    due: Option<Instant>,
    job: Option<Job<(Report, Code)>>,
    result: Option<Report>,
    filter: String,
    sections: bool,
    rows: Vec<usize>,
    error: String,
    candidate: Option<Folder>,
    scroll: bool,
}
fn folder_id() -> Id {
    Id::unique("trusted-tree-sitter-folder")
}

#[derive(Default, Clone)]
pub(crate) struct Extensions {
    pub folder: Option<(PathBuf, usize)>,
    pub used: std::collections::BTreeMap<PathBuf, (&'static str, usize)>,
}

fn usage_id() -> Id {
    Id::unique("tree-sitter-session-usage")
}

pub(crate) fn extensions(ctx: &Context) -> Extensions {
    ctx.data(|d| Extensions {
        folder: d.get_temp::<Folder>(folder_id()).map(|f| (f.path, f.count)),
        used: d
            .get_temp::<Extensions>(usage_id())
            .unwrap_or_default()
            .used,
    })
}

fn record_usage(ctx: &Context, folder: &Folder, report: &Report) {
    ctx.data_mut(|d| {
        let session = d.get_temp_mut_or_default::<Extensions>(usage_id());
        for syntax in Syntax::ALL {
            if let Some(key) = syntax.key()
                && let Some(&abi) = report.grammars.get(key)
            {
                session
                    .used
                    .insert(worker::library(&folder.path, key), (syntax.name(), abi));
            }
        }
    });
}
fn enclosing(report: &Report, r: &Range<u64>, expand: bool) -> Option<usize> {
    report
        .nodes
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, n)| {
            let span = n.span.start as u64..n.span.end as u64;
            span.start <= r.start && span.end >= r.end && (!expand || &span != r)
        })
        .min_by_key(|(_, n)| n.span.len())
        .map(|(i, _)| i)
}
fn section(name: &str) -> bool {
    if name.ends_with("_list") || name.ends_with("_expression") || name == "let_declaration" {
        return false;
    }
    [
        "function",
        "method",
        "class",
        "struct",
        "module",
        "definition",
        "declaration",
        "heading",
        "element",
        "section",
        "interface",
        "trait",
        "impl_item",
        "enum_item",
        "namespace",
        "pair",
    ]
    .iter()
    .any(|s| name.contains(s))
}
impl Tree {
    pub fn template_colors(&self, at: u64) -> (Option<Color32>, Option<Color32>) {
        self.template.at(at)
    }
    pub fn ready(&self) -> bool {
        self.result.is_some()
    }
    pub fn indent(&self, start: u64, at: u64) -> bool {
        self.result.as_ref().is_some_and(|r| {
            r.folds
                .iter()
                .any(|s| start <= s.start as u64 && (s.start as u64) < at && (s.end as u64) >= at)
                || r.nodes.iter().any(|n| {
                    start <= n.span.start as u64
                        && (n.span.start as u64) < at
                        && (n.span.end as u64) >= at
                        && matches!(
                            n.kind.as_str(),
                            "block" | "compound_statement" | "statement_block"
                        )
                })
        })
    }
    fn clear(&mut self, code: &mut Code) {
        if self.result.take().is_some() {
            *code = Default::default();
        }
        self.job = None;
        self.pending = None;
        self.due = None;
        self.rows.clear();
        self.error.clear();
    }
    #[cfg(test)]
    pub fn settled(&self) -> bool {
        self.result.is_some() || !self.error.is_empty()
    }
    pub fn sync(&mut self, ctx: &Context, idx: &Arc<Index>, syntax: Syntax, code: &mut Code) {
        self.template.sync(ctx, idx);
        let source = match ctx.data(|d| d.get_temp::<Folder>(folder_id())) {
            Some(folder) => Some(Source::Folder(folder)),
            None => syntax
                .key()
                .filter(|key| !self.simple && grammars::KEYS.contains(key))
                .map(|_| Source::Bundled),
        };
        let (Some(source), Some(key)) = (source, syntax.key()) else {
            self.clear(code);
            code.sync(ctx, idx, syntax);
            return;
        };
        if !self
            .pending
            .as_ref()
            .is_some_and(|(old, s, f)| Arc::ptr_eq(old, idx) && *s == syntax && *f == source)
        {
            let large = idx.source.len() > analysis::LIMIT;
            // Colours follow the text until the next analysis is ready.
            let followed = !large
                && !syntax.model()
                && self.pending.as_ref().is_some_and(|(old, s, f)| {
                    *s == syntax
                        && *f == source
                        && old.layout.encoding == idx.layout.encoding
                        && self
                            .result
                            .as_mut()
                            .is_some_and(|report| code.follow(old, idx, report).is_ok())
                });
            if followed {
                self.job = None;
                self.error.clear();
            } else {
                self.clear(code);
                *code = Default::default();
            }
            self.pending = Some((idx.clone(), syntax, source.clone()));
            if large {
                self.error =
                    tr("Au-delà de 1 Mio, seule la coloration des lignes visibles est active.")
                        .into();
            } else if source
                .dir()
                .is_some_and(|dir| !worker::library(dir, key).is_file())
            {
                self.error =
                    say!("Bibliothèque absente pour {}" => "No library for {}", syntax.name());
            } else {
                let delay = if followed { 180 } else { 0 };
                self.due = Some(Instant::now() + Duration::from_millis(delay));
            }
        }
        if self.due.is_some_and(|d| Instant::now() >= d) {
            self.due = None;
            let index = idx.clone();
            let dir = source.dir().map(PathBuf::from);
            self.job = Some(Job::named(tr("Analyse syntaxique"), move |progress| {
                let mut report = analysis::analyze(dir.as_deref(), key, &index, progress)?;
                let code = Code::from_tree(&index, syntax, &report)?;
                report.colors = Vec::new();
                if !progress(100, 100) {
                    return Err(analysis::cancelled());
                }
                Ok((report, code))
            }));
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok((report, ready)) => {
                    if let Source::Folder(folder) = &source {
                        record_usage(ctx, folder, &report);
                    }
                    if syntax.model() {
                        code.sync(ctx, idx, syntax);
                    } else {
                        let old = std::mem::replace(code, ready);
                        code.restore_folds(old);
                    }
                    self.result = Some(report);
                    self.rebuild();
                }
                Err(e) => {
                    if self.result.take().is_some() {
                        *code = Default::default();
                    }
                    self.rows.clear();
                    self.error = e.to_string();
                }
            }
        }
        if self.job.is_some() || self.due.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
        if syntax.model() {
            code.sync(ctx, idx, syntax);
        }
    }
    fn rebuild(&mut self) {
        self.rows.clear();
        let needle = self.filter.to_lowercase();
        if let Some(report) = &self.result {
            self.rows.extend(
                report
                    .nodes
                    .iter()
                    .enumerate()
                    .filter(|(_, n)| {
                        (!self.sections || section(&n.kind))
                            && (needle.is_empty()
                                || n.kind.to_lowercase().contains(&needle)
                                || n.name.to_lowercase().contains(&needle))
                    })
                    .map(|(i, _)| i),
            );
        }
    }
    fn controls(&mut self, ui: &mut Ui, syntax: Syntax) {
        let folder = ui.ctx().data(|d| d.get_temp::<Folder>(folder_id()));
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(syntax.name()).color(colors().accent).strong());
            if ui
                .button(tr("Grammaires…"))
                .on_hover_text(tr("Choisir un dossier de bibliothèques Tree-sitter"))
                .clicked()
                && let Some(path) = crate::locations::Grammars
                    .dialog()
                    .set_title(tr("Dossier des grammaires Tree-sitter"))
                    .pick_folder()
            {
                self.candidate = Some(Folder::new(path));
            }
            if let Some(f) = &folder {
                ui.label(small(format!("{} / 47", f.count)))
                    .on_hover_text(f.path.display().to_string());
                if ui.button(tr("Relancer")).clicked() {
                    self.pending = None;
                }
                if ui.button(tr("Désactiver")).clicked() {
                    ui.ctx().data_mut(|d| d.remove::<Folder>(folder_id()));
                }
            }
        });
        if let Some(candidate) = &self.candidate {
            ui.label(mono(candidate.path.display().to_string(), colors().accent));
            ui.colored_label(colors().warning,say!("{} grammaires détectées. Ces bibliothèques exécutent du code natif avec vos droits. Choisissez uniquement une source de confiance." => "{} grammars detected. These libraries run native code with your permissions. Only choose a source you trust.",candidate.count));
            let folder = candidate.clone();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        folder.count > 0,
                        Button::new(tr("Activer pour cette session")),
                    )
                    .clicked()
                {
                    ui.ctx().data_mut(|d| d.insert_temp(folder_id(), folder));
                    self.candidate = None;
                    self.pending = None;
                    ui.ctx().request_repaint();
                }
                if ui.button(tr("Annuler")).clicked() {
                    self.candidate = None;
                }
            });
        } else if folder.is_none() {
            if syntax
                .key()
                .is_some_and(|key| grammars::KEYS.contains(&key))
            {
                let mut enabled = !self.simple;
                ui.checkbox(&mut enabled, tr("Utiliser la grammaire intégrée"))
                    .on_hover_text(tr("Décochez pour revenir à la coloration simple"));
                self.simple = !enabled;
            } else if syntax.key().is_some() {
                ui.label(tr(
                    "Pas de grammaire intégrée pour ce langage. La coloration simple reste active.",
                ));
            }
            ui.label(tr("Pour d’autres grammaires, choisissez le dossier contenant leurs bibliothèques. Les descriptions peuvent se trouver dans le dossier ou dans l’archive ZIP de même nom placée à côté."));
        }
        if syntax.key().is_none() {
            ui.label(small(tr(
                "Choisissez une grammaire dans la barre d’état pour analyser ce document.",
            )));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if let Some(job) = &self.job {
            ui.horizontal(|ui| crate::widgets::progress(ui, "Analyse", job));
        }
    }
    pub fn panel(
        &mut self,
        parent: &Ui,
        syntax: Syntax,
        selection: Range<u64>,
    ) -> Option<Range<u64>> {
        if !self.open {
            return None;
        }
        let mut open = true;
        let mut jump = None;
        let ctx = parent.ctx();
        crate::secondary::tool(
            ctx,
            Id::unique("syntax-tree"),
            tr("Arbre syntaxique"),
            &mut open,
            parent.is_enabled(),
            |window| {
                window
                    .default_size(vec2(513., 465.))
                    .min_size(vec2(365., 238.))
                    .default_pos(pos2((ctx.content_rect().width() - 565.).max(20.), 165.))
            },
            |ui| {
                self.controls(ui, syntax);
                self.template.controls(ui);
                if self.result.is_none() {
                    return;
                }
                ui.separator();
                let mut expand = false;
                ui.horizontal_wrapped(|ui| {
                    let mut changed = ui
                        .add(
                            TextEdit::singleline(&mut self.filter)
                                .hint_text(tr("Filtrer les nœuds…"))
                                .desired_width(155.)
                                .char_limit(64),
                        )
                        .changed();
                    changed |= ui.toggle_value(&mut self.sections, "Sections").changed();
                    if changed {
                        self.rebuild();
                    }
                    if ui.button(tr("Au curseur")).clicked() {
                        self.scroll = true;
                    }
                    expand = ui
                        .button(tr("Étendre"))
                        .on_hover_text(tr("Sélectionner le plus petit nœud englobant"))
                        .clicked();
                });
                let r = self.result.as_ref().unwrap();
                let active = enclosing(r, &selection, expand);
                if expand && let Some(i) = active {
                    jump = Some(r.nodes[i].span.clone());
                    self.scroll = true;
                }
                ui.label(small(say!(
                    "{} nœuds   ·   {} replis   ·   {} paires   ·   {} erreurs   ·   ABI {}" => "{} nodes   ·   {} folds   ·   {} pairs   ·   {} errors   ·   ABI {}",
                    r.nodes.len(),
                    r.folds.len(),
                    r.pairs.len(),
                    r.errors,
                    r.abi
                )));
                if r.partial {
                    ui.colored_label(
                        colors().warning,
                        tr("Analyse partielle. Limite de nœuds ou de captures atteinte."),
                    );
                }
                for w in &r.warnings {
                    ui.colored_label(colors().warning, w);
                }
                let height = ui
                    .spacing()
                    .interact_size
                    .y
                    .max(
                        ui.text_style_height(&TextStyle::Monospace)
                            + ui.spacing().button_padding.y * 2.,
                    )
                    .max(22.);
                let mut area = ScrollArea::vertical()
                    .id_salt("tree-list")
                    .auto_shrink(false);
                if std::mem::take(&mut self.scroll)
                    && let Some(i) = active
                {
                    let rank = self.rows.partition_point(|&j| j < i);
                    area = area.vertical_scroll_offset(
                        rank.saturating_sub(3) as f32 * (height + ui.spacing().item_spacing.y),
                    );
                }
                area.show_rows(ui, height, self.rows.len(), |ui, range| {
                    for &i in &self.rows[range] {
                        let node = &r.nodes[i];
                        let color = if node.invalid {
                            colors().warning
                        } else if section(&node.kind) {
                            colors().value
                        } else {
                            colors().text
                        };
                        let indent = if self.sections {
                            0
                        } else {
                            usize::from(node.depth.min(14))
                        };
                        let label = format!(
                            "{:08X}   {:>6}   {}{}   {}",
                            node.span.start,
                            node.span.len(),
                            "  ".repeat(indent),
                            node.kind,
                            node.name
                        );
                        let response = ui.add(
                            Button::selectable(active == Some(i), mono(label, color))
                                .truncate()
                                .min_size(vec2(ui.available_width(), height)),
                        );
                        if response
                            .on_hover_text(say!(
                                "{}   0x{:X}   ·   {} octets" => "{}   0x{:X}   ·   {} bytes",
                                node.kind,
                                node.span.start,
                                node.span.len()
                            ))
                            .clicked()
                        {
                            jump = Some(node.span.clone());
                        }
                    }
                });
            },
        );
        self.open = open;
        jump.map(|r| u64::from(r.start)..u64::from(r.end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use worker::Item;
    fn fixture() -> Report {
        let item = |kind: &str, span: Range<u32>, depth| Item {
            kind: kind.into(),
            name: if kind == "function_item" {
                "moyenne".into()
            } else {
                String::new()
            },
            span,
            depth,
            invalid: false,
        };
        Report {
            nodes: vec![
                item("source_file", 0..110, 0),
                item("function_item", 10..105, 1),
                item("block", 15..103, 2),
                item("identifier", 20..25, 3),
            ],
            folds: vec![15..103, 26..32],
            ..Default::default()
        }
    }
    #[test]
    fn selection_grows_to_parent_and_filters_preserve_ordinals() {
        let r = fixture();
        assert_eq!(enclosing(&r, &(20..21), true), Some(3));
        assert_eq!(enclosing(&r, &(20..25), true), Some(2));
        assert_eq!(enclosing(&r, &(15..103), true), Some(1));
        assert_eq!(enclosing(&r, &(0..110), true), None);
        let mut t = Tree {
            result: Some(r),
            sections: true,
            filter: "MOY".into(),
            ..Default::default()
        };
        t.rebuild();
        assert_eq!(t.rows, [1]);
        assert!(t.indent(10, 18));
        assert!(!t.indent(33, 50));
    }
    #[test]
    fn session_usage_only_reports_accepted_grammars_and_records_injections() {
        let ctx = Context::default();
        let folder = Folder {
            path: "test".into(),
            count: 4,
        };
        ctx.data_mut(|d| d.insert_temp(folder_id(), folder.clone()));
        assert!(extensions(&ctx).used.is_empty());
        let mut report = Report::default();
        report.grammars.insert("cpp".into(), 15);
        report.grammars.insert("rust".into(), 14);
        report.grammars.insert("unrecognized".into(), 14);
        record_usage(&ctx, &folder, &report);
        record_usage(&ctx, &folder, &report);
        let session = extensions(&ctx);
        assert_eq!(session.folder.as_ref().unwrap().1, 4);
        assert_eq!(session.used.len(), 2);
        assert_eq!(
            session.used[&worker::library(&folder.path, "cpp")],
            ("C / C++", 15)
        );
        ctx.data_mut(|d| d.remove::<Folder>(folder_id()));
        assert!(extensions(&ctx).folder.is_none());
        assert_eq!(extensions(&ctx).used.len(), 2);
        assert!(extensions(&Context::default()).used.is_empty());
    }

    #[test]
    fn large_file_never_launches_a_native_analysis() -> std::io::Result<()> {
        use hexaforge_core::Snapshot;
        use hexaforge_editor::lines::Layout;
        let ctx = Context::default();
        ctx.data_mut(|d| {
            d.insert_temp(
                folder_id(),
                Folder {
                    path: "/not-used".into(),
                    count: 1,
                },
            )
        });
        let source = Snapshot::bytes(vec![b'a'; (analysis::LIMIT + 1) as usize]);
        let idx = Arc::new(Index::build(&source, Layout::default(), &mut |_, _| true)?);
        let mut tree = Tree::default();
        tree.sync(&ctx, &idx, Syntax::Rust, &mut Code::default());
        assert!(tree.error.contains("1 Mio"));
        assert!(tree.due.is_none() && tree.job.is_none() && !tree.ready());
        Ok(())
    }
}
