pub mod debugger;
mod origin;
mod repository;
pub use debugger::Tool;
pub use origin::Origin;
mod permission;
use crate::{App, Tab, job::Job, theme::*, timeline::TabId, widgets};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Placement, Request},
};
use permission::{PendingRead, Step};
use std::{
    collections::VecDeque,
    io,
    ops::Range,
    time::{Duration, Instant},
};

fn find(tabs: &[Tab], id: Option<TabId>) -> Option<usize> {
    tabs.iter().position(|t| Some(t.id) == id)
}
struct Input {
    source: Option<(TabId, Snapshot)>,
    source_path: Option<std::path::PathBuf>,
    target: TabId,
    data: Snapshot,
    request: Request,
}
impl Input {
    fn same(&self, other: &Self) -> bool {
        self.source_path == other.source_path
            && self.target == other.target
            && self.data.same_root(&other.data)
            && self.request.revision == other.request.revision
            && self.request.big == other.request.big
            && self.request.language == other.request.language
            && self.request.range == other.request.range
            && self.request.placement == other.request.placement
            && match (&self.source, &other.source) {
                (None, None) => true,
                (Some((a, x)), Some((b, y))) => a == b && x.same_root(y),
                _ => false,
            }
    }
}
#[derive(Default)]
pub struct Runner {
    debug: Option<debugger::Session>,
    pub repository: repository::Repository,
    pub visible: bool,
    language: Language,
    source: Option<TabId>,
    target: Option<TabId>,
    scope: Option<Range<u64>>,
    place: bool,
    ty: String,
    count: u64,
    offset: u64,
    array: bool,
    auto: bool,
    pending: Option<Instant>,
    last: Option<Input>,
    job: Option<Job<Step>>,
    permission: Option<PendingRead>,
    follow: bool,
    line: Option<usize>,
    console: VecDeque<(String, bool)>,
}
pub enum Command {
    InspectorSource(bool),
    Open,
    New(Language),
    Edit,
    Line,
    Target,
    Run,
}
impl Runner {
    pub fn link(&self) -> Option<(TabId, TabId)> {
        if !self.visible || self.place {
            return None;
        }
        Some((self.source?, self.target?))
    }
    pub fn suggest(&mut self, target: &Tab, source: &Tab) {
        self.visible = true;
        self.stop_automation();
        self.place = false;
        self.select_target(target);
        self.select_source(source);
        self.log(
            "Modèle ouvert · vérifiez la source puis appliquez le modèle",
            false,
        );
    }
    fn log(&mut self, text: impl Into<String>, error: bool) {
        if self.console.len() == 40 {
            self.console.pop_front();
        }
        self.console.push_back((text.into(), error));
    }
    fn select_source(&mut self, t: &Tab) {
        self.source = Some(t.id);
        self.language = t.language.unwrap_or_default();
        if self.target == self.source {
            self.target = None;
            self.scope = None;
        }
    }
    fn select_target(&mut self, t: &Tab) {
        self.target = Some(t.id);
        self.scope = None;
        self.offset = t.cursor.pos;
    }
    fn initialize(&mut self, tabs: &[Tab], active: usize) {
        self.visible = true;
        let current = &tabs[active];
        if current.language.is_some() {
            self.select_source(current);
        } else if self.source != Some(current.id) {
            self.select_target(current);
        }
        if find(tabs, self.source).is_none()
            && let Some(src) = tabs
                .iter()
                .rev()
                .find(|t| t.language.is_some() && self.target != Some(t.id))
        {
            self.select_source(src);
        }
        if find(tabs, self.target).is_none()
            && let Some(t) = tabs
                .iter()
                .rev()
                .find(|t| Some(t.id) != self.source && t.language.is_none())
        {
            self.select_target(t);
        }
        if self.count == 0 {
            self.count = 4;
        }
    }
    fn capture(&self, tabs: &[Tab]) -> io::Result<Input> {
        let target = find(tabs, self.target)
            .ok_or_else(|| io::Error::other("Choisissez le document à analyser"))?;
        let t = &tabs[target];
        let source = match find(tabs, self.source) {
            Some(i) => {
                if i == target {
                    return Err(io::Error::other("Choisissez deux onglets distincts"));
                }
                let s = &tabs[i];
                if s.doc.len() > language::MAX_SOURCE as u64 {
                    return Err(io::Error::other("Source du modèle limitée à 1 Mio"));
                }
                if s.external || s.loading {
                    return Err(io::Error::other("Vérifiez le modèle avant de l’appliquer"));
                }
                Some((s.id, s.doc.snapshot().clone()))
            }
            None if self.place && self.source.is_none() => None,
            _ => return Err(io::Error::other("Ouvrez ou créez un modèle")),
        };
        if t.external || t.loading {
            return Err(io::Error::other("Vérifiez le document avant de l’analyser"));
        }
        let range = if self.place {
            self.offset..t.doc.len()
        } else {
            self.scope.clone().unwrap_or(0..t.doc.len())
        };
        let mut request = Request::new(self.language, range);
        request.revision = t.doc.revision();
        request.big = t.big;
        if self.place {
            request.placement = Some(Placement {
                ty: self.ty.trim().to_owned(),
                count: self.array.then_some(self.count),
            });
        }
        let source_path = find(tabs, self.source)
            .and_then(|i| tabs[i].source_path())
            .map(std::path::absolute)
            .transpose()?;
        Ok(Input {
            source_path,
            source,
            target: t.id,
            data: t.doc.snapshot().clone(),
            request,
        })
    }
    fn launch(&mut self, tabs: &mut [Tab], follow: bool) -> io::Result<()> {
        self.launch_mode(tabs, follow, false)
    }
    fn launch_mode(&mut self, tabs: &mut [Tab], follow: bool, debug: bool) -> io::Result<()> {
        let input = self.capture(tabs)?;
        self.debug = None;
        let worker = if debug { self.connect(tabs) } else { None };
        self.pending = None;
        self.follow = follow;
        self.line = None;
        let t = tabs.iter_mut().find(|t| t.id == input.target).unwrap();
        t.structure.clear_model();
        self.log(format!("Évaluation sur « {} »", t.title()), false);
        self.permission = None;
        self.job = Some(input.start(None, worker));
        self.last = Some(input);
        Ok(())
    }

