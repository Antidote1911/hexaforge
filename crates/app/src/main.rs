mod addressing;
mod analysis;
mod assembly;
mod bookmarks;
mod catalogue;
mod charsets;
mod checksums;
mod cli;
mod clipboard;
mod color_rules;
mod columns;
mod command_source;
mod comparison;
mod config;
mod constants;
mod conversion;
mod converters;
mod decoded;
#[cfg(target_os = "linux")]
mod desktop;
mod devices;
mod diagnostics;
mod dialog;
mod documents;
mod editing;
mod encodings;
mod erase;
mod export;
mod expressions;
mod extensions;
mod find;
mod formatting;
mod gdb;
mod graph;
mod grid;
mod home;
mod icons;
mod identify;
mod inspector;
mod interface;
mod job;
mod learning;
mod local_api;
mod locations;
mod minimap;
mod models;
mod navigation;
mod network;
mod opening;
mod operations;
mod palette;
mod parts;
mod patch;
mod preferences;
mod printing;
mod process_map;
mod profiles;
mod programs;
mod projects;
mod query;
mod range_edit;
mod raster;
mod recovery;
mod relocation;
mod remote;
mod save_editor;
mod secondary;
mod sections;
mod serial_port;
mod services;
mod settings;
mod shortcuts;
mod sorting;
mod strings;
mod structure;
mod substitution;
mod tab;
mod table;
#[cfg(test)]
mod tests;
mod text_view;
mod theme;
mod timeline;
mod toolbar;
mod transfer;
mod udp;
mod views;
mod widgets;
mod wiki;
mod workspace;

use crate::interface::say;
use crate::interface::tr;
use diagnostics::Severity;
use dialog::{Answer, Dialog, Prompt};
use documents::{Batch, Completion};
use eframe::egui::{self, *};
use hexaforge_core::{Document, records};
#[cfg(test)]
use hexaforge_editor::parse_bytes;
use job::Job;
use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant},
};
use tab::Tab;
use theme::*;

fn main() -> eframe::Result {
    let _language = cli::startup_language().enter();
    text_view::tree::worker::dispatch();
    let mut startup = match cli::start() {
        Ok(Some(startup)) => startup,
        Ok(None) => return Ok(()),
        Err(e) => {
            eprintln!(
                "{}",
                hexaforge_core::say!("HexaForge — {e}\nUtilisez --help pour consulter les options." => "HexaForge — {e}\nUse --help to see the options.")
            );
            std::process::exit(2);
        }
    };
    if let Some(request) = startup.save_editor.take() {
        return save_editor::run(startup, request);
    }
    if let Some((path, source)) = startup.info.take() {
        return identify::fullscreen::run(startup, path, source);
    }
    recovery::install_diagnostics();
    let reset = config::path("").and_then(|dir| config::reset::at_startup(&dir));
    let (spaces, layout_error) = match workspace::Workspaces::load() {
        Ok(w) => (w, None),
        Err(e) => (Default::default(), Some(e)),
    };
    let options = eframe::NativeOptions {
        clipboard_shortcuts: false,
        #[cfg(target_os = "linux")]
        event_loop_builder: startup.display_hook(),
        viewport: spaces.viewport(
            ViewportBuilder::default()
                .with_inner_size([1300., 800.])
                .with_min_inner_size([760., 480.]),
        ),
        ..Default::default()
    };
    eframe::run_native(
        "HexaForge",
        options,
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx);
            if let Some(level) = startup.log_level {
                app.journal.set_minimum(level);
            }
            #[cfg(target_os = "linux")]
            {
                let backend = app.desktop.init(cc);
                app.journal.push(Severity::Info, tr("Bureau"), backend);
            }
            app.clipboard = clipboard::SystemClipboard::connect();
            if let Err(e) = app.appearance.load(&cc.egui_ctx) {
                app.message = say!("Apparence — {e}" => "Appearance — {e}");
            }
            if let Err(e) = app.views.load() {
                app.message = say!("Fenêtres — {e}" => "Windows — {e}");
            }
            if let Some(language) = startup.language {
                app.views.set_language(language);
            }
            if let Some(scale) = startup.scaling {
                cc.egui_ctx.set_zoom_factor(scale);
            }
            if let Err(e) = app.programs.load() {
                app.message = say!("Programmes externes indisponibles — {e}" => "External programs unavailable — {e}");
            }
            if let Err(e) = app.checksums.load() {
                app.message = say!("Profils de calcul indisponibles — {e}" => "Calculation profiles unavailable — {e}");
            }
            match services::Settings::startup(startup.quiet || startup.safe_profile.is_some()) {
                Ok((settings, first)) => {
                    app.services = settings;
                    app.first_services = first;
                }
                Err(e) => {
                    app.message = say!("Services en ligne désactivés — {e}" => "Online services disabled — {e}")
                }
            }
            if let Err(e) = locations::load() {
                app.message = say!("Dossiers indisponibles — {e}" => "Folders unavailable — {e}");
            }
            if let Err(e) = app.catalogue.load_settings() {
                app.message = say!("Catalogue — {e}" => "Catalog — {e}");
            }
            if let Err(e) = app.library.load() {
                app.message = say!("Dossier de modèles indisponible — {e}" => "Template folder unavailable — {e}");
            }
            if let Err(e) = app.transfer.load() {
                app.message = e.to_string();
            }
            if let Err(e) = app.files.load() {
                app.message =
                    say!("Préférences indisponibles — {e}" => "Preferences unavailable — {e}");
            }
            if let Err(e) = app.favorites.load() {
                app.message = say!("Favoris des champs indisponibles — {e}" => "Field favorites unavailable — {e}");
            }
            if let Err(e) = app.books.load() {
                app.message = say!("Signets indisponibles — {e}" => "Bookmarks unavailable — {e}");
            }
            if let Err(e) = app.keys.load() {
                app.message =
                    say!("Raccourcis indisponibles — {e}" => "Shortcuts unavailable — {e}");
            }
            if let Err(e) = app.learning.load() {
                app.message = say!("Mode simplifié — {e}" => "Simple mode — {e}");
            }
            if let Err(e) = app.toolbar.load() {
                app.message = say!("Réglages de la barre d’outils indisponibles — {e}" => "Toolbar settings unavailable — {e}");
            }
            match grid::LayoutOptions::load() {
                Ok(layout) => {
                    app.layout = layout;
                    app.store_layout = true;
                }
                Err(e) => {
                    app.message = say!("Réglages de grille indisponibles — {e}" => "Grid settings unavailable — {e}")
                }
            }
            if let Err(e) = app.projects.load(app.files.options().remember) {
                app.message = say!("Projets indisponibles — {e}" => "Projects unavailable — {e}");
            }
            if let Err(e) = app
                .profiles
                .load()
                .and_then(|_| app.profiles.attach(&mut app.tabs[0]))
            {
                app.message = say!("Profils indisponibles — {e}" => "Profiles unavailable — {e}");
            }
            app.spaces = spaces;
            if let Some(e) = layout_error {
                app.message = say!("Disposition indisponible — {e}" => "Layout unavailable — {e}");
            }
            app.models.manual_only = startup.safe_profile.is_some();
            if let Err(e) = app.extensions.load(app.models.manual_only) {
                app.message = format!("Extensions · {e}");
            }
            match reset {
                Ok(Some(backup)) => {
                    app.message = format!(
                        "{} — {}",
                        interface::tr("Profil remis à neuf. L’ancien est conservé dans"),
                        backup.display()
                    );
                }
                Ok(None) => {}
                Err(e) => {
                    app.message =
                        say!("Réinitialisation interrompue — {e}" => "Reset interrupted — {e}")
                }
            }
            app.models.quiet = startup.quiet;
            if let Err(e) = app.models.load_permissions() {
                app.message = say!("Autorisations des modèles indisponibles · {e}" => "Template permissions unavailable · {e}");
            }
            if let Err(e) = app.launchers.load(app.models.manual_only) {
                app.message = say!("Lancements automatiques désactivés — {e}" => "Automatic launches disabled — {e}");
            }
            app.refresh_launchers();
            app.startup = startup;
            if let Err(e) = app.home.updates.restore() {
                app.message = say!("Mises à jour — {e}" => "Updates — {e}");
            }
            if let Err(e) = app.load_home() {
                app.message = say!("Démarrage — {e}" => "Startup — {e}");
            }
            app.journal
                .banner(Severity::Warning, "Démarrage", &app.message);
            if app.startup.quiet {
                app.message.clear();
            }
            app.dispatch(&cc.egui_ctx);
            app.apply_workspace();
            if let Err(e) = app.recovery.startup() {
                app.message =
                    say!("Récupération indisponible — {e}" => "Recovery unavailable — {e}");
            }
            Ok(Box::new(app))
        }),
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    View(views::Command),
    New,
    ColorRules,
    ProfileSettings,
    Activity,
    Diagnostics,
    WorkspaceSettings,
    HomeScreen,
    Learning,
    Help(home::Page),
    Projects,
    NewProject,
    OpenProject,
    Open,
    GdbServer,
    ProcessMap,
    Devices,
    RemoteFile,
    Udp,
    SerialConsole,
    LocalApi,
    CommandSource,
    Import,
    Save,
    SaveAs,
    SaveAll,
    SaveCopy,
    SaveSelection,
    FileParts,
    EraseFile,
    Print,
    Programs,
    Properties,
    RenameTab,
    CopyPath,
    DiskFile(documents::FileAction),
    ShowFolder,
    OpenExternal,
    CloseAll,
    CloseOthers,
    Close,
    Exit,
    Undo,
    Redo,
    All,
    Reverse,
    Copy,
    Cut,
    Paste,
    PasteText,
    CopyAs,
    CopyFormat(transfer::Format),
    PasteAs,
    Transfer,
    ExportAs,
    MarkdownReport,
    ExportImage,
    ImportText,
    Find,
    FindSelection,
    ExtractStrings,
    Constants,
    FindFiles,
    Expressions,
    Wildcards,
    Replace,
    ReplaceAll,
    Bookmark,
    QuickMark,
    ImportMarks,
    ExportMarks(bookmarks::Format),
    NextMark,
    PrevMark,
    Bookmarks,
    Rewrite(hexaforge_editor::text::rewrite::Change),
    LineCommand(text_view::Command),
    CodeTool(text_view::CodeCommand),
    DecodeSelection,
    OpenRange,
    MarkRange(usize),
    RangeSource,
    Pages,
    MiniMap,
    Visualize,
    LoadTable,
    CharacterSets,
    TextView,
    ConvertText,
    FormatText,
    FormatAgain,
    InsertFormatted,
    TransformValues,
    Sort,
    Rectangle,
    RangeEdit,
    RangeTask(range_edit::Task),
    DeleteSelection,
    SetBase,
    ImportPatch,
    ImportModified,
    ExportPatch(hexaforge_core::patch::Format),
    Compare,
    NextDiff,
    PrevDiff,
    Relocate,
    CompareThree,
    RelocationSample,
    NextChange,
    PrevChange,
    NextPlace,
    PrevPlace,
    ExportFields(structure::Format),
    ExportDiff(export::Format),
    ExportResults(export::Format),
    Jump,
    Back,
    Forward,
    Visit(usize),
    Navigate(navigation::Move),
    Next,
    Prev,
    Palette,
    Calculate,
    Wikipedia,
    Network,
    DataGraph,
    Catalogue,
    Scripts,
    Launchers,
    RustModules,
    ManageExtensions,
    Converter(converters::Kind),
    KeySettings,
    ToolbarSettings,
    FileSettings,
    Recover,
    AppearanceSettings,
    Settings,
    Fullscreen,
    Analyse,
    Identify,
    Checksums,
    Instructions,
    Inspector,
    Structure,
    Models,
    RunModel,
    ModelTool(models::Tool),
    TogglePoint(usize),
    ModelLine(usize),
    History,
    Lock,
    Insert,
    Reload,
    FollowFile,
    Clear,
}

