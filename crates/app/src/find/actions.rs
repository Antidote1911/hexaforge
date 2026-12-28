use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, query::Settings, tab::Search, theme::*};
use eframe::egui::*;
use hexaforge_core::{Document, Snapshot};
use hexaforge_editor::text::{
    Encoding,
    expressions::{Plan, Request},
    filter::Filtered,
};
use hexaforge_search::{Matches, Options};
use std::{
    io,
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub(crate) enum Pattern {
    Fixed {
        text: String,
        settings: Settings,
        big: bool,
        options: Options,
    },
    Expression(Request),
}
#[derive(Clone)]
enum Hits {
    Fixed(Arc<Matches>, u64),
    Expression(Arc<Plan>),
}
impl Hits {
    fn len(&self) -> u64 {
        match self {
            Self::Fixed(list, _) => list.len(),
            Self::Expression(p) => p.hits.len() as u64,
        }
    }
    fn limited(&self) -> bool {
        match self {
            Self::Fixed(list, _) => list.len() < list.total(),
            Self::Expression(p) => p.limited,
        }
    }
    fn range(&self, rank: u64) -> Range<u64> {
        match self {
            Self::Fixed(list, w) => {
                let start = list.get(rank).unwrap();
                start..start + w
            }
            Self::Expression(p) => p.hits[rank as usize].range.clone(),
        }
    }
    fn intersects(&self, span: Range<u64>) -> bool {
        if span.is_empty() {
            return false;
        }
        match self {
            Self::Fixed(list, w) => list
                .predecessor(span.end - 1)
                .is_some_and(|(_, at)| at + w > span.start),
            Self::Expression(p) => {
                let i = p.hits.partition_point(|h| h.range.start < span.end);
                i > 0 && {
                    let r = &p.hits[i - 1].range;
                    r.end > span.start || r.start >= span.start
                }
            }
        }
    }
}

pub struct Results {
    pattern: Pattern,
    hits: Hits,
    scope: Option<Range<u64>>,
}
impl Results {
    pub fn fixed(s: &Search) -> Self {
        Self {
            pattern: Pattern::Fixed {
                text: s.query.clone(),
                settings: s.settings,
                big: s.big,
                options: s.scan_options(),
            },
            hits: Hits::Fixed(s.hits.clone(), s.width),
            scope: s.scope.clone(),
        }
    }
    pub fn expression(p: &Arc<Plan>, scope: Option<Range<u64>>) -> Self {
        let mut request = p.request.clone();
        request.replace = None;
        Self {
            pattern: Pattern::Expression(request),
            hits: Hits::Expression(p.clone()),
            scope,
        }
    }
    fn encoding(&self, default: Encoding) -> Option<Encoding> {
        match &self.pattern {
            Pattern::Expression(r) => Some(r.encoding.unwrap_or(default)),
            Pattern::Fixed {
                text,
                settings,
                big,
                ..
            } => fixed_encoding(settings.resolve(text, *big).0, default),
        }
    }
}
pub fn fixed_encoding(s: Settings, default: Encoding) -> Option<Encoding> {
    if s.mode != crate::query::Mode::Text {
        return Some(default);
    }
    Some(s.encoding.text())
}

pub enum Command {
    Mark,
    Color,
    Filter(bool),
}
pub fn menu(
    ui: &mut Ui,
    can_delete: bool,
    limited: bool,
    scoped: bool,
    encoding: Option<Encoding>,
) -> Option<Command> {
    let mut command = None;
    ui.menu_button("Actions", |ui| {
        if ui.button(tr("Créer une règle de surlignage")).clicked() {
            command = Some(Command::Color);
        }
        if ui.button(tr("Créer un signet par résultat"))
            .on_hover_text(tr("Un signet pour chaque occurrence de la liste, même non cochée"))
            .clicked()
        {
            command = Some(Command::Mark);
        }
        ui.separator();
        let enabled = can_delete && !limited && encoding.is_some();
        let button = ui.add_enabled_ui(enabled, |ui| {
            ui.menu_button(tr("Supprimer des lignes…"), |ui| {
                ui.set_max_width(320.);
                let scope = if scoped { tr("Sélection d’origine") } else { tr("Document entier") };
                ui.label(small(format!("{} · {scope}", encoding.unwrap_or_default().name())));
                ui.label(tr("Une ligne inclut son séparateur. Toutes les occurrences sont prises en compte, même non cochées."));
                if ui.button(tr("Supprimer les lignes avec résultat")).clicked() {
                    command = Some(Command::Filter(true));
                }
                if ui.button(tr("Supprimer les lignes sans résultat")).clicked() {
                    command = Some(Command::Filter(false));
                }
            });
        });
        button.response.on_disabled_hover_text(tr("Nécessite une liste complète et un texte redimensionnable en ASCII, Latin-1 ou Unicode"));
        if command.is_some() {
            ui.close();
        }
    });
    command
}
impl Command {
    pub fn execute(self, t: &mut Tab, results: Results, message: &mut String) {
        *message = self.run(t, results).unwrap_or_else(|e| e.to_string());
    }
    fn run(self, t: &mut Tab, results: Results) -> io::Result<String> {
        let count = results.hits.len();
        match self {
            Self::Mark => {
                t.bookmark_results(count, |i| results.hits.range(i))?;
                Ok(say!("{count} signet(s) ajouté(s)" => "Bookmarks added: {count}"))
            }
            Self::Color => {
                t.rules.add(results, t.doc.revision())?;
                Ok(tr("Règle de surlignage ajoutée").into())
            }
            Self::Filter(delete_matching) => {
                if !t.doc.capabilities().can_delete()
                    || t.save.is_some()
                    || results.hits.limited()
                    || count == 0
                {
                    return Err(io::Error::other(tr(
                        "Filtrage impossible avec cette liste ou ce document",
                    )));
                }
                let encoding = results
                    .encoding(t.text.encoding)
                    .ok_or_else(|| io::Error::other(tr("Encodage de ligne indisponible")))?;
                let scope = results.scope.unwrap_or(0..t.doc.len());
                let original = t.doc.snapshot().clone();
                t.save = Some(Job::blocking(tr("Filtrage des lignes"), move |progress| {
                    Filtered::prepare(
                        original,
                        scope,
                        encoding,
                        delete_matching,
                        |r| results.hits.intersects(r),
                        progress,
                    )
                    .map(Completion::Filtered)
                }));
                Ok(String::new())
            }
        }
    }
}

impl Pattern {
    fn scan(
        self,
        source: Snapshot,
        scope: Option<Range<u64>>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Hits> {
        let range = scope.map_or(0..source.len(), |r| {
            r.start.min(source.len())..r.end.min(source.len())
        });
        match self {
            Self::Fixed {
                text,
                settings,
                big,
                options,
            } => {
                let query = settings.compile(&text, big)?;
                let width = query.width() as u64;
                let list = query.scan(&source, range, options, progress)?;
                Ok(Hits::Fixed(Arc::new(list), width))
            }
            Self::Expression(r) => Ok(Hits::Expression(Arc::new(r.scan(source, range, progress)?))),
        }
    }
}

struct Rule {
    name: String,
    pattern: Pattern,
    scope: Option<Range<u64>>,
    enabled: bool,
    color: [u8; 3],
    hits: Option<Hits>,
    error: Option<String>,
    job: Option<Job<Hits>>,
}
#[derive(Default)]
pub struct Rules {
    pub open: bool,
    rules: Vec<Rule>,
    revision: u64,
    after: Option<Instant>,
}
impl Rules {
    pub fn register(&mut self, pattern: Pattern, name: &str) -> usize {
        let id = self.rules.len();
        self.rules.push(Rule {
            name: name.to_owned(),
            pattern,
            scope: None,
            enabled: true,
            color: [0; 3],
            hits: None,
            error: None,
            job: None,
        });
        id
    }
    pub fn intersects(&self, id: usize, range: Range<u64>) -> bool {
        self.rules[id]
            .hits
            .as_ref()
            .is_some_and(|h| h.intersects(range))
    }
    pub fn diagnostics(&self) -> impl Iterator<Item = String> + '_ {
        self.rules.iter().filter_map(|r| {
            if let Some(message) = &r.error {
                Some(format!("{} — {message}", r.name))
            } else if r.hits.as_ref().is_some_and(Hits::limited) {
                Some(say!("{} — liste partielle" => "{} — partial list", r.name))
            } else {
                None
            }
        })
    }
    fn add(&mut self, results: Results, revision: u64) -> io::Result<()> {
        self.invalidate(revision);
        if self.rules.len() >= 16 {
            return Err(io::Error::other(tr("Limite de 16 règles par document")));
        }
        let text = match &results.pattern {
            Pattern::Fixed { text, .. } => text,
            Pattern::Expression(r) => &r.pattern,
        };
        let palette = [
            [218, 141, 248],
            [91, 207, 182],
            [255, 179, 93],
            [115, 173, 252],
            [255, 121, 139],
        ];
        self.rules.push(Rule {
            name: text.chars().take(80).collect(),
            color: palette[self.rules.len() % palette.len()],
            pattern: results.pattern,
            scope: results.scope,
            enabled: true,
            hits: Some(results.hits),
            error: None,
            job: None,
        });
        self.open = true;
        Ok(())
    }
    pub fn invalidate(&mut self, revision: u64) {
        if self.revision == revision {
            return;
        }
        self.revision = revision;
        for rule in &mut self.rules {
            rule.job = None;
            rule.hits = None;
            rule.error = None;
        }
        self.after = (!self.rules.is_empty()).then(|| Instant::now() + Duration::from_millis(300));
    }
    pub fn busy(&self) -> bool {
        self.after.is_some() || self.rules.iter().any(|r| r.job.is_some())
    }
    pub fn poll(&mut self, doc: &Document) {
        if self.after.is_some_and(|time| time > Instant::now()) {
            return;
        }
        self.after = None;
        for rule in &mut self.rules {
            if let Some(result) = Job::poll(&mut rule.job) {
                match result {
                    Ok(hits) => rule.hits = Some(hits),
                    Err(e) => rule.error = Some(e.to_string()),
                }
            }
            if rule.job.is_some() {
                return;
            }
        }
        if let Some(rule) = self
            .rules
            .iter_mut()
            .find(|r| r.enabled && r.hits.is_none() && r.error.is_none())
        {
            let pattern = rule.pattern.clone();
            let scope = rule.scope.clone();
            let source = doc.snapshot().clone();
            rule.job = Some(Job::named(
                tr("Surlignage des résultats"),
                move |progress| pattern.scan(source, scope, progress),
            ));
        }
    }
    pub fn highlight(&self, range: Range<u64>) -> Option<Color32> {
        let rule =
            self.rules.iter().rev().find(|r| {
                r.enabled && r.hits.as_ref().is_some_and(|h| h.intersects(range.clone()))
            })?;
        let [r, g, b] = rule.color;
        Some(Color32::from_rgb(r, g, b))
    }
    pub fn show(
        &mut self,
        parent: &Ui,
        tab: crate::timeline::TabId,
        base: crate::addressing::Base,
    ) {
        if !self.open {
            return;
        }
        let mut remove = None;
        let ctx = parent.ctx();
        crate::secondary::tool(
            ctx,
            Id::unique(("find-rules", tab)),
            "Règles de surlignage",
            &mut self.open,
            parent.is_enabled(),
            |window| {
                window
                    .default_width(510.)
                    .default_pos(ctx.content_rect().center() - vec2(255., 116.))
            },
            |ui| {
                ui.label(small(tr(
                    "Ces règles sont réévaluées après chaque modification du document.",
                )));
                if self.rules.is_empty() {
                    ui.label(tr(
                        "Ajoutez une règle depuis le menu Actions des résultats.",
                    ));
                }
                ScrollArea::vertical().max_height(340.).show(ui, |ui| {
                    for (i, r) in self.rules.iter_mut().enumerate() {
                        ui.separator();
                        ui.push_id(i, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .checkbox(&mut r.enabled, "")
                                    .on_hover_text(tr("Activer la règle"))
                                    .changed()
                                {
                                    r.job = None;
                                    r.error = None;
                                }
                                ui.color_edit_button_srgb(&mut r.color);
                                ui.add(
                                    TextEdit::singleline(&mut r.name)
                                        .char_limit(128)
                                        .desired_width(175.),
                                );
                                if let Some(h) = &r.hits {
                                    ui.label(mono(
                                        say!("{} résultat(s)" => "Results: {}", h.len()),
                                        colors().accent,
                                    ));
                                    if h.limited() {
                                        ui.colored_label(colors().warning, tr("Liste limitée"));
                                    }
                                } else if r.enabled && r.error.is_none() {
                                    ui.spinner();
                                }
                                if ui.small_button(tr("Retirer")).clicked() {
                                    remove = Some(i);
                                }
                            });
                            let label = match &r.scope {
                                None => tr("Document entier").to_owned(),
                                Some(s) => format!(
                                    "0x{:X} → 0x{:X}",
                                    base.display(s.start),
                                    base.display(s.end.saturating_sub(1))
                                ),
                            };
                            let (kind, pattern) = match &r.pattern {
                                Pattern::Fixed { text, .. } => (tr("Recherche"), text),
                                Pattern::Expression(req) => ("Expression", &req.pattern),
                            };
                            ui.add(
                                Label::new(small(format!(
                                    "{label} · {kind} · {}",
                                    pattern.chars().take(100).collect::<String>()
                                )))
                                .truncate(),
                            );
                            if let Some(e) = &r.error {
                                ui.colored_label(colors().warning, e);
                            }
                        });
                    }
                });
            },
        );
        if let Some(i) = remove {
            self.rules.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    fn tab() -> Tab {
        Tab {
            doc: Document::from_bytes(b"012\n34\r\n56".to_vec(), Access::Resizable),
            ..Tab::default()
        }
    }
    fn expression(t: &Tab, pattern: &str) -> io::Result<Results> {
        let req = Request {
            pattern: pattern.to_owned(),
            multiline: true,
            ..Default::default()
        };
        let plan = req.scan(t.doc.snapshot().clone(), 0..t.doc.len(), &mut |_, _| true)?;
        Ok(Results::expression(&Arc::new(plan), None))
    }
    #[test]
    fn expression_line_filter_can_cross_terminators_and_undo_once() -> io::Result<()> {
        let mut t = tab();
        let results = expression(&t, "2\\n34")?;
        Command::Filter(true).run(&mut t, results)?;
        let Completion::Filtered(plan) = t.save.take().unwrap().join()? else {
            panic!()
        };
        assert_eq!(plan.apply(&mut t.doc)?, (2, Some(0)));
        assert_eq!(t.doc.snapshot().slice(0..2)?, b"56");
        t.doc.undo().unwrap();
        assert_eq!(t.doc.snapshot().slice(0..10)?, b"012\n34\r\n56");
        Ok(())
    }
    #[test]
    fn creating_bookmarks_is_atomic_even_with_empty_matches() -> io::Result<()> {
        let mut t = tab();
        let r = expression(&t, r"012|^")?;
        assert!(Command::Mark.run(&mut t, r).is_err());
        assert!(t.book.empty());
        let r = expression(&t, "012|34|56")?;
        Command::Mark.run(&mut t, r)?;
        assert_eq!(
            t.book.for_report(0).map(|m| m.span).collect::<Vec<_>>(),
            [0..3, 4..6, 8..10]
        );
        assert!(t.book.changed);
        Ok(())
    }
    #[test]
    fn fixed_and_variable_rules_rescan_after_a_change_and_obey_the_new_offsets() -> io::Result<()> {
        let mut t = tab();
        let r = expression(&t, "34|56")?;
        Command::Color.run(&mut t, r)?;
        t.search.query = "30 31".into();
        t.start_search()?;
        t.search.hits = Arc::new(t.search.job.take().unwrap().join()?);
        let r = Results::fixed(&t.search);
        Command::Color.run(&mut t, r)?;
        let head = t.rules.highlight(0..1);
        let body = t.rules.highlight(5..6);
        assert!(head.is_some() && body.is_some() && head != body);
        t.doc.replace(0..0, vec![0; 2], "Décalage")?;
        t.invalidate();
        assert!(t.rules.highlight(0..6).is_none());
        t.rules.after = None;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            t.poll()?;
            if !t.rules.busy() {
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(t.rules.highlight(0..1), None);
        assert_eq!(t.rules.highlight(2..3), head);
        assert_eq!(t.rules.highlight(7..8), body);
        t.rules.rules[0].enabled = false;
        assert_eq!(t.rules.highlight(7..8), None);
        Ok(())
    }
    #[test]
    fn limited_results_cannot_remove_lines() -> io::Result<()> {
        let mut t = tab();
        t.search.query = "3?".to_owned();
        t.search.options.limited = true;
        t.search.options.max_rows = 2;
        t.start_search()?;
        t.search.hits = Arc::new(t.search.job.take().unwrap().join()?);
        let list = Results::fixed(&t.search);
        assert!(list.hits.limited());
        assert!(Command::Filter(false).run(&mut t, list).is_err());
        assert!(t.save.is_none());
        Ok(())
    }
}