    pub fn poll(
        &mut self,
        tabs: &mut [Tab],
        active: &mut usize,
        inspector: &mut bool,
        ctx: &Context,
    ) {
        if self.last.is_none() && !(self.visible && self.auto) {
            return;
        }
        let current = self.capture(tabs).ok();
        let changed = match (&current, &self.last) {
            (Some(cur), Some(last)) => !cur.same(last),
            (None, None) => false,
            _ => true,
        };
        if changed {
            self.debug = None;
            if let Some(last) = self.last.take()
                && let Some(t) = tabs.iter_mut().find(|t| t.id == last.target)
            {
                t.structure.clear_model();
                self.log("Données ou paramètres modifiés · résultats périmés", false);
            }
            self.job = None;
            self.permission = None;
            self.line = None;
            if self.visible && self.auto && current.is_some() {
                self.pending = Some(Instant::now());
                self.last = current;
            }
        }
        if !self.visible || !self.auto {
            if self.pending.take().is_some() {
                self.last = None;
            }
        } else if let Some(start) = self.pending {
            let delay = Duration::from_millis(350);
            if start.elapsed() >= delay {
                if let Err(e) = self.launch(tabs, false) {
                    self.log(e.to_string(), true);
                }
            } else {
                ctx.request_repaint_after(delay - start.elapsed().min(delay));
            }
        }
        self.stopped_line(tabs, active);
        if let Some(result) = Job::poll(&mut self.job) {
            if !matches!(result, Ok(Step::Permission(_))) {
                self.debug = None;
            }
            match result {
                Ok(Step::Permission(read)) => {
                    self.auto = false;
                    if self.follow && self.visible {
                        self.permission = Some(read);
                    } else {
                        self.log("Inclusion externe · mode automatique arrêté. Appliquez manuellement pour vérifier la demande.",true);
                    }
                }
                Ok(Step::Evaluate(Ok(report))) => {
                    if let Some(i) = find(tabs, self.target) {
                        let n = count_fields(&report.root) - 1;
                        self.log(
                            format!(
                                "{n} champs · {} · {}",
                                self.language.name(),
                                tabs[i].title()
                            ),
                            false,
                        );
                        if self.follow && self.visible {
                            *active = i;
                            *inspector = true;
                        }
                        tabs[i].structure.apply(report);
                        tabs[i].structure.origin = self.origin(tabs, None);
                    }
                }
                Ok(Step::Evaluate(Err(e))) => {
                    self.line = Some(e.included.as_ref().map_or(e.line, |(_, line)| *line));
                    let message = if e.included.is_some() {
                        format!("{} · inclusion à la ligne {} du modèle", e.message, e.line)
                    } else {
                        e.to_string()
                    };
                    if let Some(i) = find(tabs, self.target)
                        && let Some(origin) = self.origin(tabs, Some(&e))
                    {
                        let revision = tabs[i].doc.revision();
                        tabs[i]
                            .structure
                            .failed(self.language, revision, origin, message.clone());
                        if self.follow && self.visible {
                            *inspector = true;
                        }
                    }
                    self.log(message, true);
                }
                Err(e) => self.log(e.to_string(), true),
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, tabs: &[Tab], shortcut: &str) -> Option<Command> {
        let mut command = None;
        let src = find(tabs, self.source);
        let target = find(tabs, self.target);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Modèles").color(colors().accent).strong());
            ui.menu_button("Nouveau", |ui| {
                for lang in [Language::Pattern, Language::Template] {
                    if ui.button(lang.name()).clicked() {
                        command = Some(Command::New(lang));
                        ui.close();
                    }
                }
            });
            if ui.button("Ouvrir…").clicked() {
                command = Some(Command::Open);
            }
            ComboBox::from_id_salt("model-source")
                .width(155.)
                .selected_text(src.map_or_else(|| "Aucun modèle".into(), |i| tabs[i].title()))
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(self.source.is_none(), "Sans modèle")
                        .clicked()
                    {
                        self.source = None;
                    }
                    for (i, t) in tabs.iter().enumerate() {
                        if (t.text.visible || t.language.is_some())
                            && Some(t.id) != self.target
                            && ui.selectable_label(Some(i) == src, t.title()).clicked()
                        {
                            self.select_source(t);
                        }
                    }
                });
            if ui
                .add_enabled(src.is_some(), Button::new("Éditer"))
                .clicked()
            {
                command = Some(Command::Edit);
            }
            ComboBox::from_id_salt("model-language")
                .selected_text(self.language.name())
                .width(139.)
                .show_ui(ui, |ui| {
                    for lang in [Language::Pattern, Language::Template] {
                        ui.selectable_value(&mut self.language, lang, lang.name());
                    }
                });
            ui.separator();
            ui.label(small("CIBLE"));
            ComboBox::from_id_salt("model-target")
                .width(166.)
                .selected_text(target.map_or_else(|| "Choisir…".into(), |i| tabs[i].title()))
                .show_ui(ui, |ui| {
                    for (i, t) in tabs.iter().enumerate() {
                        if self.source != Some(t.id)
                            && ui.selectable_label(Some(i) == target, t.title()).clicked()
                        {
                            self.select_target(t);
                        }
                    }
                });
            if ui
                .add_enabled(target.is_some(), Button::new("Voir"))
                .clicked()
            {
                command = Some(Command::Target);
            }
            if ui
                .add_enabled(
                    target.is_some() && (src.is_some() || self.place),
                    Button::new("Appliquer").fill(colors().selection),
                )
                .on_hover_text(shortcut)
                .clicked()
            {
                command = Some(Command::Run);
            }
            if ui
                .checkbox(&mut self.auto, "Auto")
                .on_hover_text("Relancer après modification des données ou du modèle")
                .changed()
                && self.auto
                && self.job.is_none()
            {
                self.last = None;
            }
            if ui
                .button("×")
                .on_hover_text("Masquer les modèles")
                .clicked()
            {
                self.visible = false;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .selectable_label(!self.place && self.scope.is_none(), "Document")
                .clicked()
            {
                self.place = false;
                self.scope = None;
            }
            if let Some(i) = target {
                let t = &tabs[i];
                let r = t.cursor.selection(t.doc.len());
                if ui
                    .add_enabled(
                        r.is_some(),
                        Button::selectable(!self.place && self.scope.is_some(), "Sélection"),
                    )
                    .on_hover_text("Mémoriser la plage actuelle de la cible")
                    .clicked()
                {
                    self.scope = r;
                    self.place = false;
                }
                if ui
                    .selectable_label(self.place, "Placer au curseur")
                    .on_hover_text("Reprendre la position actuelle dans la cible")
                    .clicked()
                {
                    self.offset = t.cursor.pos;
                    self.place = true;
                    if self.ty.is_empty() {
                        self.ty = if self.language == Language::Pattern {
                            "u32"
                        } else {
                            "uint"
                        }
                        .into();
                    }
                }
                if self.place {
                    ui.label(mono(
                        format!("0x{:X}", t.base.display(self.offset)),
                        colors().accent,
                    ));
                    ui.add(
                        TextEdit::singleline(&mut self.ty)
                            .desired_width(95.)
                            .char_limit(128)
                            .hint_text("Type"),
                    );
                    ui.checkbox(&mut self.array, "Tableau");
                    if self.array {
                        ui.add(DragValue::new(&mut self.count).range(1..=20000));
                    }
                    ui.label(small(if t.big { "BE" } else { "LE" }));
                } else if let Some(r) = &self.scope {
                    ui.label(mono(
                        format!("0x{:X} · {} o", t.base.display(r.start), r.end - r.start),
                        colors().muted,
                    ));
                }
            }
            ui.separator();
            if let Some(line) = self.source.and_then(|id| self.debug_location(id)) {
                ui.colored_label(colors().warning, format!("En pause · ligne {line}"));
            } else if let Some(job) = &self.job {
                widgets::progress(ui, "Évaluation", job);
            } else {
                ui.menu_button("Console", |ui| {
                    ui.set_width(440.);
                    if ui.button("Effacer").clicked() {
                        self.console.clear();
                    }
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        for (msg, error) in self.console.iter().rev() {
                            ui.label(mono(
                                msg,
                                if *error {
                                    colors().warning
                                } else {
                                    colors().muted
                                },
                            ));
                        }
                    });
                });
                if let Some(line) = self.line
                    && ui.button(format!("Ligne {line}")).clicked()
                {
                    command = Some(Command::Line);
                }
                if let Some((msg, error)) = self.console.back() {
                    ui.add(
                        Label::new(mono(
                            msg,
                            if *error {
                                colors().warning
                            } else {
                                colors().value
                            },
                        ))
                        .truncate(),
                    )
                    .on_hover_text(msg);
                } else {
                    ui.label(small(
                        "Ouvrez un fichier .bt, .hexpat ou .pat, ou placez directement un type.",
                    ));
                }
            }
        });
        command
    }
}
fn count_fields(field: &hexaforge_models::Field) -> usize {
    1 + field.children.iter().map(count_fields).sum::<usize>()
}

