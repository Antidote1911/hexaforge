pub mod debugger;
pub(crate) mod environment;
mod execution;
pub(crate) use execution::Execution;
mod functions;
mod origin;
mod picker;
mod repository;
pub(crate) mod scripts;
pub use debugger::Tool;
pub use origin::Origin;
mod pattern;
mod permission;
use crate::interface::say;
use crate::interface::tr;
use crate::{App, Tab, job::Job, theme::*, timeline::TabId, widgets};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Placement, Request},
};
pub(crate) use permission::load_source;
use permission::policy::Policy;
use permission::{Destination, PendingRead, PendingWrite, Step};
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
    destinations: std::sync::Arc<[Destination]>,
    source: Option<(TabId, Snapshot)>,
    source_path: Option<std::path::PathBuf>,
    target: TabId,
    data: Snapshot,
    request: Request,
    warnings: execution::Warnings,
}
impl Input {
    fn same(&self, other: &Self) -> bool {
        self.source_path == other.source_path
            && self.target == other.target
            && self.data.same_root(&other.data)
            && self.request.revision == other.request.revision
            && self.warnings == other.warnings
            && self.request.big == other.request.big
            && self.request.language == other.request.language
            && self.request.environment == other.request.environment
            && self.request.inputs == other.request.inputs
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
    picker: picker::Picker,
    help: Option<functions::Browser>,
    pub settings: Execution,
    output_open: bool,
    diagnostic: Option<TabId>,
    debug: Option<debugger::Session>,
    environment: Option<pattern::Draft>,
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
    pub manual_only: bool,
    pub quiet: bool,
    pending: Option<Instant>,
    last: Option<Input>,
    job: Option<Job<Step>>,
    permission: Option<PendingRead>,
    write: Option<Box<PendingWrite>>,
    policy: Policy,
    native: permission::Native,
    include_roots: std::collections::BTreeMap<std::path::PathBuf, std::path::PathBuf>,
    follow: bool,
    line: Option<usize>,
    console: VecDeque<(String, bool)>,
}
pub enum Command {
    InspectorSource(bool),
    Options,
    Permissions,
    Folders,
    Open,
    New(Language),
    Edit,
    Line,
    Target,
    Run,
}
impl Runner {
    /// A new panel that keeps the settings and permissions, for the guided tour.
    pub(crate) fn lend(&mut self) -> Self {
        Self {
            settings: self.settings,
            manual_only: self.manual_only,
            quiet: self.quiet,
            policy: std::mem::take(&mut self.policy),
            repository: std::mem::take(&mut self.repository),
            ..Default::default()
        }
    }
    pub(crate) fn reclaim(&mut self, other: &mut Self) {
        self.policy = std::mem::take(&mut other.policy);
        self.repository = std::mem::take(&mut other.repository);
    }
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
            tr("Modèle ouvert · vérifiez la source puis appliquez le modèle"),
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
        let assigned = current.language.is_none()
            && (current.profile.model_tab.is_some() || current.profile.model_path().is_some());
        if assigned {
            self.stop_automation();
            self.place = false;
            self.source = None;
            if let Some(source) = picker::associated(tabs, current) {
                self.select_source(source);
            }
        }
        if !assigned
            && find(tabs, self.source).is_none()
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
            .ok_or_else(|| io::Error::other(tr("Choisissez le document à analyser")))?;
        let t = &tabs[target];
        let source = match find(tabs, self.source) {
            Some(i) => {
                if i == target {
                    return Err(io::Error::other(tr("Choisissez deux onglets distincts")));
                }
                let s = &tabs[i];
                if s.doc.len() > language::MAX_SOURCE as u64 {
                    return Err(io::Error::other(tr("Source du modèle limitée à 1 Mio")));
                }
                if s.external || s.loading {
                    return Err(io::Error::other(tr(
                        "Vérifiez le modèle avant de l’appliquer",
                    )));
                }
                Some((s.id, s.doc.snapshot().clone()))
            }
            None if self.place && self.source.is_none() => None,
            _ => return Err(io::Error::other(tr("Ouvrez ou créez un modèle"))),
        };
        if t.external || t.loading {
            return Err(io::Error::other(tr(
                "Vérifiez le document avant de l’analyser",
            )));
        }
        let range = if self.place {
            self.offset..t.doc.len()
        } else {
            self.scope.clone().unwrap_or(0..t.doc.len())
        };
        let mut request = Request::new(self.language, range);
        if let Some(i) = find(tabs, self.source) {
            request.environment = tabs[i].model_environment.clone();
            if self.language == Language::Pattern {
                request.inputs = tabs[i].model_inputs.clone();
            }
        }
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
            destinations: Default::default(),
            source_path,
            source,
            target: t.id,
            data: t.doc.snapshot().clone(),
            warnings: match self.settings.warnings {
                execution::Warnings::Show if self.quiet => execution::Warnings::Hide,
                policy => policy,
            },
            request,
        })
    }
    fn launch(&mut self, tabs: &mut [Tab], follow: bool) -> io::Result<()> {
        self.launch_mode(tabs, follow, false)
    }
    fn launch_mode(&mut self, tabs: &mut [Tab], follow: bool, debug: bool) -> io::Result<()> {
        let mut input = self.capture(tabs)?;
        input.capture_editor(tabs);
        if follow && self.visible && self.language == Language::Template && !self.manual_only {
            input.capture_destinations(tabs);
        }
        self.debug = None;
        let worker = if debug { self.connect(tabs) } else { None };
        self.pending = None;
        self.follow = follow;
        self.diagnostic = None;
        self.line = None;
        let t = tabs.iter_mut().find(|t| t.id == input.target).unwrap();
        t.structure.clear_model();
        self.log(
            say!("Évaluation sur « {} »" => "Evaluation on “{}”", t.title()),
            false,
        );
        self.permission = None;
        self.write = None;
        self.include_roots.clear();
        self.job = Some(input.start(None, worker, &mut self.native));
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
        if self.manual_only {
            self.auto = false;
            self.pending = None;
        }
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
                self.log(
                    tr("Données ou paramètres modifiés · résultats périmés"),
                    false,
                );
            }
            self.job = None;
            self.permission = None;
            self.write = None;
            self.native = Default::default();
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
        self.poll_native(tabs, ctx);
        if let Some(result) = self
            .resolve_write(tabs)
            .or_else(|| Job::poll(&mut self.job))
        {
            self.native = Default::default();
            if !matches!(result, Ok(Step::Permission(_))) {
                self.debug = None;
            }
            match result {
                Ok(Step::Write(write)) => {
                    self.auto = false;
                    self.policy.refresh();
                    self.write = Some(write);
                    ctx.request_repaint();
                }
                Ok(Step::Permission(read)) => {
                    self.auto = false;
                    if self.follow && self.visible {
                        self.request_read(tabs, read);
                    } else {
                        self.log(tr("Inclusion externe · mode automatique arrêté. Appliquez manuellement pour vérifier la demande."),true);
                    }
                }
                Ok(Step::Evaluate(Ok(report))) => {
                    if let Some(i) = find(tabs, self.target) {
                        self.show_after_success(&report);
                        let output = &report.variables.output;
                        if !output.text.is_empty() {
                            self.log(output.text.clone(), false);
                        }
                        for warning in report.variables.warnings.iter().chain(&output.warnings) {
                            self.log(
                                say!("Avertissement · {warning}" => "Warning · {warning}"),
                                true,
                            );
                        }
                        let external = report.variables.externals.len();
                        if external > 0 {
                            let label = if external == 1 {
                                tr("prototype externe")
                            } else {
                                tr("prototypes externes")
                            };
                            self.log(
                                say!("{external} {label} · aucun chargement dynamique" => "{external} {label} · no dynamic loading"),
                                false,
                            );
                        }
                        let n = count_fields(&report.root) - 1;
                        let fields = match (n, report.has_pages()) {
                            (1, true) => tr("champ initial"),
                            (1, false) => tr("champ"),
                            (_, true) => tr("champs initiaux"),
                            (_, false) => tr("champs"),
                        };
                        let notices = match report.variables.warnings.len() + output.warnings.len()
                        {
                            0 => String::new(),
                            1 => tr(" · 1 avertissement").into(),
                            n => say!(" · {n} avertissements" => " · {n} warnings"),
                        };
                        self.log(
                            format!(
                                "{n} {fields}{notices} · {} · {}",
                                self.language.name(),
                                tabs[i].title()
                            ),
                            false,
                        );
                        if let Some(status) = &output.status {
                            self.log(status.clone(), false);
                        }
                        if self.follow && self.visible && self.settings.return_target {
                            *active = i;
                            *inspector = true;
                        }
                        tabs[i].structure.apply(report);
                        tabs[i].structure.origin = self.origin(tabs, None);
                    }
                }
                Ok(Step::Evaluate(Err(e))) => {
                    if let Some(output) = &e.output {
                        if !output.text.is_empty() {
                            self.log(output.text.clone(), false);
                        }
                        for warning in &output.warnings {
                            self.log(
                                say!("Avertissement · {warning}" => "Warning · {warning}"),
                                true,
                            );
                        }
                    }
                    self.line = Some(e.included.as_ref().map_or(e.line, |(_, line)| *line));
                    let message = if e.included.is_some() {
                        say!("{} · inclusion à la ligne {} du modèle" => "{} · included at line {} of the template", e.message, e.line)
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
                    self.after_error(true);
                }
                Err(e) => {
                    self.log(e.to_string(), true);
                    self.after_error(false);
                }
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        files: &crate::preferences::Files,
        library: &crate::identify::Library,
        shortcut: &str,
    ) -> Option<Command> {
        let mut command = None;
        let src = find(tabs, self.source);
        let target = find(tabs, self.target);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Modèles")).color(colors().accent).strong());
            ui.menu_button(tr("Nouveau"), |ui| {
                for lang in [Language::Pattern, Language::Template] {
                    if ui.button(lang.name()).clicked() {
                        command = Some(Command::New(lang));
                        ui.close();
                    }
                }
            });
            if ui.button(tr("Ouvrir…")).clicked() {
                command = Some(Command::Open);
            }
            self.source_menu(ui, tabs, files, library, target.map(|i| &tabs[i]));
            if ui
                .add_enabled(src.is_some(), Button::new(tr("Éditer")))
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
            ui.label(small(tr("CIBLE")));
            ComboBox::from_id_salt("model-target")
                .width(166.)
                .selected_text(target.map_or_else(|| tr("Choisir…").into(), |i| tabs[i].title()))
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
                .add_enabled(target.is_some(), Button::new(tr("Voir")))
                .clicked()
            {
                command = Some(Command::Target);
            }
            if ui
                .add_enabled(
                    target.is_some() && (src.is_some() || self.place),
                    Button::new(tr("Appliquer")).fill(colors().selection),
                )
                .on_hover_text(shortcut)
                .clicked()
            {
                command = Some(Command::Run);
            }
            if ui
                .add_enabled(!self.manual_only, Checkbox::new(&mut self.auto, tr("Auto")))
                .on_disabled_hover_text(tr("Exécution automatique désactivée en mode de secours"))
                .on_hover_text(tr("Relancer après modification des données ou du modèle"))
                .changed()
                && self.auto
                && self.job.is_none()
            {
                self.last = None;
            }
            if self.language == Language::Template
                && ui
                    .button(tr("Fonctions…"))
                    .on_hover_text(tr("F1 sur une fonction dans le modèle"))
                    .clicked()
            {
                self.help = Some(functions::Browser::new(src.map(|i| &tabs[i]), false));
            }
            if self.language == Language::Pattern
                && let Some(i) = src
                && ui
                    .button(tr("Entrées…"))
                    .on_hover_text(tr("Paramètres déclarés avec in"))
                    .clicked()
            {
                self.environment = Some(pattern::Draft::new(&tabs[i], true));
            }
            ui.menu_button(tr("Réglages"), |ui| {
                if ui.button(tr("Exécution des modèles…")).clicked() {
                    command = Some(Command::Options);
                    ui.close();
                }
                if ui.button(tr("Dossiers d’inclusion…")).clicked() {
                    command = Some(Command::Folders);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.job.is_none(),
                        Button::new(crate::interface::tr("Autorisations des modèles…")),
                    )
                    .clicked()
                {
                    command = Some(Command::Permissions);
                    ui.close();
                }
                if ui.button(tr("Fenêtre de sortie")).clicked() {
                    self.output_open = true;
                    ui.close();
                }
            });
            if ui
                .button("×")
                .on_hover_text(tr("Masquer les modèles"))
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
                        Button::selectable(!self.place && self.scope.is_some(), tr("Sélection")),
                    )
                    .on_hover_text(tr("Mémoriser la plage actuelle de la cible"))
                    .clicked()
                {
                    self.scope = r;
                    self.place = false;
                }
                if ui
                    .selectable_label(self.place, tr("Placer au curseur"))
                    .on_hover_text(tr("Reprendre la position actuelle dans la cible"))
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
                    ui.checkbox(
                        &mut self.array,
                        crate::interface::say!("Tableau" => "Array"),
                    );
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
                ui.colored_label(
                    colors().warning,
                    say!("En pause · ligne {line}" => "Paused · line {line}"),
                );
            } else if let Some(job) = &self.job {
                widgets::progress(ui, tr("Évaluation"), job);
            } else {
                ui.menu_button("Console", |ui| {
                    ui.set_width(440.);
                    ui.horizontal(|ui| {
                        if ui.button(tr("Fenêtre de sortie")).clicked() {
                            self.output_open = true;
                            ui.close();
                        }
                        if ui.button(tr("Effacer")).clicked() {
                            self.console.clear();
                        }
                    });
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
                if let Some(i) = src
                    && ui
                        .button(tr("Environnement…"))
                        .on_hover_text(tr("Variables de cet onglet de modèle"))
                        .clicked()
                {
                    self.environment = Some(pattern::Draft::new(&tabs[i], false));
                }
                if let Some(line) = self.line
                    && ui.button(say!("Ligne {line}" => "Line {line}")).clicked()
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
                    ui.label(small(tr(
                        "Ouvrez un fichier .bt, .hexpat ou .pat, ou placez directement un type.",
                    )));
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
    fn model_source(&mut self, language: Language, code: &str) -> io::Result<()> {
        self.new_tab();
        let t = &mut self.tabs[self.active];
        t.language = Some(language);
        t.alias = crate::interface::say!("Modele-{}.{}" => "Template-{}.{}", t.untitled, language.extension());
        t.doc
            .replace(0..0, code.as_bytes().to_vec(), tr("Nouveau modèle"))?;
        if !t.text.visible {
            t.toggle_text()?;
        }
        t.text.encoding = hexaforge_editor::text::Encoding::Utf8;
        t.text.model_syntax(language);
        self.models.select_source(t);
        Ok(())
    }

    pub(crate) fn receive_pattern(&mut self, code: &str) -> io::Result<()> {
        self.models.stop_automation();
        self.models.visible = true;
        self.models.place = false;
        let current = &self.tabs[self.active];
        if current.language.is_none() && !current.is_script() {
            self.models.select_target(current);
        }
        self.model_source(Language::Pattern, code)
    }

    pub fn toggle_models(&mut self) {
        if self.models.visible {
            self.models.visible = false;
        } else {
            self.models.initialize(&self.tabs, self.active);
        }
    }
    pub fn model_command(&mut self, command: Command) -> io::Result<()> {
        self.models.settings = self.files.options().execution;
        if !self.models.visible && !matches!(command, Command::InspectorSource(_)) {
            self.models.initialize(&self.tabs, self.active);
        }
        match command {
            Command::InspectorSource(problem) => self.open_origin(self.active, problem)?,
            Command::Options => self.files.edit_execution(),
            Command::Permissions => self.models.policy.open(),
            Command::Folders => {
                self.settings_manager = Some(crate::preferences::Manager::new(
                    &self.files,
                    &self.services,
                ))
            }
            Command::Line
                if let Some(i) = find(&self.tabs, self.models.target)
                    && self.tabs[i].structure.origin.is_some()
                    && self.models.line.is_some() =>
            {
                self.open_origin(i, true)?
            }
            Command::Open => {
                let Some(path) = crate::locations::Model
                    .dialog()
                    .add_filter(tr("Modèles binaires"), &["hexpat", "pat", "bt"])
                    .pick_file()
                else {
                    return Ok(());
                };
                if !self.open_with(path, self.files.options().opening) {
                    return Ok(());
                }
                self.bind_model(self.models.target, self.active, false)?;
            }
            Command::New(language) => {
                let code = match language {
                    Language::Template => "LittleEndian();\nuint valeur;\n",
                    Language::Pattern => "#pragma endian little\n\nu32 valeur @ 0x00;\n",
                };
                self.model_source(language, code)?;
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
                        t.reason = Some(tr("Diagnostic du modèle"));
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
    pub(super) fn wait(app: &mut App, ctx: &Context) {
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
    fn receiving_a_pattern_only_creates_an_undoable_source_even_when_auto_was_on() -> io::Result<()>
    {
        let ctx = Context::default();
        let mut app = session(&ctx);
        app.active = 0;
        app.models.auto = true;
        app.models.pending = Some(Instant::now() - Duration::from_secs(2));
        let before = app.tabs[0].doc.snapshot().clone();
        let other = app.tabs[1].doc.snapshot().clone();
        let code = "// été\r\nu8 version @ 0;\n";
        app.receive_pattern(code)?;
        assert_eq!(app.tabs.len(), 3);
        assert_eq!(app.active, 2);
        assert_eq!(app.models.target, Some(app.tabs[0].id));
        assert_eq!(app.models.source, Some(app.tabs[2].id));
        assert!(app.models.visible && !app.models.auto);
        wait(&mut app, &ctx);
        assert!(app.models.last.is_none() && app.tabs[0].structure.report().is_none());
        assert!(before.same_root(app.tabs[0].doc.snapshot()));
        assert!(other.same_root(app.tabs[1].doc.snapshot()));
        let t = &mut app.tabs[2];
        assert!(t.text.visible && t.doc.dirty() && t.source_path().is_none());
        assert_eq!(t.language, Some(Language::Pattern));
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, code.as_bytes());
        t.doc.undo();
        assert_eq!(t.doc.len(), 0);
        Ok(())
    }
    #[test]
    fn safe_mode_stops_pending_automation_but_keeps_manual_runs() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = session(&ctx);
        app.models.manual_only = true;
        app.models.auto = true;
        app.models.pending = Some(Instant::now() - Duration::from_secs(2));
        app.models
            .poll(&mut app.tabs, &mut app.active, &mut app.inspector, &ctx);
        assert!(!app.models.auto && app.models.pending.is_none() && app.models.job.is_none());
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.tabs[0].structure.report().is_some());
        Ok(())
    }
    #[test]
    fn quiet_mode_does_not_weaken_warning_errors_or_rewrite_settings() -> io::Result<()> {
        let mut app = session(&Context::default());
        app.models.quiet = true;
        assert_eq!(
            app.models.capture(&app.tabs)?.warnings,
            execution::Warnings::Hide
        );
        assert_eq!(app.models.settings.warnings, execution::Warnings::Show);
        app.models.settings.warnings = execution::Warnings::Deny;
        assert_eq!(
            app.models.capture(&app.tabs)?.warnings,
            execution::Warnings::Deny
        );
        Ok(())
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
    pub(super) fn include_session(ctx: &Context, dir: &std::path::Path) -> io::Result<App> {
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
    fn includes_keep_the_approved_root_for_children_and_diagnostics() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let ctx = Context::default();
        let other = root.join("headers");
        std::fs::create_dir(&other)?;
        std::fs::write(other.join("word.bt"), "#include <base.bt>")?;
        std::fs::write(
            other.join("base.bt"),
            "uint impossible[200];\ntypedef ushort Word;",
        )?;
        let mut app = include_session(&ctx, root)?;
        let pending = app.models.permission.as_mut().unwrap();
        pending.choose_root(&Default::default(), std::slice::from_ref(&other));
        assert_eq!(pending.path(), other.join("word.bt"));
        // Neither the current approval nor child lookups should switch to these files.
        std::fs::write(root.join("word.bt"), "typedef uchar Word;")?;
        std::fs::write(root.join("base.bt"), "typedef uchar Word;")?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert_eq!(
            app.models.permission.as_ref().unwrap().path(),
            other.join("base.bt")
        );
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        app.active = 0;
        app.model_command(Command::InspectorSource(true))?;
        let t = &app.tabs[app.active];
        assert_eq!(t.source_path(), Some(other.join("base.bt").as_path()));
        assert_eq!(t.payload()?.text, "uint impossible[200];");
        Ok(())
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
    fn variables_navigate_to_main_declaration_and_approved_type_definition() -> io::Result<()> {
        let ctx = Context::default();
        let d = tempfile::tempdir()?;
        std::fs::write(
            d.path().join("word.bt"),
            "// Type de longueur\ntypedef ushort Word;\n",
        )?;
        let mut app = include_session(&ctx, d.path())?;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        let report = app.tabs[0].structure.report().unwrap();
        let decl = report.root.children[0].line.unwrap();
        let ty = report.variables.definitions["Word"];
        app.open_variable_line(0, decl)?;
        assert_eq!(app.active, 1);
        let selected = |t: &Tab| {
            t.doc
                .snapshot()
                .slice(t.cursor.selection(t.doc.len()).unwrap())
                .unwrap()
        };
        assert_eq!(selected(&app.tabs[1]), b"Word length;");
        app.open_variable_line(0, ty)?;
        assert_eq!(app.tabs[app.active].source_name(), "word.bt");
        assert_eq!(selected(&app.tabs[app.active]), b"typedef ushort Word;");
        Ok(())
    }
    #[test]
    fn preprocessor_messages_and_inactive_includes_reach_the_correct_model() -> io::Result<()> {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("main.bt");
        let target = dir.path().join("frame.bin");
        std::fs::write(
            &source,
            "#ifdef OLD\n#include <missing.bt>\n#endif\n#warning \"Vérifier la date\"\nushort word;",
        )?;
        std::fs::write(&target, [0x34, 0x12])?;
        let mut app = App::new(&ctx);
        app.open(target);
        app.open(source);
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.models.permission.is_none());
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, w)| *w && s.contains("Ligne 4 · Vérifier la date"))
        );
        assert!(
            app.models
                .console
                .back()
                .unwrap()
                .0
                .contains("1 avertissement")
        );
        assert_eq!(
            app.tabs[0].structure.report().unwrap().root.children[0].integer,
            Some(0x1234)
        );
        let doc = &mut app.tabs[1].doc;
        doc.replace(
            0..doc.len(),
            b"#define V 3\n#error \"Pas cette version\"\nubyte v;".to_vec(),
            "Test",
        )?;
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert_eq!(app.models.line, Some(2));
        app.model_command(Command::Line)?;
        assert_eq!(
            app.tabs[app.active].payload()?.text,
            "#error \"Pas cette version\""
        );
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
