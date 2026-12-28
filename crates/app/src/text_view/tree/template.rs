use super::*;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_models::language::highlight::{self, Program, Span, Tint};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const EXAMPLE: &str = include_str!("../../../../../examples/syntax/journal.bt");
#[derive(Default)]
pub(super) struct Highlighter {
    program: Option<Arc<Program>>,
    path: Option<PathBuf>,
    pending: Option<Arc<Index>>,
    due: Option<Instant>,
    job: Option<Job<Vec<Span>>>,
    ranges: Vec<Span>,
    error: String,
}
fn color(tint: Tint) -> Color32 {
    match tint {
        Tint::Keyword => colors().accent,
        Tint::Type => colors().value,
        Tint::String => crate::theme::readable(189, 216, 139),
        Tint::Comment => colors().muted,
        Tint::Number => colors().warning,
        Tint::Function => crate::theme::readable(206, 173, 255),
        Tint::Error => crate::theme::readable(255, 111, 118),
        Tint::Text => colors().text,
        Tint::Bgr(n) => crate::theme::readable(n as u8, (n >> 8) as u8, (n >> 16) as u8),
    }
}
fn load(path: &Path) -> io::Result<String> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other(tr(
            "Choisissez un fichier de modèle ordinaire",
        )));
    }
    let mut text = String::new();
    File::open(path)?
        .take(highlight::MAX_TEMPLATE as u64 + 1)
        .read_to_string(&mut text)?;
    Ok(text)
}
impl Highlighter {
    pub fn at(&self, at: u64) -> (Option<Color32>, Option<Color32>) {
        let index = self.ranges.partition_point(|r| u64::from(r.end) <= at);
        if let Some(span) = self.ranges.get(index).filter(|r| u64::from(r.start) <= at) {
            (
                span.style.foreground.map(color),
                span.style.background.map(color),
            )
        } else {
            (None, None)
        }
    }
    fn select(&mut self, path: Option<PathBuf>) {
        let code = path
            .as_deref()
            .map(load)
            .unwrap_or_else(|| Ok(EXAMPLE.to_owned()));
        *self = Self {
            path,
            ..Self::default()
        };
        match code.and_then(|s| Program::parse(&s).map_err(io::Error::other)) {
            Ok(p) => self.program = Some(Arc::new(p)),
            Err(e) => self.error = e.to_string(),
        }
    }
    pub fn sync(&mut self, ctx: &Context, idx: &Arc<Index>) {
        let Some(program) = &self.program else {
            return;
        };
        if !self.pending.as_ref().is_some_and(|old| {
            old.layout.encoding == idx.layout.encoding && old.source.same_root(&idx.source)
        }) {
            self.pending = Some(Arc::clone(idx));
            self.ranges.clear();
            self.job = None;
            self.error.clear();
            self.due = Some(Instant::now() + Duration::from_millis(100));
        }
        if self.due.is_some_and(|at| Instant::now() >= at) {
            self.due = None;
            let source = Arc::clone(idx);
            let rules = Arc::clone(program);
            self.job = Some(Job::named(tr("Coloration par modèle"), move |progress| {
                rules.paint(
                    &source.source,
                    source.layout.encoding,
                    source.start,
                    progress,
                )
            }));
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(items) => self.ranges = items,
                Err(e) => self.error = e.to_string(),
            }
        }
        if self.job.is_some() || self.due.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }
    pub fn controls(&mut self, ui: &mut Ui) {
        ui.separator();
        ui.label(small(tr("COLORATION PAR MODÈLE")));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Charger un modèle…"))
                .on_hover_text(tr("Modèle de syntaxe UTF-8 avec HighlightLineRealtime"))
                .clicked()
                && let Some(file) = crate::locations::Syntax
                    .dialog()
                    .add_filter(tr("Modèles de coloration"), &["bt"])
                    .pick_file()
            {
                self.select(Some(file));
                ui.ctx().request_repaint();
            }
            if ui.button(tr("Exemple · journal")).clicked() {
                self.select(None);
                ui.ctx().request_repaint();
            }
            if self.path.is_some() && ui.button(tr("Relire")).clicked() {
                self.select(self.path.clone());
                ui.ctx().request_repaint();
            }
            if (self.program.is_some() || self.path.is_some()) && ui.button(tr("Retirer")).clicked()
            {
                *self = Default::default();
            }
        });
        if let Some(p) = &self.program {
            let name = self
                .path
                .as_deref()
                .and_then(Path::file_name)
                .and_then(|x| x.to_str())
                .unwrap_or("journal.bt");
            ui.horizontal_wrapped(|ui| {
                ui.label(mono(name, colors().accent));
                ui.label(small(say!(
                    "{} règles   ·   {} plages" => "{} rules   ·   {} ranges",
                    p.count(),
                    self.ranges.len()
                )));
                if self.job.is_some() || self.due.is_some() {
                    ui.spinner();
                }
            });
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        } else if self.program.is_none() {
            ui.label(small(tr("Les règles HighlightLineRealtime colorent le texte de cette vue sans modifier ses octets.")));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use hexaforge_editor::{lines::Layout, text::Encoding};
    #[test]
    fn refresh_changes_revision_and_keeps_raw_offsets_across_wraps() -> io::Result<()> {
        let ctx = Context::default();
        let mut h = Highlighter::default();
        h.select(None);
        for (text, expected) in [("ALERTE", true), ("abcdef", false)] {
            let bytes = Encoding::Utf16Le.bytes(text)?;
            let index = Arc::new(Index::build(
                &Snapshot::bytes(bytes),
                Layout {
                    words: false,
                    encoding: Encoding::Utf16Le,
                    tab: 4,
                    columns: 3,
                },
                &mut |_, _| true,
            )?);
            h.sync(&ctx, &index);
            assert!(h.ranges.is_empty());
            h.due = Some(Instant::now());
            h.sync(&ctx, &index);
            if let Some(job) = h.job.take() {
                h.ranges = job.join()?;
            }
            assert_eq!(h.at(0).0.is_some(), expected);
            assert_eq!(h.at(10).0.is_some(), expected);
            assert_eq!(h.at(12).0, None);
        }
        Ok(())
    }
}