impl App {
    pub fn toggle_models(&mut self) {
        if self.models.visible {
            self.models.visible = false;
        } else {
            self.models.initialize(&self.tabs, self.active);
        }
    }
    pub fn model_command(&mut self, command: Command) -> io::Result<()> {
        if !self.models.visible && !matches!(command, Command::InspectorSource(_)) {
            self.models.initialize(&self.tabs, self.active);
        }
        match command {
            Command::InspectorSource(problem) => self.open_origin(self.active, problem)?,
            Command::Line
                if let Some(i) = find(&self.tabs, self.models.target)
                    && self.tabs[i].structure.origin.is_some()
                    && self.models.line.is_some() =>
            {
                self.open_origin(i, true)?
            }
            Command::Open => {
                let Some(path) = rfd::FileDialog::new()
                    .add_filter("Modèles binaires", &["hexpat", "pat", "bt"])
                    .pick_file()
                else {
                    return Ok(());
                };
                if !self.open_with(path, self.files.options().opening) {
                    return Ok(());
                }
                self.models.select_source(&self.tabs[self.active]);
            }
            Command::New(language) => {
                self.new_tab();
                let t = &mut self.tabs[self.active];
                t.language = Some(language);
                t.alias = format!("Modele-{}.{}", t.untitled, language.extension());
                let code = match language {
                    Language::Template => "LittleEndian();\nuint valeur;\n",
                    Language::Pattern => "#pragma endian little\n\nu32 valeur @ 0x00;\n",
                };
                t.doc
                    .replace(0..0, code.as_bytes().to_vec(), "Nouveau modèle")?;
                t.toggle_text()?;
                t.text.model_syntax(language);
                self.models.select_source(t);
            }
            Command::Run => self.models.launch(&mut self.tabs, true)?,
            Command::Edit | Command::Line => {
                if let Some(i) = find(&self.tabs, self.models.source) {
                    self.active = i;
                    let t = &mut self.tabs[i];
                    if !t.text.visible {
                        t.toggle_text()?;
                    }
                    t.text.model_syntax(self.models.language);
                    if matches!(command, Command::Line)
                        && let Some(n) = self.models.line
                    {
                        let index = t.text.ready(&t.doc)?;
                        let line = index.line((n as u64).min(index.lines))?;
                        t.cursor.select(line.start..line.content_end);
                        t.reason = Some("Diagnostic du modèle");
                    }
                }
            }
            Command::Target => {
                if let Some(i) = find(&self.tabs, self.models.target) {
                    self.active = i;
                    self.inspector = true;
                    self.tabs[i].structure.visible = true;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn wait(app: &mut App, ctx: &Context) {
        let start = Instant::now();
        loop {
            app.models
                .poll(&mut app.tabs, &mut app.active, &mut app.inspector, ctx);
            if app.models.job.is_none() && app.models.pending.is_none() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    fn session(ctx: &Context) -> App {
        let mut app = App::new(ctx);
        app.tabs[0].doc = Document::from_bytes(vec![1, 2, 3, 4, 5, 6, 7, 8], Access::Resizable);
        app.model_command(Command::New(Language::Pattern)).unwrap();
        app
    }
    #[test]
    fn run_edit_follow_error_and_retry() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = session(&ctx);
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert_eq!(app.active, 0);
        let value = &app.tabs[0].structure.report().unwrap().root.children[0];
        assert_eq!(value.value, "67305985");
        app.model_command(Command::Edit)?;
        let t = &mut app.tabs[1];
        let end = t.doc.len();
        t.doc
            .replace(end..end, b"u32 casse @ 7;".to_vec(), "Test")?;
        wait(&mut app, &ctx);
        assert!(app.tabs[0].structure.report().is_none());
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert_eq!(app.models.line, Some(4));
        app.model_command(Command::Line)?;
        assert_eq!(app.active, 1);
        assert_eq!(app.tabs[1].payload()?.text, "u32 casse @ 7;");
        app.tabs[1].doc.undo();
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.models.line.is_none());
        assert_eq!(app.active, 0);
        Ok(())
    }

    #[test]
    fn stale_reports_are_discarded_even_when_revisions_match() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = session(&ctx);
        app.model_command(Command::Run)?;
        app.tabs[0].doc = Document::from_bytes(vec![0; 8], Access::Resizable);
        wait(&mut app, &ctx);
        assert!(app.tabs[0].structure.report().is_none());
        app.models.auto = true;
        wait(&mut app, &ctx);
        assert_eq!(
            app.tabs[0].structure.report().unwrap().root.children[0].value,
            "0"
        );
        app.tabs[0].doc.replace(0..1, vec![42], "Test")?;
        wait(&mut app, &ctx);
        assert_eq!(
            app.tabs[0].structure.report().unwrap().root.children[0].value,
            "42"
        );
        assert_eq!(app.active, 1);
        Ok(())
    }

    #[test]
    fn builtins_and_user_types_can_be_placed_at_the_cursor() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = session(&ctx);
        app.models.place = true;
        app.models.ty = "Pair".into();
        app.models.offset = 3;
        app.models.count = 2;
        app.models.array = true;
        app.tabs[1].doc =
            Document::from_bytes(b"struct Pair { u8 a; u8 b; };".to_vec(), Access::Resizable);
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        let root = &app.tabs[0].structure.report().unwrap().root;
        assert_eq!(root.range, 3..7);
        assert_eq!(root.at(6).unwrap().path, "valeur[1].b");
        app.models.source = None;
        app.models.ty = "u16".into();
        app.models.array = false;
        app.tabs[0].big = true;
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        let f = app.tabs[0].structure.report().unwrap().root.at(3).unwrap();
        assert_eq!(f.value, "1029");
        assert!(f.big);
        Ok(())
    }
    fn include_session(ctx: &Context, dir: &std::path::Path) -> io::Result<App> {
        std::fs::write(dir.join("frame.bin"), [1, 2, 3, 4])?;
        std::fs::write(dir.join("main.bt"), "#include <word.bt>\nWord length;")?;
        let mut app = App::new(ctx);
        app.open(dir.join("frame.bin"));
        app.open(dir.join("main.bt"));
        app.model_command(Command::Run)?;
        wait(&mut app, ctx);
        Ok(app)
    }
    #[test]
    fn inspector_reopens_the_saved_source_even_when_runner_is_closed() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let ctx = Context::default();
        std::fs::write(d.path().join("word.bt"), "typedef ushort Word;")?;
        let mut app = include_session(&ctx, d.path())?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert!(app.tabs[0].structure.origin.is_some());
        app.models.visible = false;
        app.active = 1;
        app.remove();
        wait(&mut app, &ctx);
        assert_eq!(app.tabs.len(), 1);
        app.model_command(Command::InspectorSource(false))?;
        assert_eq!(app.tabs[app.active].source_name(), "main.bt");
        assert!(app.tabs[app.active].text.visible && !app.models.visible);
        assert!(app.models.job.is_none() && !app.models.waiting());
        Ok(())
    }
    #[test]
    fn failing_include_opens_exact_line_without_automatic_rerun() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let ctx = Context::default();
        std::fs::write(
            d.path().join("word.bt"),
            "// en-tête\r\nuint introuvable[200];\r\ntypedef ushort Word;",
        )?;
        let mut app = include_session(&ctx, d.path())?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert!(app.models.line.is_some());
        app.active = 0;
        app.model_command(Command::InspectorSource(true))?;
        let t = &app.tabs[app.active];
        assert_eq!(t.source_name(), "word.bt");
        assert_eq!(t.payload()?.text, "uint introuvable[200];");
        assert!(!app.models.waiting() && app.models.job.is_none());
        Ok(())
    }
    #[test]
    fn includes_need_one_explicit_decision_per_file_and_run() -> io::Result<()> {
        let ctx = Context::default();
        let d = tempfile::tempdir()?;
        let mut app = include_session(&ctx, d.path())?;
        assert!(app.models.waiting());
        assert_eq!(
            app.models.permission.as_ref().unwrap().path(),
            d.path().join("word.bt")
        );
        app.models.decide_read(&app.tabs, false);
        assert!(app.models.job.is_none());
        assert!(app.tabs[0].structure.report().is_none());
        assert!(app.models.console.back().unwrap().0.contains("refusée"));
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        std::fs::write(d.path().join("word.bt"), "#include <base.bt>")?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert_eq!(
            app.models.permission.as_ref().unwrap().path(),
            d.path().join("base.bt")
        );
        std::fs::write(d.path().join("base.bt"), "typedef ushort Word;")?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert_eq!(
            app.tabs[0].structure.report().unwrap().root.children[0].value,
            "513"
        );
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.models.waiting());
        Ok(())
    }
    #[test]
    fn source_changes_and_project_switch_cancel_a_pending_decision() -> io::Result<()> {
        let ctx = Context::default();
        let d = tempfile::tempdir()?;
        let mut app = include_session(&ctx, d.path())?;
        app.tabs[1].doc.replace(0..0, b" ".to_vec(), "Test")?;
        app.models.decide_read(&app.tabs, true);
        assert!(app.models.job.is_none());
        assert!(app.models.console.back().unwrap().0.contains("annulée"));
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.models.waiting());
        app.models.stop_automation();
        app.models.decide_read(&app.tabs, true);
        assert!(!app.models.waiting() && app.models.job.is_none() && !app.models.auto);
        Ok(())
    }
    #[test]
    fn automatic_runs_never_read_an_include_or_open_an_approval() -> io::Result<()> {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let mut app = include_session(&ctx, dir.path())?;
        app.models.decide_read(&app.tabs, false);
        std::fs::write(dir.path().join("word.bt"), "typedef uint Word;")?;
        app.models.auto = true;
        app.tabs[0].doc.replace(0..1, vec![42], "Test")?;
        wait(&mut app, &ctx);
        assert!(!app.models.waiting() && !app.models.auto);
        assert!(app.tabs[0].structure.report().is_none());
        Ok(())
    }
}
