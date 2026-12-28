use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Origin {
    tab: TabId,
    name: String,
    path: Option<PathBuf>,
    language: Language,
    problem: Option<Problem>,
    roots: std::sync::Arc<std::collections::BTreeMap<PathBuf, PathBuf>>,
}
#[derive(Clone)]
struct Problem {
    line: usize,
    included: Option<(PathBuf, usize)>,
    base: Option<PathBuf>,
    message: String,
}
impl Origin {
    pub fn clear_error(&mut self) {
        self.problem = None;
    }
    pub fn show(&self, ui: &mut Ui, tree: bool) -> Option<Command> {
        let mut command = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Source"))
                .on_hover_text(tr("Ouvrir le code du modèle"))
                .clicked()
            {
                command = Some(Command::InspectorSource(false));
            }
            if let Some(issue) = &self.problem {
                let (name, line) = issue.included.as_ref().map_or_else(
                    || (self.name.clone(), issue.line),
                    |(p, n)| (p.display().to_string(), *n),
                );
                if ui
                    .button(
                        RichText::new(say!("Ligne {line}" => "Line {line}"))
                            .color(colors().warning),
                    )
                    .on_hover_text(format!("{name}\n{}", issue.message))
                    .clicked()
                {
                    command = Some(Command::InspectorSource(true));
                }
                ui.add(Label::new(small(&name)).truncate())
                    .on_hover_text(name);
                if !tree {
                    ui.colored_label(colors().warning, &issue.message);
                }
            } else {
                ui.add(Label::new(small(&self.name)).truncate())
                    .on_hover_text(&self.name);
            }
        });
        ui.separator();
        command
    }
}
impl Runner {
    pub(super) fn origin(&self, tabs: &[Tab], problem: Option<&language::Error>) -> Option<Origin> {
        let src = &tabs[find(tabs, self.source)?];
        Some(Origin {
            tab: src.id,
            name: src.title(),
            path: src.doc.path().map(Path::to_owned),
            language: self.language,
            roots: std::sync::Arc::new(self.include_roots.clone()),
            problem: problem.map(|e| Problem {
                line: e.line,
                base: e
                    .included
                    .as_ref()
                    .and_then(|(file, _)| self.include_roots.get(file))
                    .cloned(),
                included: e.included.clone(),
                message: e.message.clone(),
            }),
        })
    }
}

pub(super) fn line_range(bytes: &[u8], line: usize) -> io::Result<Range<u64>> {
    let line = line.max(1);
    let mut start = 0;
    for _ in 1..line {
        let Some(n) = bytes[start..].iter().position(|b| *b == b'\n') else {
            return Err(io::Error::other(tr("La ligne du diagnostic n’existe plus")));
        };
        start += n + 1;
    }
    let end = bytes[start..]
        .iter()
        .position(|b| matches!(*b, b'\r' | b'\n'))
        .map_or(bytes.len(), |n| start + n);
    let start = if start == 0 && bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        3
    } else {
        start
    };
    Ok(start as u64..end as u64)
}

impl App {
    pub(super) fn open_origin(&mut self, index: usize, diagnostic: bool) -> io::Result<()> {
        let link = self.tabs[index]
            .structure
            .origin
            .clone()
            .ok_or_else(|| io::Error::other(tr("Aucune source associée")))?;
        let problem = link.problem.as_ref().filter(|_| diagnostic);
        self.open_model_location(&link, problem, tr("Diagnostic du modèle"))
    }
    pub(crate) fn open_variable_line(&mut self, index: usize, line: usize) -> io::Result<()> {
        let tab = &self.tabs[index];
        let link = tab
            .structure
            .origin
            .clone()
            .ok_or_else(|| io::Error::other(tr("Aucune source associée")))?;
        let report = tab
            .structure
            .snapshot(tab.doc.revision())
            .ok_or_else(|| io::Error::other(tr("Résultats périmés")))?;
        let (file, line) = report.variables.sources.location(line);
        let location = Problem {
            line,
            included: file.map(|p| (p.to_owned(), line)),
            base: file.and_then(|p| link.roots.get(p)).cloned(),
            message: String::new(),
        };
        self.open_model_location(&link, Some(&location), tr("Source de la variable"))
    }
    fn open_model_location(
        &mut self,
        link: &Origin,
        problem: Option<&Problem>,
        reason: &'static str,
    ) -> io::Result<()> {
        let source = find(&self.tabs, Some(link.tab));
        let root = source
            .and_then(|i| self.tabs[i].doc.path())
            .or(link.path.as_deref());
        let (index, path, line) =
            if let Some((file, line)) = problem.and_then(|e| e.included.as_ref()) {
                let base = problem
                    .and_then(|e| e.base.as_deref())
                    .or_else(|| root.and_then(Path::parent))
                    .ok_or_else(|| io::Error::other(tr("Dossier d’inclusion indisponible")))?;
                let metadata = permission::open_relative(base, file)?.metadata()?;
                if !metadata.is_file() || metadata.len() > language::MAX_SOURCE as u64 {
                    return Err(io::Error::other(tr(
                        "Source incluse indisponible ou trop grande",
                    )));
                }
                (None, Some(base.join(file)), Some(*line))
            } else {
                (source, root.map(Path::to_owned), problem.map(|e| e.line))
            };
        if let Some(idx) = index.or_else(|| {
            path.as_deref()
                .and_then(|p| self.tabs.iter().position(|t| t.doc.path() == Some(p)))
        }) {
            self.active = idx;
        } else {
            let path = path
                .ok_or_else(|| io::Error::other(tr("L’onglet du modèle sans nom a été fermé")))?;
            if !path.is_file() {
                return Err(io::Error::other(say!(
                    "Source introuvable — {}" => "Source not found — {}",
                    path.display()
                )));
            }
            if !self.open_with(path, self.files.options().opening) {
                return Ok(());
            }
        }
        let t = &mut self.tabs[self.active];
        if !t.text.visible {
            t.toggle_text()?;
        }
        t.text.model_syntax(link.language);
        if let Some(n) = line {
            if t.doc.len() > language::MAX_SOURCE as u64 {
                return Err(io::Error::other(tr("Modèle modifié, plus de 1 Mio")));
            }
            let source = t.doc.snapshot().slice(0..t.doc.len())?;
            let span = line_range(&source, n)?;
            t.clear_columns();
            if span.is_empty() {
                t.cursor.go(span.start, false, t.doc.len());
            } else {
                t.cursor.select(span);
            }
            t.reason = Some(reason);
            self.message = say!("{} · ligne {n}" => "{} · line {n}", t.title());
        }
        Ok(())
    }
}
