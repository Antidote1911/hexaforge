mod watches;
use super::*;
use crate::interface::say;
use crate::interface::tr;
use language::{
    debug::{Debugger, Frame as State, Location},
    include::Expanded,
};
use std::collections::BTreeSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Repository,
    RunHere,
    Debug,
    Toggle,
    Resume,
    Pause,
    Into,
    Over,
    Out,
    Until,
    Stop,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Next,
    Continue,
    Over(usize),
    Out(usize),
    Until(usize),
}
enum Message {
    Resume(Mode),
    Interrupt,
    Breakpoints(BTreeSet<usize>),
}
pub(super) struct Session {
    command: Sender<Message>,
    events: Receiver<State>,
    paused: Option<State>,
    watches: watches::Watches,
    filter: String,
    hex: bool,
}
pub(super) struct Worker {
    commands: Receiver<Message>,
    events: Sender<State>,
    points: BTreeSet<usize>,
    mode: Mode,
}
impl Session {
    pub(super) fn connect(points: BTreeSet<usize>) -> (Self, Worker) {
        let (command, commands) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        (
            Self {
                command,
                events,
                paused: None,
                watches: Default::default(),
                filter: String::new(),
                hex: false,
            },
            Worker {
                commands,
                events: tx,
                points,
                mode: Mode::Next,
            },
        )
    }
    fn send(&self, m: Message) -> io::Result<()> {
        self.command
            .send(m)
            .map_err(|_| io::Error::other(tr("Session de débogage terminée")))
    }
    fn resume(&mut self, tool: Tool, line: Option<usize>) -> io::Result<()> {
        let state = self
            .paused
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Le modèle n’est pas en pause")))?;
        let depth = state.location.depth;
        let mode = match tool {
            Tool::Into => Mode::Next,
            Tool::Over => Mode::Over(depth),
            Tool::Out => Mode::Out(depth),
            Tool::Until => Mode::Until(
                line.ok_or_else(|| io::Error::other(tr("Placez le curseur dans le modèle")))?,
            ),
            _ => Mode::Continue,
        };
        self.send(Message::Resume(mode))?;
        self.paused = None;
        Ok(())
    }
}
pub(super) struct Hook<'a> {
    pub source: &'a Expanded,
    pub worker: Worker,
}
impl Debugger for Hook<'_> {
    fn break_on_error(&self) -> bool {
        true
    }
    fn should_pause(&mut self, loc: Location) -> bool {
        let worker = &mut self.worker;
        while let Ok(command) = worker.commands.try_recv() {
            match command {
                Message::Interrupt => worker.mode = Mode::Next,
                Message::Breakpoints(set) => worker.points = set,
                Message::Resume(_) => {}
            }
        }
        let line = self.source.root_line(loc.line);
        worker.points.contains(&line)
            || match worker.mode {
                Mode::Next => true,
                Mode::Over(depth) => loc.depth <= depth,
                Mode::Out(depth) => loc.depth < depth,
                Mode::Until(at) => line == at,
                Mode::Continue => false,
            }
    }
    fn pause(&mut self, mut state: State, cancelled: &mut dyn FnMut() -> bool) -> bool {
        state.location.line = self.source.root_line(state.location.line);
        for (_, line) in &mut state.calls {
            *line = self.source.root_line(*line);
        }
        if self.worker.events.send(state).is_err() {
            return false;
        }
        loop {
            if cancelled() {
                return false;
            }
            match self.worker.commands.recv_timeout(Duration::from_millis(60)) {
                Ok(Message::Resume(mode)) => {
                    self.worker.mode = mode;
                    return true;
                }
                Ok(Message::Breakpoints(set)) => self.worker.points = set,
                Ok(Message::Interrupt) | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
}
impl Runner {
    pub(super) fn connect(&mut self, tabs: &[Tab]) -> Option<Worker> {
        let src = find(tabs, self.source)?;
        let (session, worker) = Session::connect(tabs[src].breakpoints.clone());
        self.debug = Some(session);
        Some(worker)
    }
    pub(super) fn stopped_line(&mut self, tabs: &mut [Tab], active: &mut usize) {
        let Some(session) = self.debug.as_mut() else {
            return;
        };
        let Ok(frame) = session.events.try_recv() else {
            return;
        };
        if let Some(i) = find(tabs, self.source) {
            *active = i;
            let source = &mut tabs[i];
            if let Ok(bytes) = source.doc.snapshot().slice(0..source.doc.len())
                && let Ok(range) = origin::line_range(&bytes, frame.location.line)
            {
                source.clear_columns();
                source.cursor.go(range.start, false, source.doc.len());
                source.reason = Some(tr("Arrêt du débogueur"));
            }
        }
        session.watches.refresh(&frame);
        session.paused = Some(frame);
    }
    pub fn debug_hover(&self, id: TabId, name: &str) -> Option<String> {
        if self.source != Some(id) {
            return None;
        }
        let frame = self.debug.as_ref()?.paused.as_ref()?;
        let value = frame.lookup(name)?;
        Some(format!("{name} = {value}  ·  {value:#X}"))
    }
    pub fn debug_location(&self, id: TabId) -> Option<usize> {
        if self.source != Some(id) {
            return None;
        }
        Some(self.debug.as_ref()?.paused.as_ref()?.location.line)
    }
    pub fn tools(&self, id: TabId) -> &'static [Tool] {
        use Tool::*;
        if let Some(session) = &self.debug
            && self.source == Some(id)
        {
            if session.paused.as_ref().is_some_and(|s| s.error.is_some()) {
                &[Resume, Stop]
            } else if session.paused.is_some() {
                &[Resume, Into, Over, Out, Until, Toggle, Stop]
            } else {
                &[Pause, Stop]
            }
        } else {
            &[RunHere, Repository, Debug, Toggle]
        }
    }
    pub fn debug_window(
        &mut self,
        ctx: &Context,
        enabled: bool,
        keys: &crate::shortcuts::Keys,
        tabs: &[Tab],
    ) -> Option<crate::Action> {
        let source = find(tabs, self.source)?;
        let available = self.tools(tabs[source].id);
        let session = self.debug.as_mut()?;
        let mut action = None;
        let mut open = true;
        let width = (ctx.content_rect().width() - 55.).clamp(245., 410.);
        let height = (ctx.content_rect().height() - 120.).clamp(210., 494.);
        crate::secondary::tool(
            ctx,
            Id::unique("model-debugger"),
            tr("Débogueur de modèle"),
            &mut open,
            enabled,
            |window| {
                window
                    .collapsible(false)
                    .default_width(width)
                    .default_pos(pos2(
                        (ctx.content_rect().right() - width - 40.).max(0.),
                        168.,
                    ))
            },
            |ui| {
                if ui.is_enabled() && ui.ctx().viewport_id() != ViewportId::ROOT {
                    let focused = ui.ctx().egui_wants_keyboard_input();
                    action = ui.input(|input| {
                        input.events.iter().find_map(|event| {
                            let Event::Key {
                                key,
                                modifiers,
                                pressed: true,
                                repeat: false,
                                ..
                            } = event
                            else {
                                return None;
                            };
                            let cmd = keys.lookup(*key, *modifiers, focused)?;
                            match cmd {
                                crate::Action::ModelTool(tool) if available.contains(&tool) => {
                                    Some(cmd)
                                }
                                _ => None,
                            }
                        })
                    });
                }
                ui.set_min_width(width);
                ui.set_min_height(height);
                ui.horizontal(|ui| {
                    ui.label(small(tabs[source].title()));
                    if let Some(i) = find(tabs, self.target) {
                        ui.label(small(format!("→ {}", tabs[i].title())));
                    }
                });
                let Some(state) = &session.paused else {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Exécution en cours"));
                        for tool in [Tool::Pause, Tool::Stop] {
                            button(ui, keys, tool, &mut action);
                        }
                    });
                    return;
                };
                ui.separator();
                ui.horizontal(|ui| {
                    let label = if state.error.is_some() {
                        tr("Erreur d’exécution")
                    } else {
                        tr("En pause")
                    };
                    ui.colored_label(colors().warning, label);
                    ui.label(mono(
                        say!(
                            "Ligne {}   ·   0x{:08X}" => "Line {}   ·   0x{:08X}",
                            state.location.line, state.location.offset
                        ),
                        colors().accent,
                    ));
                });
                if let Some(message) = &state.error {
                    ui.colored_label(colors().warning, message);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(tr("Terminer et afficher le diagnostic"))
                            .clicked()
                        {
                            action = Some(crate::Action::ModelTool(Tool::Resume));
                        }
                        button(ui, keys, Tool::Stop, &mut action);
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for tool in [
                            Tool::Resume,
                            Tool::Into,
                            Tool::Over,
                            Tool::Out,
                            Tool::Until,
                            Tool::Stop,
                        ] {
                            button(ui, keys, tool, &mut action);
                        }
                    });
                }
                if !state.calls.is_empty() {
                    ui.separator();
                    ui.label(small(tr("PILE D’APPELS")));
                    for (function, line) in state.calls.iter().rev() {
                        if ui
                            .link(say!("{function}()   ·   ligne {line}" => "{function}()   ·   line {line}"))
                            .on_hover_text(tr("Rejoindre le site d’appel"))
                            .clicked()
                        {
                            action = Some(crate::Action::ModelLine(*line));
                        }
                    }
                }
                session.watches.show(ui, state, session.hex);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut session.filter)
                            .hint_text(tr("Filtrer les variables"))
                            .desired_width(200.)
                            .char_limit(90),
                    );
                    ui.toggle_value(&mut session.hex, "Hex");
                });
                let needle = session.filter.to_lowercase();
                let mut count = 0;
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    let scopes = state.scopes.iter().enumerate().map(|(index, scope)| {
                        let label = if index == 0 {
                            tr("PORTÉE GLOBALE").to_owned()
                        } else {
                            say!("PORTÉE LOCALE {index}" => "LOCAL SCOPE {index}")
                        };
                        (label, scope)
                    });
                    for (title, items) in scopes.chain([
                        (tr("CHAMPS ENTIERS").into(), &state.fields),
                        (tr("CONSTANTES").into(), &state.constants),
                    ]) {
                        if items.is_empty() {
                            continue;
                        }
                        ui.label(small(&title));
                        Grid::new(title)
                            .striped(true)
                            .min_col_width(110.)
                            .show(ui, |ui| {
                                for (name, value) in items {
                                    if !name.to_lowercase().contains(&needle) {
                                        continue;
                                    }
                                    count += 1;
                                    ui.add(Label::new(mono(name, colors().text)).truncate())
                                        .on_hover_text(name);
                                    let n = watches::number(*value, session.hex);
                                    ui.label(mono(n, colors().value));
                                    ui.end_row();
                                }
                            });
                    }
                    if count == 0 {
                        ui.label(small(tr("Aucune variable à afficher")));
                    }
                    if state.truncated {
                        ui.label(small(tr("Affichage limité à 512 valeurs par groupe")));
                    }
                });
                ui.separator();
                ui.label(small(tr("POINTS D’ARRÊT")));
                let points = &tabs[source].breakpoints;
                if points.is_empty() {
                    ui.label(small(tr(
                        "Cliquez dans la marge du modèle pour en ajouter.",
                    )));
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for &line in points.iter().take(24) {
                            if ui
                                .small_button(format!("L{line}"))
                                .on_hover_text(tr("Rejoindre cette ligne"))
                                .clicked()
                            {
                                action = Some(crate::Action::ModelLine(line));
                            }
                        }
                    });
                }
            },
        );
        if !open {
            action = Some(crate::Action::ModelTool(Tool::Stop));
        }
        action
    }
}
pub fn button(
    ui: &mut Ui,
    keys: &crate::shortcuts::Keys,
    tool: Tool,
    action: &mut Option<crate::Action>,
) {
    let a = crate::Action::ModelTool(tool);
    if crate::icons::Icon::Command(a)
        .button(ui, "", &keys.hint(a), 15., true, false)
        .clicked()
    {
        *action = Some(a);
    }
}
impl App {
    pub fn model_line(&mut self, line: usize) -> io::Result<()> {
        let i = find(&self.tabs, self.models.source)
            .ok_or_else(|| io::Error::other(tr("Modèle fermé")))?;
        let t = &mut self.tabs[i];
        let range = origin::line_range(&t.doc.snapshot().slice(0..t.doc.len())?, line)?;
        self.active = i;
        t.cursor.go(range.start, false, t.doc.len());
        Ok(())
    }
    pub fn model_tool(&mut self, tool: Tool) -> io::Result<()> {
        use Tool::*;
        let t = &mut self.tabs[self.active];
        match tool {
            Repository => self.models.repository.open(t),
            RunHere | Debug => {
                let language = t
                    .language
                    .ok_or_else(|| io::Error::other(tr("Ouvrez un modèle .bt ou .hexpat")))?;
                self.models.stop_automation();
                self.models.place = false;
                self.models.initialize(&self.tabs, self.active);
                self.models.language = language;
                self.models
                    .launch_mode(&mut self.tabs, true, tool == Debug)?;
            }
            Toggle => {
                let line = t
                    .text_position()
                    .ok_or_else(|| {
                        io::Error::other(tr("Placez le curseur sur une ligne du modèle"))
                    })?
                    .0 as usize;
                self.toggle_point(line)?;
            }
            Stop => {
                if self.models.debug.is_none() {
                    return Err(io::Error::other(tr("Aucun débogage en cours")));
                }
                self.models.stop_automation();
                self.models.log(tr("Débogage arrêté"), false);
            }
            _ => {
                let line = (self.models.source == Some(t.id))
                    .then(|| t.text_position().map(|p| p.0 as usize))
                    .flatten();
                let session = self
                    .models
                    .debug
                    .as_mut()
                    .ok_or_else(|| io::Error::other(tr("Démarrez le débogueur du modèle")))?;
                if tool == Pause {
                    session.send(Message::Interrupt)?;
                } else {
                    session.resume(tool, line)?;
                }
            }
        }
        Ok(())
    }
    pub fn toggle_point(&mut self, line: usize) -> io::Result<()> {
        let t = &mut self.tabs[self.active];
        if t.language.is_none() || line == 0 {
            return Err(io::Error::other(tr("Choisissez une ligne de modèle")));
        }
        if !t.breakpoints.remove(&line) {
            t.breakpoints.insert(line);
        }
        if self.models.source == Some(t.id)
            && let Some(debug) = self.models.debug.as_ref()
        {
            debug.send(Message::Breakpoints(t.breakpoints.clone()))?;
        }
        if let Some(path) = t.doc.path() {
            persist(path, &t.breakpoints)?;
        }
        Ok(())
    }
}
type Points = std::collections::BTreeMap<std::path::PathBuf, BTreeSet<usize>>;
fn persist(path: &std::path::Path, lines: &BTreeSet<usize>) -> io::Result<()> {
    let file = crate::config::path("model-breakpoints.json")?;
    let mut store: Points = crate::config::load(&file)?;
    if lines.is_empty() {
        store.remove(path);
    } else {
        store.insert(path.into(), lines.clone());
    }
    crate::config::save(&file, &store)
}
pub fn points(path: &std::path::Path) -> io::Result<BTreeSet<usize>> {
    let mut store: Points = crate::config::load(&crate::config::path("model-breakpoints.json")?)?;
    Ok(store.remove(path).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    const CODE: &str = "LittleEndian();\nuint taille(uint valeur) {\n  return valeur + 1;\n}\nubyte n;\nlocal uint m = taille(n);\nubyte bloc[m];\nubyte fin;";
    fn launch(ctx: &Context) -> io::Result<App> {
        launch_code(ctx, CODE, vec![2, 3, 4, 5, 6, 7])
    }
    fn launch_code(ctx: &Context, code: &str, data: Vec<u8>) -> io::Result<App> {
        let mut app = App::new(ctx);
        app.tabs[0].doc = Document::from_bytes(data, Access::Resizable);
        app.model_command(Command::New(Language::Template))?;
        let source = &mut app.tabs[1];
        source.doc = Document::from_bytes(code.as_bytes().to_vec(), Access::Resizable);
        source.text.ready(&source.doc)?;
        app.model_tool(Tool::Debug)?;
        Ok(app)
    }
    fn poll(app: &mut App, ctx: &Context, line: Option<usize>) {
        let start = Instant::now();
        loop {
            app.models
                .poll(&mut app.tabs, &mut app.active, &mut app.inspector, ctx);
            let stop = app.models.debug_location(app.tabs[1].id);
            if stop.is_some() || app.models.job.is_none() {
                assert_eq!(stop, line, "{:?}", app.models.console);
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn state(app: &App) -> &State {
        app.models.debug.as_ref().unwrap().paused.as_ref().unwrap()
    }
    const DEFERRED: &str = include_str!("../../../../examples/models/debogage.bt");
    #[test]
    fn deferred_read_and_color_function_stop_on_their_own_source_lines() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = launch_code(&ctx, DEFERRED, vec![3, 2])?;
        poll(&mut app, &ctx, Some(15));
        app.toggle_point(8)?;
        app.toggle_point(3)?;
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, Some(8));
        assert_eq!(state(&app).evaluate("this.valeur"), Ok(3));
        assert!(state(&app).evaluate("paire.facteur").is_err());
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, Some(3));
        assert_eq!(state(&app).calls, [("teinte".into(), 8)]);
        assert_eq!(state(&app).evaluate("n == 0 ? cRed : cGreen"), Ok(0x00ff00));
        assert_eq!(
            app.models.debug_hover(app.tabs[1].id, "n").as_deref(),
            Some("n = 2  ·  0x2")
        );
        assert_eq!(app.models.debug_hover(app.tabs[0].id, "n"), None);
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, None);
        assert!(app.tabs[0].structure.report().is_some());
        Ok(())
    }
    #[test]
    fn runtime_failure_stops_once_inside_the_function_then_preserves_the_error() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = launch_code(&ctx, DEFERRED, vec![3, 0])?;
        poll(&mut app, &ctx, Some(15));
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, Some(12));
        let frame = state(&app);
        assert_eq!(frame.calls, [("quotient".into(), 16)]);
        assert_eq!(frame.error.as_deref(), Some("Division par zéro"));
        assert_eq!(frame.evaluate("a + b"), Ok(3));
        assert_eq!(
            app.models.tools(app.tabs[1].id),
            &[Tool::Resume, Tool::Stop]
        );
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, None);
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, failed)| *failed && s.contains("Division par zéro"))
        );
        assert!(app.tabs[0].structure.report().is_none());
        Ok(())
    }
    #[test]
    fn actual_breakpoints_step_into_out_scope_and_publish_on_completion() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = launch(&ctx)?;
        poll(&mut app, &ctx, Some(1));
        app.toggle_point(6)?;
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, Some(6));
        assert_eq!(state(&app).fields["n"], 2);
        assert!(app.tabs[0].structure.report().is_none());
        app.model_tool(Tool::Into)?;
        poll(&mut app, &ctx, Some(3));
        assert_eq!(state(&app).locals["valeur"], 2);
        assert_eq!(state(&app).calls, [("taille".to_owned(), 6)]);
        app.model_tool(Tool::Out)?;
        poll(&mut app, &ctx, Some(7));
        assert_eq!(state(&app).locals["m"], 3);
        assert!(!state(&app).locals.contains_key("valeur"));
        app.model_tool(Tool::Resume)?;
        poll(&mut app, &ctx, None);
        assert_eq!(
            app.tabs[0].structure.report().unwrap().root.children.len(),
            3
        );
        assert_eq!(app.active, 0);
        Ok(())
    }
    #[test]
    fn until_cursor_over_and_source_revision_cancel() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = launch(&ctx)?;
        poll(&mut app, &ctx, Some(1));
        app.model_line(6)?;
        app.model_tool(Tool::Until)?;
        poll(&mut app, &ctx, Some(6));
        app.model_tool(Tool::Over)?;
        poll(&mut app, &ctx, Some(7));
        let end = app.tabs[1].doc.len();
        app.tabs[1].doc.replace(end..end, b"\n".to_vec(), "Test")?;
        poll(&mut app, &ctx, None);
        assert!(app.models.debug.is_none());
        assert!(app.tabs[0].structure.report().is_none());
        Ok(())
    }
    #[test]
    fn stop_pause_and_cancelled_job_release_worker() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = launch(&ctx)?;
        poll(&mut app, &ctx, Some(1));
        let mut job = app.models.job.take().unwrap();
        app.model_tool(Tool::Stop)?;
        let start = Instant::now();
        while job.finished().is_none() {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut app = launch(&ctx)?;
        poll(&mut app, &ctx, Some(1));
        app.models.job.as_ref().unwrap().cancel();
        let start = Instant::now();
        while app.models.job.is_some() {
            app.models
                .poll(&mut app.tabs, &mut app.active, &mut app.inspector, &ctx);
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(app.tabs[0].structure.report().is_none());
        Ok(())
    }
    #[test]
    fn manual_interrupt_and_mapping_through_included_lines() {
        let files = [("x.bt".into(), "ubyte a;\nubyte b;\n".to_owned())]
            .into_iter()
            .collect();
        let source = language::include::expand("#include \"x.bt\"\nubyte c;", &files).unwrap();
        let (session, mut worker) = Session::connect(BTreeSet::new());
        worker.mode = Mode::Continue;
        let mut hook = Hook {
            source: &source,
            worker,
        };
        let loc = Location {
            line: 2,
            offset: 1,
            depth: 1,
        };
        assert!(!hook.should_pause(loc));
        session.send(Message::Interrupt).unwrap();
        assert!(hook.should_pause(loc));
        hook.worker.mode = Mode::Continue;
        session
            .send(Message::Breakpoints([1].into_iter().collect()))
            .unwrap();
        assert!(hook.should_pause(loc));
        assert_eq!(source.root_line(3), 2);
    }
}