struct App {
    #[cfg(target_os = "linux")]
    desktop: desktop::Desktop,
    tasks: job::Activity,
    journal: diagnostics::Journal,
    header: interface::Header,
    file_search: find::files::WindowState,
    views: views::Views,
    appearance: Appearance,
    checksums: checksums::Checksums,
    assembly: Box<assembly::Tool>,
    library: identify::Library,
    models: models::Runner,
    favorites: structure::Favorites,
    variables: structure::variables::Viewer,
    decoded: decoded::Decoded,
    converters: converters::Tools,
    parts: parts::Tool,
    erase: Box<erase::Tool>,
    gdb: Box<gdb::Tool>,
    process_map: Box<process_map::Tool>,
    devices: Box<devices::Tool>,
    remote: Box<remote::Tool>,
    udp: Box<udp::Tool>,
    serial_port: Box<serial_port::Tool>,
    local_api: Box<local_api::Tool>,
    command_source: Box<command_source::Tool>,
    wiki: Box<wiki::Tool>,
    network: Box<network::Tool>,
    printing: printing::Tool,
    catalogue: Box<catalogue::Catalogue>,
    scripts: Box<models::scripts::Scripts>,
    launchers: Box<catalogue::launchers::Manager>,
    extensions: Box<extensions::Panel>,
    programs: programs::Programs,
    charsets: Option<charsets::Editor>,
    formatting: formatting::Profiles,
    comparison: comparison::Comparison,
    relocation: relocation::Relocation,
    palette: palette::Palette,
    calculator: palette::Calculator,
    profiles: profiles::Profiles,
    spaces: workspace::Workspaces,
    home: home::Home,
    learning: learning::Guide,
    projects: projects::Projects,
    startup: cli::Startup,
    tabs: Vec<Tab>,
    active: usize,
    timeline: timeline::Timeline,
    serial: usize,
    mini: minimap::Map,
    visual: minimap::Visual,
    layout: grid::LayoutOptions,
    store_layout: bool,
    toolbar: toolbar::Toolbar,
    keys: shortcuts::Keys,
    files: preferences::Files,
    settings_manager: Option<preferences::Manager>,
    last_settings: settings::Page,
    services: services::Settings,
    first_services: bool,
    history: bool,
    text_search: Option<Action>,
    show_marks: bool,
    books: bookmarks::Store,
    cache: hexaforge_core::scratch::Cache,
    recovery: recovery::Manager,
    clipboard: clipboard::SystemClipboard,
    transfer: transfer::Transfer,
    import: Option<Job<cli::Imported>>,
    inspector: bool,
    search: bool,
    focus_search: bool,
    search_timer: editing::BarTimer,
    composition: editing::Composition,
    prompt: Option<Prompt>,
    message: String,
    quitting: bool,
    exit: bool,
    closing: Option<usize>,
    batch: Option<Batch>,
    launches: Vec<Job<()>>,
    last_check: Instant,
}

impl App {
    fn new(ctx: &Context) -> Self {
        setup(ctx);
        let mut message = String::new();
        let formatting = formatting::Profiles::load().unwrap_or_else(|e| {
            message = say!("Profils de formatage · {e}" => "Formatting profiles · {e}");
            Default::default()
        });
        Self {
            #[cfg(target_os = "linux")]
            desktop: Default::default(),
            tasks: job::Activity::new(ctx),
            journal: Default::default(),
            header: Default::default(),
            file_search: Default::default(),
            views: Default::default(),
            decoded: Default::default(),
            converters: Default::default(),
            parts: Default::default(),
            erase: Default::default(),
            gdb: Default::default(),
            process_map: Default::default(),
            devices: Default::default(),
            remote: Default::default(),
            udp: Default::default(),
            serial_port: Default::default(),
            local_api: Default::default(),
            command_source: Default::default(),
            wiki: Default::default(),
            network: Default::default(),
            printing: Default::default(),
            catalogue: Default::default(),
            scripts: Default::default(),
            launchers: Default::default(),
            extensions: Default::default(),
            programs: Default::default(),
            charsets: None,
            models: Default::default(),
            library: Default::default(),
            checksums: Default::default(),
            assembly: Default::default(),
            appearance: Default::default(),
            favorites: Default::default(),
            variables: Default::default(),
            comparison: Default::default(),
            relocation: Default::default(),
            palette: Default::default(),
            calculator: Default::default(),
            profiles: Default::default(),
            spaces: Default::default(),
            home: Default::default(),
            learning: Default::default(),
            projects: Default::default(),
            startup: Default::default(),
            tabs: vec![Tab {
                untitled: 1,
                ..Default::default()
            }],
            active: 0,
            timeline: Default::default(),
            serial: 1,
            mini: Default::default(),
            visual: Default::default(),
            layout: Default::default(),
            store_layout: false,
            toolbar: Default::default(),
            keys: Default::default(),
            files: Default::default(),
            settings_manager: None,
            last_settings: Default::default(),
            services: Default::default(),
            first_services: false,
            history: false,
            text_search: None,
            show_marks: false,
            books: Default::default(),
            cache: Default::default(),
            recovery: Default::default(),
            clipboard: Default::default(),
            transfer: Default::default(),
            import: None,
            inspector: true,
            search: false,
            focus_search: false,
            search_timer: Default::default(),
            composition: Default::default(),
            prompt: None,
            formatting,
            message,
            quitting: false,
            exit: false,
            closing: None,
            batch: None,
            launches: Vec::new(),
            last_check: Instant::now(),
        }
    }
    fn new_tab(&mut self) {
        self.home.hide();
        self.serial += 1;
        self.active = self.tabs.len();
        self.tabs.push(Tab {
            untitled: self.serial,
            ..Default::default()
        });
        if let Err(e) = self.profiles.attach(&mut self.tabs[self.active]) {
            self.message = e.to_string();
        }
    }
    fn open(&mut self, path: PathBuf) {
        if workspace::is_layout(&path) {
            if let Err(e) = self.spaces.import(&path) {
                self.message = e.to_string();
            }
        } else if projects::is_project(&path) {
            if let Err(e) = self.projects.open(path) {
                self.message = e.to_string();
            }
        } else if self.files.options().records.applies(&path) {
            self.startup.enqueue_image(path);
        } else {
            self.open_with(path, self.files.options().opening);
        }
    }
    fn import_file(&mut self, path: PathBuf) {
        if self.import.is_some() {
            self.message = tr("Import déjà en cours").into();
            return;
        }
        let options = self.files.options().records.import;
        self.import = Some(Job::named(tr("Import de données"), move |progress| {
            let image = records::open_with(&path, options, progress)
                .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", path.display())))?;
            Ok(cli::Imported::Image(path, Box::new(image)))
        }));
    }
    fn placeholder(&self) -> bool {
        let first = &self.tabs[0];
        self.tabs.len() == 1
            && first.doc.is_empty()
            && !first.explicit_blank
            && !self.views.has_multiple(first.id)
            && first.source_path().is_none()
            && first.suggested_path.is_none()
            && first.section.is_none()
            && first.provider.is_none()
            && first.book.empty()
            && !first.doc.dirty()
            && first.doc.redo_edit().is_none()
            && first.save.is_none()
            && first.cursor.high.is_none()
            && first.cursor.digits.is_empty()
    }
    fn add_tab(&mut self, mut tab: Tab) {
        self.home.hide();
        if tab.process_map.is_some() {
            self.process_map.open = true;
        }
        if tab.language.is_some()
            && let Some(path) = tab.doc.path()
        {
            match crate::models::debugger::points(path) {
                Ok(points) => tab.breakpoints = points,
                Err(e) => self.message = say!("Points d’arrêt · {e}" => "Breakpoints · {e}"),
            }
        }
        if let Err(e) = self.profiles.attach(&mut tab) {
            self.message = e.to_string();
        }
        self.books.attach(&mut tab);
        if let Some(path) = tab.source_path() {
            self.files
                .remember(path, tab.mapping.is_some(), &mut self.message);
        }
        if self.placeholder() {
            self.timeline.forget(self.tabs[0].id);
            self.tabs[0] = tab;
        } else {
            self.active = self.tabs.len();
            self.tabs.push(tab);
        }
    }
    fn remove(&mut self) {
        self.observe_project();
        if !self.quitting {
            self.remember_documents(false);
        }
        self.timeline.forget(self.tabs.remove(self.active).id);
        if self.tabs.is_empty() {
            self.new_tab();
            if !self.quitting {
                self.home.after_close();
            }
        }
        self.active = self.active.min(self.tabs.len() - 1);
    }
    fn close(&mut self) {
        let t = &self.tabs[self.active];
        if t.save.is_some() {
            self.message = tr("Enregistrement en cours").into();
        } else if t.doc.dirty() {
            self.close_dirty();
        } else {
            self.remove();
        }
    }
    fn quit(&mut self, ctx: &Context) {
        self.end_tour();
        if !self.quitting
            && let Err(e) = self.flush_project()
        {
            self.projects.visible = true;
            self.message =
                say!("Fermeture suspendue · projet — {e}" => "Closing suspended · project — {e}");
            return;
        }
        if !self.quitting
            && let Err(e) = self.save_session()
        {
            self.message = say!("Session non sauvegardée — {e}" => "Session not saved — {e}");
        }
        if !self.quitting {
            self.remember_documents(true);
        }
        if let Err(e) = self.spaces.flush() {
            self.message = say!("Disposition non enregistrée — {e}" => "Layout not saved — {e}");
        }
        self.quitting = true;
        if let Some(i) = self.tabs.iter().position(|t| t.save.is_some()) {
            self.active = i;
            self.message = tr("Enregistrement en cours avant fermeture").into();
        } else if self.tasks.blocking() > 0 {
            ctx.request_repaint_after(Duration::from_millis(40));
        } else if let Some(i) = self.tabs.iter().position(|t| t.doc.dirty()) {
            self.active = i;
            self.close_dirty();
        } else if self.launchers.finish(ctx) {
            self.exit = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
    }
    fn save(&mut self, save_as: bool) -> io::Result<bool> {
        let t = &self.tabs[self.active];
        if t.save.is_some() {
            return Ok(false);
        }
        let caps = t.doc.capabilities();
        if if save_as || t.doc.path().is_none() {
            !caps.save_as
        } else {
            !caps.save
        } {
            return Err(io::Error::other(tr(
                "Enregistrement interdit sur cette source",
            )));
        }
        let path = if let Some(path) = t.doc.path()
            && !save_as
        {
            path.to_owned()
        } else {
            let name = if t.doc.path().is_none()
                && (t.language.is_some() || t.is_script())
                && !t.alias.is_empty()
            {
                t.alias.clone()
            } else {
                t.source_name()
            };
            let mut dialog = crate::locations::Save.dialog().set_file_name(name);
            if let Some(dir) = t
                .doc
                .path()
                .or(t.suggested_path.as_deref())
                .and_then(|p| p.parent())
            {
                dialog = dialog.set_directory(dir);
            }
            let Some(path) = dialog.save_file() else {
                return Ok(false);
            };
            path
        };
        if let Ok(p) = path.canonicalize()
            && self
                .tabs
                .iter()
                .enumerate()
                .any(|(i, t)| i != self.active && t.source_path() == Some(&p))
        {
            return Err(io::Error::other(tr(
                "Destination déjà ouverte dans un autre onglet",
            )));
        }
        let t = &mut self.tabs[self.active];
        t.clean_model(self.files.options().code)?;
        let plan = t.doc.save_plan(path)?;
        let backup = self.files.options().backup();
        let preserve = self.files.options().preserve_time;
        self.tabs[self.active].save = Some(Job::blocking(
            say!("Enregistrement · {}" => "Saving · {}", t.title()),
            move |progress| {
                plan.run_with_options(backup.as_ref(), preserve, progress)
                    .map(Completion::Saved)
            },
        ));
        Ok(true)
    }
    fn poll(&mut self, ctx: &Context) {
        self.poll_recovery(ctx);
        self.launches.retain_mut(|j| {
            if let Some(result) = j.finished() {
                if let Err(e) = result {
                    self.message = e.to_string();
                }
                false
            } else {
                true
            }
        });
        let check = self.last_check.elapsed() >= Duration::from_secs(1);
        if check {
            self.last_check = Instant::now();
        }
        let mut closed = None;
        if self.prompt.is_none()
            && self.closing.is_none()
            && !self.quitting
            && self.batch.is_none()
            && !self.toolbar.editing()
            && !self.keys.editing()
            && !self.files.editing()
            && self.settings_manager.is_none()
            && !self.palette.visible
            && !self.transfer.editing()
            && !self.recovery.active()
            && let Some(result) = Job::poll(&mut self.import)
        {
            let location = self.startup.importing.take();
            match result {
                Ok(imported) => {
                    let mut tab = imported.tab();
                    if let Err(e) = self.profiles.attach(&mut tab) {
                        self.message = e.to_string();
                    }
                    if let Some(location) = location
                        && let Err(e) = location.apply(&mut tab)
                    {
                        self.message = e.to_string();
                    }
                    self.add_tab(tab);
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        self.dispatch(ctx);
        let mut busy = self.import.is_some();
        for (i, t) in self.tabs.iter_mut().enumerate() {
            if let Some(result) = Job::poll(&mut t.save) {
                t.loading = false;
                match result {
                    Ok(Completion::Loaded(loaded)) => {
                        if let Err(e) = t.doc.finish_preload(loaded) {
                            self.message = e.to_string();
                        }
                    }
                    Ok(Completion::Formatted(plan)) => match plan.apply(t) {
                        Ok(()) => self.message = tr("Texte formaté").into(),
                        Err(e) => {
                            self.message = e.to_string();
                            self.quitting = false;
                        }
                    },
                    Ok(Completion::Sorted(plan)) => {
                        let (count, removed) = (plan.count, plan.removed);
                        match plan.apply(&mut t.doc) {
                            Ok(range) => {
                                t.clear_columns();
                                t.cursor.select(range);
                                t.invalidate();
                                self.message = say!(
                                    "Tri terminé · {count} élément(s) conservé(s) · {removed} supprimé(s)" => "Sort complete · {count} kept · {removed} removed"
                                );
                            }
                            Err(e) => {
                                self.message = e.to_string();
                                self.quitting = false;
                            }
                        }
                    }
                    Ok(Completion::Filtered(plan)) => match plan.apply(&mut t.doc) {
                        Ok((n, first)) => {
                            if let Some(at) = first {
                                t.clear_columns();
                                t.cursor.go(at, false, t.doc.len());
                                t.invalidate();
                            }
                            self.message =
                                say!("{n} ligne(s) supprimée(s)" => "Lines deleted: {n}");
                        }
                        Err(e) => {
                            self.message = e.to_string();
                            self.quitting = false;
                        }
                    },
                    Ok(Completion::Expression(prepared)) => {
                        if let Err(e) = expressions::commit(t, prepared) {
                            self.message = e.to_string();
                            self.quitting = false;
                        }
                    }
                    Ok(Completion::Substituted(prepared)) => {
                        if let Err(e) = prepared.commit(t) {
                            self.message = e.to_string();
                            self.quitting = false;
                        }
                    }
                    Ok(Completion::Edit { edit, block }) => {
                        if let Err(e) = edit.commit(t, block) {
                            self.message = e.to_string();
                            self.quitting = false;
                        }
                    }
                    Ok(Completion::Exported { path, backup }) => {
                        self.message =
                            say!("Export terminé — {}" => "Export complete — {}", path.display());
                        if let Some(p) = backup {
                            self.message
                                .push_str(&say!("   ·   Copie de sécurité — {}" => "   ·   Backup — {}", p.display()));
                        }
                    }
                    Ok(Completion::Trashed(path)) => {
                        self.message = say!("Fichier déplacé à la corbeille — {}" => "File moved to trash — {}", path.display());
                        if let Err(e) = self.files.move_path(&path, None) {
                            self.message.push_str(&format!(" · {e}"));
                        }
                        if t.doc.dirty() {
                            t.external = true;
                            self.quitting = false;
                        } else {
                            closed = Some(i);
                        }
                    }
                    Ok(Completion::Published { revision, data }) => {
                        match t.doc.finish_publication(revision, data) {
                            Ok(()) => {
                                self.message = format!(
                                    "{} · {}",
                                    t.title(),
                                    crate::interface::tr("Écriture vérifiée par relecture")
                                )
                            }
                            Err(e) => {
                                self.message = e.to_string();
                                self.quitting = false;
                            }
                        }
                    }
                    Ok(Completion::Saved(saved)) => {
                        if let Some(path) = &saved.backup {
                            self.message = say!("Copie de sécurité enregistrée dans {}" => "Backup saved to {}", path.display());
                        }
                        let old = t.doc.path().map(|p| p.to_owned());
                        if old.is_none() && t.is_script() {
                            t.alias.clear();
                        }
                        t.doc.finish_save(saved);
                        t.suggested_path = None;
                        t.disk_change = None;
                        if t.section.take().is_some() || t.provider.take().is_some() {
                            t.alias.clear();
                        }
                        if old.as_deref() != t.doc.path() && !t.book.empty() {
                            t.book.changed = true;
                        }
                        if let Some(path) = t.doc.path() {
                            self.files.remember(path, false, &mut self.message);
                        }
                        t.external = false;
                        t.ignored = false;
                        if self.closing == Some(i) {
                            closed = Some(i);
                        }
                    }
                    Err(e) => {
                        self.message = format!("{} — {e}", t.title());
                        self.batch = None;
                        self.quitting = false;
                    }
                }
                if self.closing == Some(i) {
                    self.closing = None;
                }
            }
            if !self.recovery.keeping() && !self.learning.owns(t.id) {
                t.protect(
                    self.recovery.root.as_deref(),
                    self.files.options().recovery,
                    ctx,
                );
            }
            if let Err(e) = t.poll() {
                self.message = format!("{} — {e}", t.title());
            }
            if check && t.save.is_none() {
                t.poll_file();
            }
            busy |= t.colors.busy()
                || t.rules.busy()
                || t.analysis.job.is_some()
                || t.save.is_some()
                || t.search.job.is_some()
                || t.nav.job.is_some();
        }
        if let Some(index) = closed {
            self.active = index;
            self.remove();
        }
        if self.batch.is_some() && !self.recovery.keeping() {
            if let Err(e) = self.advance_batch() {
                self.message = e.to_string();
            }
            busy |= self.batch.is_some();
        }
        if self.quitting
            && !self.recovery.keeping()
            && self.closing.is_none()
            && self.prompt.is_none()
        {
            self.quit(ctx);
        }
        ctx.request_repaint_after(Duration::from_millis(if busy { 40 } else { 1000 }));
    }
    fn modal(&mut self, ctx: &Context) {
        let Some(mut prompt) = self.prompt.take() else {
            return;
        };
        match prompt.show(ctx, &mut self.tabs[self.active]) {
            Answer::None => {
                self.prompt = Some(prompt);
                return;
            }
            Answer::Cancel => {
                self.quitting = false;
                self.batch = None;
            }
            Answer::Discard => self.remove(),
            Answer::Keep => {
                if let Err(e) = self.keep() {
                    self.stop_close(e);
                }
            }
            Answer::Save => match self.save(!self.tabs[self.active].doc.capabilities().save) {
                Ok(true) => self.closing = Some(self.active),
                Ok(false) => {
                    self.quitting = false;
                    self.batch = None;
                }
                Err(e) => {
                    self.quitting = false;
                    self.batch = None;
                    self.message = e.to_string();
                }
            },
            Answer::Confirm => {
                if let Dialog::InsertFormatted(form) = &prompt.dialog {
                    self.converters.remember_insertion(form);
                }
                if let Dialog::Format(form) = &prompt.dialog {
                    self.formatting = form.applied();
                    if let Err(e) = self.formatting.save() {
                        self.message = say!("Formatage appliqué, profils non enregistrés · {e}" => "Formatting applied, profiles not saved · {e}");
                    }
                }
                if let Dialog::DiskFile(change) = &prompt.dialog
                    && let Err(e) = self.apply_file(change)
                {
                    prompt.error = e.to_string();
                    self.prompt = Some(prompt);
                }
            }
        }
        ctx.request_repaint();
    }
    fn action(&mut self, a: Action, ctx: &Context) -> io::Result<()> {
        use Action::*;
        let fresh = a == New && self.home.visible() && self.placeholder();
        self.switch_home(a);
        let t = &mut self.tabs[self.active];
        let len = t.doc.len();
        t.sync_columns();
        if t.save.is_some() && matches!(a, Undo | Redo | Cut | Paste | PasteText | Reload) {
            return Err(io::Error::other(tr("Enregistrement en cours")));
        }
        if matches!(
            a,
            Find | FindSelection
                | Replace
                | Analyse
                | History
                | Bookmark
                | Bookmarks
                | Compare
                | Relocate
                | CompareThree
                | ImportMarks
        ) {
            self.text_search = None;
        }
        if matches!(
            a,
            Find | FindSelection
                | Replace
                | Analyse
                | History
                | Bookmark
                | Bookmarks
                | Constants
                | ExtractStrings
                | Expressions
                | Wildcards
        ) && self.comparison.visible()
        {
            self.comparison.close();
        }
        match a {
            New => {
                if !fresh {
                    self.new_tab();
                }
            }
            ColorRules => t.colors.edit(),
            ProfileSettings => {
                self.profiles.edit(t);
                self.suggest_links();
            }
            FindFiles => self.file_search.open(t),
            Activity => self.tasks.visible = !self.tasks.visible,
            Diagnostics => self.journal.visible = !self.journal.visible,
            WorkspaceSettings => self.spaces.edit(),
            HomeScreen => self.home.show(),
            Learning => self.start_tour(ctx),
            Help(page) => self.home.open(page),
            Projects => self.projects.visible = !self.projects.visible,
            NewProject => self.project_dialog(true, false)?,
            OpenProject => self.project_dialog(false, false)?,
            GdbServer => self.gdb.toggle(),
            ProcessMap => self.process_map.toggle(),
            Devices => self.devices.toggle(&self.tabs[self.active]),
            RemoteFile => self.remote.toggle(),
            Udp => self.udp.toggle(),
            SerialConsole => self.serial_port.toggle(),
            LocalApi => self.local_api.toggle(),
            CommandSource => self.command_source.toggle(),
            Wikipedia => self.wiki.toggle(),
            Network => self.network.toggle(),
            Open => {
                if let Some(files) = crate::locations::Open.dialog().pick_files() {
                    for path in files {
                        self.open(path);
                    }
                }
            }
            Import => {
                if let Some(path) = crate::locations::ImportImage
                    .dialog()
                    .add_filter(
                        tr("Intel HEX et Motorola S-Record"),
                        &["hex", "ihex", "ihx", "srec", "s19", "s28", "s37", "mot"],
                    )
                    .add_filter(tr("Tous les fichiers"), &["*"])
                    .pick_file()
                {
                    self.import_file(path);
                }
            }
            Save if t.provider.is_some() => self.command_source.review_write(t)?,
            Save | SaveAs => {
                self.save(a == SaveAs)?;
            }
            SaveAll | CloseAll | CloseOthers => self.begin_batch(a)?,
            FileParts => self.parts.toggle(t),
            EraseFile => self.erase.open = true,
            Print => self.printing.toggle(t),
            Programs => self.programs.toggle(),
            SaveCopy | SaveSelection => self.export(a == SaveSelection)?,
            CopyPath => {
                let path = t
                    .source_path()
                    .ok_or_else(|| io::Error::other(tr("Document sans chemin")))?;
                self.clipboard.set_text(ctx, path.display().to_string())?;
            }
            DiskFile(op) => {
                self.prompt = Some(Dialog::DiskFile(documents::FileRequest::new(op, t)?).into())
            }
            RenameTab => self.prompt = Some(Dialog::Rename(t.alias.clone()).into()),
            ShowFolder | OpenExternal => self.launches.push(documents::launch(t, a == ShowFolder)?),
            Properties => {
                self.prompt = Some(Dialog::Properties(documents::Properties::new(t)).into())
            }
            Close => self.close_view(),
            View(cmd) => self.view_command(cmd)?,
            Exit => self.quit(ctx),
            Undo | Redo => t.history(a == Redo),
            All => t.cursor.select(0..len),
            Reverse => t.cursor.reverse(),
            Insert if t.doc.capabilities().can_insert() => t.cursor.insert = !t.cursor.insert,
            Insert => return Err(io::Error::other(tr("Insertion interdite sur cette source"))),
            Rectangle => t.toggle_columns()?,
            Copy | Cut if t.columns.active() => {
                if a == Cut && !t.doc.capabilities().can_delete() {
                    return Err(io::Error::other(tr("Suppression indisponible")));
                }
                let text = t.columns.block.as_ref().unwrap().copy(t.doc.snapshot())?;
                self.clipboard.set_text(ctx, text)?;
                if a == Cut {
                    t.column_delete()?;
                }
            }
            Paste | PasteText if t.columns.active() => {
                let text = self.clipboard.text()?;
                t.column_paste(&text, a == PasteText)?;
            }
            Copy | Cut => {
                if a == Cut
                    && (!t.doc.capabilities().can_delete() || t.cursor.selection(len).is_none())
                {
                    return Err(io::Error::other(tr(
                        "Sélectionnez des octets dans un document modifiable",
                    )));
                }
                self.clipboard.copy_selection(ctx, t)?;
                if a == Cut {
                    t.cursor.delete(&mut t.doc, false)?;
                }
            }
            Paste | PasteText => {
                self.clipboard
                    .paste(ctx, t, &mut self.transfer, a == PasteText)?
            }
            CopyFormat(format) => self.copy_format(format, ctx)?,
            CopyAs | PasteAs | ExportAs | ExportImage | ImportText | MarkdownReport | Transfer => {
                self.transfer_command(a)?
            }
            ImportPatch | ImportModified => self.import_patch(a == ImportModified)?,
            ExportPatch(f) => self.export_patch(f)?,
            Compare => {
                if !self.comparison.visible() {
                    self.relocation.close();
                    self.show_marks = false;
                    self.search = false;
                    self.history = false;
                    for tab in &mut self.tabs {
                        tab.analysis.visible = false;
                    }
                }
                self.comparison.toggle(&self.tabs, self.active)?;
            }
            NextDiff | PrevDiff => self.comparison.navigate(&mut self.tabs, a == PrevDiff)?,
            Relocate | CompareThree | RelocationSample => {
                if !self.relocation.visible() {
                    self.comparison.close();
                    self.show_marks = false;
                    self.search = false;
                    self.history = false;
                    for tab in &mut self.tabs {
                        tab.analysis.visible = false;
                    }
                }
                use relocation::Mode;
                match a {
                    Relocate => self.relocation.toggle(Mode::Port, &self.tabs, self.active),
                    CompareThree => self.relocation.toggle(Mode::Three, &self.tabs, self.active),
                    _ => self.relocation_sample(),
                }
            }
            NextChange | PrevChange => self.relocation.next_change(a == PrevChange),
            NextPlace | PrevPlace => self.relocation.next_place(a == PrevPlace),
            ExportFields(format) => self.export_fields(format)?,
            ExportDiff(format) => self.export_diff(format)?,
            ExportResults(format) => self.export_results(format)?,
            SetBase => self.prompt = Some(Dialog::Base(addressing::Form::new(t)).into()),
            Rewrite(change) => t.rewrite(
                change,
                self.cache.clone(),
                self.files.options().cache.clone(),
            )?,
            LineCommand(command) => t.edit_lines(command)?,
            DecodeSelection => self.decoded.toggle(t),
            Converter(kind) => self.converters.toggle(kind),
            DataGraph => t.graph.toggle(),
            Catalogue => self.catalogue.toggle(),
            Scripts => self.scripts.toggle(&self.tabs, self.active),
            Launchers => self.launchers.toggle(),
            RustModules => self.extensions.toggle(),
            ManageExtensions => self.extensions.manage(),
            OpenRange => {
                let range = t
                    .cursor
                    .selection(len)
                    .ok_or_else(|| io::Error::other(tr("Sélectionnez une plage à ouvrir")))?;
                let label = say!("Plage 0x{:X}" => "Range 0x{:X}", t.base.display(range.start));
                self.open_range(range, label)?;
            }
            MarkRange(i) => {
                let (range, label) = t.book.range(i, t.cursor.pos)?;
                self.open_range(range, label)?;
            }
            RangeSource => self.return_to_source()?,
            MiniMap => self.layout.map.enabled ^= true,
            Visualize => self.visual.toggle(),
            Pages => {
                if t.text.visible {
                    return Err(io::Error::other(tr(
                        "La pagination est disponible en vue hexadécimale",
                    )));
                }
                t.grid.pages.enabled ^= true;
                t.cursor.reveal = true;
            }
            LoadTable => self.decoded.choose(),
            CharacterSets => {
                if self.charsets.is_none() {
                    self.charsets = Some(charsets::Editor::new(t)?);
                }
            }
            TextView => t.toggle_text()?,
            CodeTool(cmd) => t.code_action(cmd)?,
            FormatText => {
                self.prompt = Some(
                    Dialog::Format(Box::new(formatting::Form::new(t, &self.formatting)?)).into(),
                );
            }
            FormatAgain => self.formatting.repeat(t)?,
            InsertFormatted => {
                self.prompt =
                    Some(Dialog::InsertFormatted(Box::new(self.converters.insertion(t)?)).into());
            }
            ConvertText => {
                if t.save.is_some() || !t.doc.capabilities().overwrite {
                    return Err(io::Error::other(tr(
                        "Document indisponible pour la conversion",
                    )));
                }
                self.prompt = Some(
                    Dialog::Conversion(Box::new(conversion::Form::new(
                        t,
                        self.cache.clone(),
                        self.files.options().cache.clone(),
                    )?))
                    .into(),
                );
            }
            Sort => {
                if t.columns.active() {
                    return Err(io::Error::other(tr(
                        "Sélectionnez une plage continue pour le tri",
                    )));
                }
                if t.save.is_some() || !t.doc.capabilities().overwrite || t.doc.is_empty() {
                    return Err(io::Error::other(tr("Aucune donnée modifiable")));
                }
                self.prompt = Some(
                    Dialog::Sort(Box::new(sorting::Form::new(
                        t,
                        self.cache.clone(),
                        self.files.options().cache.clone(),
                    )?))
                    .into(),
                );
            }
            TransformValues => {
                if t.save.is_some() || !t.doc.capabilities().overwrite || t.doc.is_empty() {
                    return Err(io::Error::other(tr("Aucune donnée modifiable")));
                }
                self.prompt = Some(
                    Dialog::Operations(Box::new(operations::Form::new(
                        t,
                        self.cache.clone(),
                        self.files.options().cache.clone(),
                    )))
                    .into(),
                );
            }
            DeleteSelection if t.columns.active() => t.column_delete()?,
            DeleteSelection => {
                if t.save.is_some() || t.cursor.selection(len).is_none() {
                    return Err(io::Error::other(tr(
                        "Sélectionnez des octets dans un document modifiable",
                    )));
                }
                t.cursor.delete(&mut t.doc, false)?;
            }
            RangeEdit | RangeTask(_) => {
                if t.save.is_some() || !t.doc.capabilities().editable() {
                    return Err(io::Error::other(tr("Modification indisponible")));
                }
                self.prompt = Some(
                    Dialog::RangeEdit(Box::new(
                        range_edit::Form::new(
                            t,
                            self.cache.clone(),
                            self.files.options().cache.clone(),
                        )
                        .starting(a, t),
                    ))
                    .into(),
                );
            }
            ReplaceAll => t.replace_all(self.cache.clone(), self.files.options().cache.clone())?,
            Constants | ExtractStrings | Expressions | Wildcards => {
                if a == Wildcards {
                    t.expressions
                        .use_wildcards(if t.search.settings.mode == query::Mode::Text {
                            &t.search.query
                        } else {
                            ""
                        });
                    self.text_search = Some(Expressions);
                } else {
                    self.text_search = (self.text_search != Some(a)).then_some(a);
                }
                if self.text_search.is_some() {
                    if a == Expressions {
                        t.expressions.focus = true;
                    }
                    self.history = false;
                    self.search = false;
                    self.show_marks = false;
                    t.analysis.visible = false;
                }
            }
            Find | Replace => {
                t.analysis.visible = false;
                t.search.replace = a == Replace;
                self.search = true;
                self.focus_search = true;
            }
            FindSelection => {
                t.selection_as_query()?;
                t.analysis.visible = false;
                t.search.replace = false;
                self.search = true;
                t.start_search()?;
            }
            Jump => t.nav.open(),
            Back | Forward | Visit(_) => self.active = self.timeline.go(a, &mut self.tabs)?,
            Navigate(mv) => {
                t.navigate(mv)?;
                if matches!(mv, navigation::Move::Parent | navigation::Move::Field) {
                    self.inspector = true;
                }
            }
            Next | Prev => {
                t.reason = Some(tr("Résultat"));
                if self.text_search == Some(Expressions) {
                    t.expressions.navigate(&mut t.cursor, a == Prev);
                } else {
                    self.search_timer = Default::default();
                    t.search.navigate(&mut t.cursor, a == Prev)
                }
            }
            Clear => t.search.clear(),
            Inspector => {
                self.inspector = !self.inspector || t.structure.visible;
                t.structure.visible = false;
            }
            Palette => self.palette.open(false),
            Calculate => self.calculator.toggle(),
            KeySettings => self.keys.configure(),
            ToolbarSettings => self.toolbar.configure(),
            FileSettings => self.files.edit(),
            Recover => self.recovery.list(false)?,
            AppearanceSettings => self.appearance.edit(),
            Settings => self.open_settings(self.last_settings),
            Fullscreen => self.appearance.fullscreen(ctx)?,
            Checksums => self.checksums.toggle(t),
            Instructions => self.assembly.toggle(t),
            Identify => t.detection.visible ^= true,
            Analyse => {
                if t.analysis.visible {
                    t.analysis.visible = false;
                    t.analysis.job = None;
                } else {
                    t.analyze(false)?;
                    self.show_marks = false;
                    self.history = false;
                    self.search = false;
                }
            }
            History => {
                t.analysis.visible = false;
                self.history = !self.history;
                if self.history {
                    self.show_marks = false;
                }
            }
            ImportMarks => self.import_marks()?,
            ExportMarks(format) => self.export_marks(format)?,
            QuickMark => t.toggle_mark()?,
            NextMark | PrevMark => t.next_mark(a == PrevMark)?,
            Bookmark => {
                t.analysis.visible = false;
                let form = bookmarks::Form::new(t, None)?;
                self.prompt = Some(Dialog::Bookmark(Box::new(form)).into());
                self.show_marks = true;
                self.history = false;
            }
            Bookmarks => {
                t.analysis.visible = false;
                self.show_marks = !self.show_marks;
                if self.show_marks {
                    self.history = false;
                }
            }
            Lock => {
                if t.save.is_none() && t.doc.can_lock() {
                    t.doc.set_locked(!t.doc.locked());
                    t.cursor.cancel_partial();
                    t.cursor.insert = false;
                }
            }
            Models => self.toggle_models(),
            RunModel => self.model_command(models::Command::Run)?,
            ModelTool(tool) => self.model_tool(tool)?,
            TogglePoint(line) => self.toggle_point(line)?,
            ModelLine(line) => self.model_line(line)?,
            Structure => {
                t.structure.visible = !t.structure.visible || !self.inspector;
                self.inspector = true;
            }
            FollowFile => t.toggle_follow()?,
            Reload if t.doc.following() => t.poll_file(),
            Reload => self.prompt = Some(Dialog::Reload.into()),
        }
        Ok(())
    }
    fn run(&mut self, action: Action, ctx: &Context) {
        self.message.clear();
        let component = interface::menu_for(action);
        if action != Action::Diagnostics
            && let Some((_, label, _)) = self.keys.catalog().find(|row| row.2 == action)
        {
            self.journal
                .push(Severity::Debug, component, interface::command(label));
        }
        if let Err(e) = self.action(action, ctx) {
            self.message = e.to_string();
            self.journal
                .banner(Severity::Error, component, &self.message);
        }
        ctx.request_repaint();
    }
    fn event(&mut self, event: Event, ctx: &Context) -> io::Result<()> {
        use Action::*;
        let t = &mut self.tabs[self.active];
        let len = t.doc.len();
        t.sync_columns();
        t.guard_grid_delete(&event, self.layout.overwrite_delete)?;
        if t.columns.active() {
            if let Event::Paste(text) = &event {
                self.clipboard.check_text(text)?;
            }
            if t.column_event(&event, ctx.input(|i| i.modifiers.command))? {
                return Ok(());
            }
        }
        if t.text.visible {
            match &event {
                Event::Paste(s) if t.save.is_none() => {
                    self.clipboard.check_text(s)?;
                    return t.write_text(s, "Collage");
                }
                Event::Text(s) if t.save.is_none() && !ctx.input(|i| i.modifiers.command) => {
                    return t.write_text(s, "Saisie de texte");
                }
                Event::Key {
                    key,
                    modifiers,
                    pressed: true,
                    ..
                } if t.text_key(*key, *modifiers)? => return Ok(()),
                _ => {}
            }
        }
        let c = &mut t.cursor;
        match event {
            Event::Copy => self.action(Copy, ctx)?,
            Event::Cut => self.action(Cut, ctx)?,
            Event::Paste(s) if t.save.is_none() => {
                self.clipboard.check_text(&s)?;
                let data = if c.ascii
                    && let Some(sheet) = &t.charset
                {
                    sheet.encode(&s)?
                } else {
                    t.grid.format.parse(&s)?
                };
                self.transfer.paste(t, data, false, None)?;
            }
            Event::Text(s) if t.save.is_none() && !ctx.input(|i| i.modifiers.command) => {
                if let Some((radix, width)) = t.grid.format.numeric() {
                    c.type_number(&mut t.doc, &s, radix, width)?;
                } else if c.ascii
                    && let Some(sheet) = &t.charset
                {
                    c.write(&mut t.doc, sheet.encode(&s)?, tr("Saisie de caractères"))?;
                } else {
                    c.type_text(&mut t.doc, &s)?;
                }
            }
            Event::Key {
                key,
                modifiers: m,
                pressed: true,
                ..
            } => {
                let cols = t.grid.cols.max(1);
                let page = cols * t.grid.rows.max(1);
                let step = if m.command {
                    self.layout.group as u64
                } else {
                    1
                };
                let target = match key {
                    Key::ArrowLeft => Some(c.pos.saturating_sub(step)),
                    Key::ArrowRight => Some(c.pos.saturating_add(step)),
                    Key::ArrowUp => Some(c.pos.saturating_sub(cols)),
                    Key::ArrowDown => Some(c.pos.saturating_add(cols)),
                    Key::PageUp => Some(c.pos.saturating_sub(page)),
                    Key::PageDown => Some(c.pos.saturating_add(page)),
                    Key::Home => Some(if m.command { 0 } else { c.pos / cols * cols }),
                    Key::End => Some(if m.command {
                        len
                    } else {
                        (c.pos / cols * cols).saturating_add(cols - 1)
                    }),
                    _ => None,
                };
                if let Some(pos) = target {
                    c.go(pos, m.shift, len);
                    return Ok(());
                }
                match key {
                    Key::Delete | Key::Backspace if t.save.is_none() => {
                        c.delete(&mut t.doc, key == Key::Backspace)?
                    }
                    Key::Tab => {
                        c.cancel_partial();
                        c.reveal = true;
                        if self.layout.two {
                            t.grid.right = !t.grid.right;
                        }
                        self.layout.sync(t);
                    }
                    Key::Escape => {
                        c.go(c.pos, false, len);
                        self.message.clear();
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn input_blocked(&self) -> bool {
        self.home.editing()
            || self.projects.modal_open()
            || self.models.waiting()
            || self.models.browsing_functions()
            || self.models.editing_environment()
            || self.erase.open
            || self.views.editing()
            || self.profiles.editing()
            || self.spaces.editing()
            || self.toolbar.editing()
            || self.keys.editing()
            || self.appearance.editing()
            || self.files.editing()
            || self.settings_manager.is_some()
            || self.palette.visible
            || self.transfer.editing()
            || self.recovery.active()
            || self.prompt.is_some()
            || self.closing.is_some()
            || self.quitting
            || self.batch.is_some()
    }
    fn input(&mut self, ctx: &Context) {
        self.tour_escape(ctx);
        if self.input_blocked() || self.launchers.capturing() {
            self.composition.clear(ctx);
            return;
        }
        for f in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.open(f.path().to_path_buf());
        }
        let focused = ctx.egui_wants_keyboard_input() || Popup::is_any_open(ctx);
        if focused || self.home.visible() || !ctx.input(|i| i.focused) {
            self.composition.clear(ctx);
        }
        if !focused {
            ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
        }
        for event in ctx.input(|i| i.events.clone()) {
            if let Event::Ime(ime) = event {
                if !focused {
                    let tab = &self.tabs[self.active];
                    let key = self.views.active_key(tab.id);
                    if let Some(text) = self.composition.event(ctx, key, tab, ime)
                        && let Err(e) = self.event(Event::Text(text), ctx)
                    {
                        self.message = e.to_string();
                    }
                }
                continue;
            }
            if self.composition.composing(ctx) {
                match event {
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        ..
                    } => {
                        self.composition.clear(ctx);
                        return;
                    }
                    Event::Key { .. } | Event::Text(_) => continue,
                    Event::PointerButton { pressed: true, .. } | Event::WindowFocused(false) => {
                        self.composition.clear(ctx)
                    }
                    _ => {}
                }
            }
            if let Event::Key {
                key,
                pressed: true,
                modifiers: m,
                ..
            } = event
            {
                if key == Key::Escape && !focused {
                    let t = &mut self.tabs[self.active];
                    if t.grid.scroll.stop_auto() | t.text.scroll.stop_auto() {
                        return;
                    }
                }
                if key == Key::Escape
                    && !focused
                    && ctx.viewport_id() == ViewportId::ROOT
                    && self.end_tour()
                {
                    ctx.request_repaint();
                    return;
                }
                if key == Key::Escape && self.home.visible() && !focused {
                    self.home.hide();
                    return;
                }
                if key == Key::Escape
                    && self.tabs[self.active].detection.classification.visible
                    && !Popup::is_any_open(ctx)
                {
                    self.tabs[self.active].detection.classification.visible = false;
                    return;
                }
                if key == Key::Escape && self.checksums.visible && !Popup::is_any_open(ctx) {
                    self.checksums.toggle(&self.tabs[self.active]);
                    ctx.memory_mut(|m| m.stop_text_input());
                    return;
                }
                if key == Key::Escape && self.tabs[self.active].columns.active() && !focused {
                    self.tabs[self.active].clear_columns();
                    return;
                }
                if key == Key::Escape && self.tabs[self.active].nav.visible {
                    self.tabs[self.active].nav.visible = false;
                    ctx.memory_mut(|m| m.stop_text_input());
                    return;
                }
                if key == Key::Escape && self.text_search.is_some() && !Popup::is_any_open(ctx) {
                    self.text_search = None;
                    return;
                }
                if key == Key::Escape && self.search {
                    self.search = false;
                    return;
                }
                if !focused
                    && ctx.viewport_id() == ViewportId::ROOT
                    && !self.home.visible()
                    && self.keys.lookup(key, m, false).is_none()
                    && !matches!(event, Event::Key { repeat: true, .. })
                    && self.launchers.shortcut(key, m, self.tabs[self.active].id)
                {
                    return;
                }
                if let Some(a) = self.keys.lookup(key, m, focused) {
                    if a == Action::Help(home::Page::Manual)
                        && !focused
                        && !self.home.visible()
                        && self.open_function_context()
                    {
                        return;
                    }
                    if self.views.shortcut_cues() {
                        self.header.shortcut(a);
                        ctx.request_repaint_of(ViewportId::ROOT);
                    }
                    if ctx.viewport_id() == ViewportId::ROOT {
                        self.run(a, ctx);
                    } else {
                        self.views.forwarded = Some(a);
                    }
                    return;
                }
            }
            if self.home.visible() {
                if !focused
                    && matches!(&event,Event::Text(s) if self.placeholder() && s.chars().all(|c|c.is_ascii_hexdigit()))
                {
                    self.home.hide();
                } else {
                    continue;
                }
            }
            if !focused && let Err(e) = self.event(event, ctx) {
                self.message = e.to_string();
            }
        }
    }
    fn show(&mut self, ui: &mut egui::Ui) {
        let _language = self.views.language().enter();
        self.tasks.bind();
        self.appearance.pace(ui.ctx());
        self.appearance.bind();
        let ctx = ui.ctx().clone();
        self.learning.bind(&ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            if !self.input_blocked() {
                self.quit(&ctx);
            }
        }
        let from = timeline::Visit::at(&self.tabs[self.active]);
        self.poll(&ctx);
        self.poll_projects(&ctx);
        self.poll_launchers(&ctx);
        if self.exit {
            return;
        }
        if let Some(error) = locations::bind(
            self.tabs[self.active]
                .source_path()
                .and_then(|path| path.parent()),
            self.projects.project_dir(),
        ) {
            self.message = error;
        }
        self.views.base_layout = self.layout;
        let origin = self.begin_profile(&ctx);
        self.layout.sync(&mut self.tabs[self.active]);
        let old_layout = self.layout;
        self.tabs[self.active].code_options(self.files.options().code);
        #[cfg(target_os = "linux")]
        self.desktop_menu(&ctx);
        self.models.settings = self.files.options().execution;
        self.input(&ctx);
        self.tabs[self.active].invalidate();
        self.library
            .poll(&mut self.tabs[self.active], &ctx, &mut self.message);
        if !self.input_blocked() || self.models.waiting() {
            self.models
                .poll(&mut self.tabs, &mut self.active, &mut self.inspector, &ctx);
            self.follow_model_error();
        }
        ctx.send_viewport_cmd(ViewportCommand::Title(
            self.views.main_title(&self.tabs, self.active),
        ));
        let locked = self.closing.is_some()
            || self.quitting
            || self.batch.is_some()
            || self.recovery.active();
        if self.input_blocked() {
            ui.disable();
        }
        self.tasks.update(&ctx, &mut self.journal);
        self.home
            .updates
            .poll(&ctx, &self.services, &mut self.message);
        self.journal
            .banner(Severity::Info, "Interface", &self.message);
        self.panels(ui);
        self.tasks.show(&ctx, ui.is_enabled());
        self.journal.show(&ctx, ui.is_enabled());
        self.show_file_search(&ctx, ui.is_enabled());
        self.visual
            .show(&ctx, ui.is_enabled(), &mut self.tabs[self.active]);
        color_rules::show(
            &ctx,
            ui.is_enabled(),
            &mut self.tabs[self.active],
            &mut self.profiles,
        );
        self.update_workspace(&ctx);
        self.observe_project();
        if self.message.is_empty()
            && let Some(message) = self.clipboard.notice(&self.tabs)
        {
            self.message = message;
            ctx.request_repaint();
        }
        self.end_profile(&ctx, origin, old_layout);
        self.show_catalogue(&ctx, ui.is_enabled());
        self.show_scripts(&ctx, ui.is_enabled());
        self.show_launchers(&ctx, ui.is_enabled());
        self.show_extensions(&ctx, ui.is_enabled());
        self.programs.show(
            &ctx,
            &self.tabs[self.active],
            ui.is_enabled(),
            &mut self.message,
        );
        self.printing.show(
            &ctx,
            &self.tabs[self.active],
            ui.is_enabled(),
            &mut self.message,
        );
        self.show_devices(&ctx, ui.is_enabled());
        self.show_gdb(&ctx, ui.is_enabled());
        self.show_process_map(&ctx, ui.is_enabled());
        self.show_remote(&ctx, ui.is_enabled());
        self.show_udp(&ctx, ui.is_enabled());
        self.show_serial(&ctx, ui.is_enabled());
        self.show_local_api(&ctx, ui.is_enabled());
        self.show_command_source(&ctx, ui.is_enabled());
        self.show_wiki(&ctx, ui.is_enabled());
        self.show_network(&ctx, ui.is_enabled());
        self.show_assembly(&ctx, ui.is_enabled());
        self.parts.show(
            &ctx,
            &self.tabs[self.active],
            ui.is_enabled(),
            &mut self.message,
        );
        self.palette.desk(
            &mut self.calculator,
            &ctx,
            &self.tabs[self.active],
            ui.is_enabled(),
        );
        self.tabs[self.active].show_graph(&ctx, ui.is_enabled());
        self.converters
            .show(&ctx, &self.tabs[self.active], ui.is_enabled());
        self.decoded
            .show(&ctx, &self.tabs[self.active], ui.is_enabled());
        if let Some(editor) = &mut self.charsets {
            let csv = editor.show(&ctx, &mut self.tabs[self.active], ui.is_enabled());
            if !editor.open {
                self.charsets = None;
            }
            if let Some(csv) = csv
                && let Err(e) = self.export_file(
                    "caracteres",
                    tr("Table de caractères"),
                    "csv",
                    move |out, _| out.write_all(csv.as_bytes()),
                )
            {
                self.message = e.to_string();
            }
        }
        if let Some(text) = self
            .checksums
            .show(&ctx, &self.tabs[self.active], ui.is_enabled())
            && let Err(e) = self.clipboard.set_text(&ctx, text)
        {
            self.message = e.to_string();
        }
        self.tabs[self.active].classification_window(&ctx, ui.is_enabled());
        self.variable_window(&ctx, ui.is_enabled());
        self.model_sections(&ctx, ui.is_enabled());
        self.field_visuals(&ctx, ui.is_enabled());
        self.model_output(&ctx, ui.is_enabled());
        self.function_modal(&ctx);
        self.environment_modal(&ctx);
        self.erase.show(&ctx, &self.tabs, &mut self.message);
        self.modal(&ctx);
        self.project_export_modal(&ctx);
        self.project_migration_modal(&ctx);
        self.project_layout_modal(&ctx);
        self.project_definition_modal(&ctx);
        self.project_files_modal(&ctx);
        self.project_reuse_modal(&ctx);
        self.models.permission_modal(&ctx, &self.tabs);
        for tab in &mut self.tabs {
            if let Err(e) = self.books.flush(tab) {
                self.message = say!("Signets non enregistrés — {e}" => "Bookmarks not saved — {e}");
            }
        }
        self.toolbar.modal(&ctx, &self.keys);
        self.keys.modal(&ctx);
        self.files.modal(&ctx);
        self.settings_modal(&ctx);
        self.appearance.modal(&ctx);
        self.views.modal(&ctx);
        self.settings_navigation(&ctx);
        self.transfer_modal(&ctx);
        self.palette_modal(&ctx);
        let mut action = None;
        self.show_tour(&ctx, &mut action);
        if let Some(action) = action {
            self.run(action, &ctx);
        }
        self.spaces.modal(&ctx);
        self.profile_modal(&ctx);
        self.switch_workspace(&ctx);
        self.home.modal(&ctx, &self.library, &self.services);
        self.recovery_window(&ctx);
        if !self.recovery.active() {
            self.home.splash(&ctx);
        }
        self.timeline.record(from, &mut self.tabs, self.active);
        if self.quitting
            && self.tasks.blocking() > 0
            && !self.recovery.active()
            && self.tabs[self.active].save.is_none()
        {
            crate::secondary::modal(
                &ctx,
                Id::unique("finish-writers"),
                tr("Finalisation des tâches en cours"),
                |ui| {
                    ui.heading(tr("Finalisation des tâches en cours"));
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(say!(
                            "{} tâche(s) avant fermeture" => "Tasks before closing: {}",
                            self.tasks.blocking()
                        ));
                        if ui.button(tr("Rester dans l’éditeur")).clicked() {
                            self.quitting = false;
                        }
                    });
                },
            );
        }
        if locked
            && !self.recovery.active()
            && let Some(job) = &self.tabs[self.active].save
        {
            crate::secondary::modal(
                &ctx,
                Id::unique("save-progress"),
                tr("Enregistrement"),
                |ui| {
                    ui.heading(self.tabs[self.active].title());
                    ui.horizontal(|ui| widgets::progress(ui, tr("Enregistrement"), job));
                },
            );
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, raw: &mut RawInput) {
        self.appearance.correct_pointer(ctx, raw);
        if !self.keys.capturing() && ctx.egui_wants_keyboard_input() {
            clipboard::route(ctx, raw);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}
