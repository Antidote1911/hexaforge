mod bundle;
mod definition;
mod disk;
pub(crate) use disk::is_trash;
mod exchange;
mod explorer;
mod layout;
pub(crate) use layout::Layout as ExplorerLayout;
mod legacy;
mod stage;
use crate::interface::say;
use crate::interface::tr;
use exchange::Format;
use stage::Stage;
mod panel;
mod previous;
mod reuse;
mod storage;
#[cfg(test)]
mod tests;

use crate::{App, Tab, config, job::Job, preferences::Recent, timeline::TabId};
use eframe::egui::Context;
use explorer::{Explorer, Section};
use hexaforge_core::{Document, records};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
pub use storage::is_project;
use storage::{Folder, MAX_OPEN, Manifest, Member, Version};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    layout: layout::Layout,
    recent: Vec<PathBuf>,
    favorites: Vec<Recent>,
}
#[derive(Default)]
pub struct Projects {
    options: Option<layout::Layout>,
    definition: Option<definition::Editor>,
    export: Option<bundle::Export>,
    migration: Option<legacy::Migration>,
    manager: Option<disk::Manager>,
    reuse: Option<reuse::Transfer>,
    pub visible: bool,
    current: Option<Session>,
    loading: Option<Job<Loaded>>,
    library: Library,
    settings: Option<PathBuf>,
    explorer: Explorer,
    group: String,
}
struct Session {
    path: PathBuf,
    data: Manifest,
    version: Version,
    pending: Option<Instant>,
    writing: Option<Job<Version>>,
    error: Option<String>,
}
impl Session {
    fn imported(&self) -> bool {
        exchange::foreign(&self.path)
    }
    fn manual(&self) -> bool {
        self.imported() || !self.data.auto_save
    }

    fn new(path: PathBuf, data: Manifest, version: Version) -> Self {
        Self {
            path,
            data,
            version,
            pending: None,
            writing: None,
            error: None,
        }
    }
    fn changed(&mut self) {
        self.pending = Some(Instant::now());
    }
    fn observe(&mut self, tabs: &[Tab], active: usize, link: Option<(TabId, TabId)>) {
        let mut by_path: HashMap<&Path, Vec<&Tab>> = HashMap::new();
        for t in tabs {
            if let Some(path) = t.source_path() {
                by_path.entry(path).or_default().push(t);
            }
        }
        let mut dirty = false;
        let mut current = None;
        let (mut source, mut target) = (None, None);
        for (i, m) in self.data.members.iter_mut().enumerate() {
            if let Some(t) = by_path.get(m.path.as_path()).and_then(|list| {
                list.iter()
                    .find(|t| t.mapping.as_ref().map(|m| m.options) == m.mapped)
            }) {
                dirty |= m.observe(t);
                if t.id == tabs[active].id {
                    current = Some(i);
                }
                if let Some((a, b)) = link {
                    if t.id == a {
                        source = Some(i);
                    }
                    if t.id == b {
                        target = Some(i);
                    }
                }
            } else if m.id.take().is_some() {
                dirty = true;
                m.open = false;
            }
        }
        let model = source.zip(target).filter(|(a, b)| a != b);
        if model.is_some()
            || self.data.model.is_some_and(|(a, b)| {
                self.data.members[a].issue.is_none() && self.data.members[b].issue.is_none()
            })
        {
            dirty |= model != self.data.model;
            self.data.model = model;
        }
        if current.is_some() && self.data.active != current {
            self.data.active = current;
            dirty = true;
        }
        if dirty {
            self.changed();
        }
    }
    fn complete(&mut self, result: io::Result<Version>) -> io::Result<()> {
        match result {
            Ok(v) => {
                self.version = v;
                self.error = None;
                Ok(())
            }
            Err(e) => {
                self.pending = Some(Instant::now());
                self.error = Some(e.to_string());
                Err(e)
            }
        }
    }
    fn join(&mut self) -> io::Result<()> {
        if let Some(w) = self.writing.take() {
            self.complete(w.join())?;
        }
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        self.join()?;
        if self.pending.take().is_some() {
            self.complete(storage::write(
                &self.path,
                self.data.clone(),
                Some(&self.version),
            ))?;
        }
        Ok(())
    }
    fn poll(&mut self, ctx: &Context) -> io::Result<()> {
        if let Some(r) = Job::poll(&mut self.writing) {
            self.complete(r)?;
        }
        if !self.manual()
            && self.writing.is_none()
            && self.error.is_none()
            && let Some(since) = self.pending
        {
            let delay = Duration::from_millis(750).saturating_sub(since.elapsed());
            if delay.is_zero() {
                let (p, d, v) = (self.path.clone(), self.data.clone(), self.version.clone());
                self.pending = None;
                self.writing = Some(Job::finishing(tr("Métadonnées du projet"), move |_| {
                    storage::write(&p, d, Some(&v))
                }));
            } else {
                ctx.request_repaint_after(delay);
            }
        }
        if self.writing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        Ok(())
    }
}

enum Input {
    File(Document),
    Image(records::Image),
}
type Sources = Vec<(usize, io::Result<Input>)>;
struct Loaded {
    resume: Option<Manifest>,
    warning: Option<String>,
    project: Option<Session>,
    sources: Sources,
}
fn load_source(m: &Member, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Input> {
    if !m.path.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier ordinaire attendu")));
    }
    if let Some(options) = m.mapped {
        records::open_with(&m.path, options, progress).map(Input::Image)
    } else {
        Document::open(&m.path).map(Input::File)
    }
}
fn load_project(path: PathBuf, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Loaded> {
    let path = path.canonicalize()?;
    let (mut data, version) = storage::read(&path)?;
    let sources = load_members(&mut data, progress)?;
    let warning = if exchange::foreign(&path)
        && data.workspace
        && path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("1pj"))
        && !path.with_extension("1wk").is_file()
    {
        Some(
            tr("Espace de travail lié introuvable · les fichiers du projet restent accessibles")
                .into(),
        )
    } else {
        None
    };
    Ok(Loaded {
        resume: None,
        warning,
        project: Some(Session::new(path, data, version)),
        sources,
    })
}
fn load_members(
    data: &mut Manifest,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Sources> {
    let count = data.members.len() as u64;
    let mut sources = vec![];
    for (i, m) in data.members.iter_mut().enumerate() {
        if !progress(i as u64, count) {
            return Err(io::Error::other(tr("Ouverture annulée")));
        }
        if m.open && sources.len() < MAX_OPEN {
            let result = load_source(m, &mut |_, _| progress(i as u64, count));
            sources.push((i, result));
        } else if m.open {
            m.issue =
                Some(tr("Limite de restauration atteinte. Ouvrez cette source séparément.").into());
        } else if !m.path.is_file() {
            m.issue = Some(tr("Source introuvable").into());
        }
    }
    Ok(sources)
}
impl Projects {
    pub fn load(&mut self, remember: bool) -> io::Result<()> {
        let path = config::path("projects.json")?;
        self.library = config::load(&path)?;
        if self.library.layout.first().is_none() {
            self.library.layout.visible = [true; 7];
        }
        self.settings = Some(path);
        if !remember {
            self.clear_recent()?;
        }
        Ok(())
    }
    fn persist(&self) -> io::Result<()> {
        if let Some(path) = &self.settings {
            config::save(path, &self.library)?;
        }
        Ok(())
    }
    fn clear_recent(&mut self) -> io::Result<()> {
        if !self.library.recent.is_empty() {
            self.library.recent.clear();
            self.persist()?;
        }
        Ok(())
    }
    fn remember(&mut self, path: &Path, remember: bool) -> io::Result<()> {
        if !remember {
            return self.clear_recent();
        }
        self.library.recent.retain(|p| p != path);
        self.library.recent.insert(0, path.to_owned());
        self.library.recent.truncate(12);
        self.persist()
    }
    fn select(&mut self, s: Session) {
        self.current = Some(s);
        self.visible = true;
        self.explorer.select(Section::Project);
        self.group.clear();
    }
    pub fn check_rename(&self, old: &Path, next: &Path) -> io::Result<()> {
        if let Some(s) = &self.current {
            if s.path == old || s.path == next {
                return Err(io::Error::other(tr(
                    "Fermez le projet avant de renommer son manifeste",
                )));
            }
            if s.data.members.iter().any(|m| m.path == next) {
                return Err(io::Error::other(tr("Ce chemin figure déjà dans le projet")));
            }
        }
        Ok(())
    }
    pub fn rename_source(&mut self, old: &Path, next: &Path) -> io::Result<()> {
        if let Some(s) = &mut self.current {
            let mut changed = false;
            for m in &mut s.data.members {
                if m.path == old {
                    m.path = next.into();
                    m.issue = None;
                    changed = true;
                }
            }
            if changed {
                s.changed();
            }
        }
        let mut persist = false;
        for favorite in &mut self.library.favorites {
            if favorite.path == old {
                favorite.path = next.into();
                persist = true;
            }
        }
        if persist {
            self.persist()?;
        }
        Ok(())
    }
    pub fn membership(&self, id: TabId) -> Option<&Path> {
        let s = self.current.as_ref()?;
        s.data
            .members
            .iter()
            .any(|m| m.id == Some(id))
            .then_some(s.path.as_path())
    }
    pub fn recent(&self) -> &[PathBuf] {
        &self.library.recent
    }
    pub(crate) fn search_inputs(&self) -> Option<crate::find::files::Project> {
        let data = &self.current.as_ref()?.data;
        Some(crate::find::files::Project {
            members: data
                .members
                .iter()
                .map(|m| (m.path.clone(), m.mapped))
                .collect(),
            folders: data
                .folders
                .iter()
                .map(|f| (f.path.clone(), f.mask.clone(), f.recursive))
                .collect(),
        })
    }
    pub(crate) fn project_dir(&self) -> Option<&Path> {
        self.current.as_ref()?.path.parent()
    }
    pub fn active(&self) -> bool {
        self.current.is_some()
    }
    pub fn modal_open(&self) -> bool {
        self.options.is_some()
            || self.definition.is_some()
            || self.export.is_some()
            || self.migration.is_some()
            || self.manager.is_some()
            || self.reuse.is_some()
    }
    pub fn busy(&self) -> bool {
        self.loading.is_some() || self.migration.is_some() || self.definition.is_some()
    }
    pub fn open(&mut self, path: PathBuf) -> io::Result<()> {
        if self.busy() {
            return Err(io::Error::other(tr("Ouverture de projet en cours")));
        }
        if legacy::matches(&path) {
            self.migration = Some(legacy::Migration::read(path));
            return Ok(());
        }
        if let Some(current) = &self.current
            && path.canonicalize().is_ok_and(|p| p == current.path)
        {
            self.visible = true;
            self.explorer.select(Section::Project);
            return Ok(());
        }
        self.visible = true;
        self.loading = Some(Job::named(tr("Ouverture du projet"), move |progress| {
            load_project(path, progress)
        }));
        Ok(())
    }
    fn current_mut(&mut self) -> io::Result<&mut Session> {
        self.current
            .as_mut()
            .ok_or_else(|| io::Error::other(tr("Aucun projet actif")))
    }
}
#[derive(Clone)]
pub enum Command {
    Open(PathBuf),
    Folder(PathBuf),
    Close(bool),
    Save,
    SaveAs,
    Export010(Format),
    EditDefinition,
    ExplorerOptions,
    SaveLayout,
    Bundle,
    ManageFiles,
    Detach(usize),
    Detached,
    ApplyView(usize),
    CopySource(usize),
    AddCurrent,
    AddAll,
    AddFiles,
    AddPath(Recent),
    View(usize),
    Replace(usize),
    Favorite(Recent),
    File(Recent),
    Tab(usize),
    ClearRecent,
}
fn add_tabs(data: &mut Manifest, tabs: &[Tab]) -> io::Result<()> {
    for t in tabs {
        if let Some(path) = t.source_path() {
            let i = data.add(path.to_owned(), t.mapping.as_ref().map(|m| m.options))?;
            data.members[i].observe(t);
        }
    }
    Ok(())
}
impl App {
    pub fn observe_project(&mut self) {
        if !self.quitting
            && !self.learning.touring()
            && let Some(s) = &mut self.projects.current
        {
            s.observe(&self.tabs, self.active, self.models.link());
        }
    }
    pub fn flush_project(&mut self) -> io::Result<()> {
        self.observe_project();
        if let Some(s) = &mut self.projects.current {
            if s.manual() && s.pending.is_some() {
                self.home.hide();
                self.projects.visible = true;
                return Err(io::Error::other(tr(
                    "Projet modifié · enregistrez-le ou fermez-le sans enregistrer dans l’explorateur",
                )));
            }
            s.flush()?;
        }
        Ok(())
    }
    fn select_project(&mut self, s: Session) {
        let path = s.path.clone();
        self.home.hide();
        self.projects.select(s);
        if let Err(e) = self.projects.remember(&path, self.files.options().remember) {
            self.message = say!("Projets récents — {e}" => "Recent projects — {e}");
        }
    }
    fn create_project(
        &mut self,
        path: PathBuf,
        folder: Option<PathBuf>,
        copy: bool,
    ) -> io::Result<()> {
        if self.projects.busy() {
            return Err(io::Error::other(tr("Ouverture déjà en cours")));
        }
        let mut path = std::path::absolute(path)?;
        if !is_project(&path) || legacy::matches(&path) {
            path.as_mut_os_string().push(".hfproj");
        }
        let mut data = if copy {
            self.observe_project();
            let s = self.projects.current_mut()?;
            let _ = s.join();
            s.data.clone()
        } else {
            self.flush_project()?;
            let mut d = Manifest::default();
            add_tabs(&mut d, &self.tabs)?;
            d
        };
        if let Some(folder) = folder {
            data.folders.push(Folder::new(folder));
        }
        let mut s = Session::new(path, data, Default::default());
        s.observe(&self.tabs, self.active, self.models.link());
        s.version = storage::write(&s.path, s.data.clone(), None)?;
        s.pending = None;
        self.select_project(s);
        self.message = tr("Projet créé · les documents sans chemin restent temporaires").into();
        Ok(())
    }
    pub fn project_dialog(&mut self, create: bool, copy: bool) -> io::Result<()> {
        let dialog = (if create {
            crate::locations::SaveProject
        } else {
            crate::locations::ReadProject
        })
        .dialog();
        let dialog = if create {
            dialog.add_filter(tr("Projet HexaForge"), &["hfproj"])
        } else {
            dialog
                .add_filter(
                    tr("Projets et espaces de travail"),
                    &["hfproj", "1pj", "1wk", "hexproj"],
                )
                .add_filter(tr("Ancien projet ImHex"), &["hexproj"])
                .add_filter("010 Editor", &["1pj", "1wk"])
        };
        if create {
            if let Some(path) = dialog.set_file_name(tr("Projet.hfproj")).save_file() {
                self.create_project(path, None, copy)?;
            }
        } else if let Some(path) = dialog.pick_file() {
            self.projects.open(path)?;
        }
        Ok(())
    }
    fn restore_project(&mut self, loaded: Loaded) -> io::Result<()> {
        let reopening = loaded.project.is_some() || loaded.resume.is_some();
        if reopening {
            self.models.stop_automation();
        }
        if let Some(s) = loaded.project {
            self.home.hide();
            self.flush_project()?;
            self.select_project(s);
        }
        if let Some(mut data) = loaded.resume {
            self.restore_sources(&mut data, loaded.sources, reopening)?;
        } else {
            let mut data = std::mem::take(&mut self.projects.current_mut()?.data);
            let restored = self.restore_sources(&mut data, loaded.sources, reopening);
            self.projects.current_mut()?.data = data;
            restored?;
        }
        self.observe_project();
        if reopening
            && let Some(s) = &mut self.projects.current
            && s.imported()
        {
            s.pending = None;
        }
        if let Some(warning) = loaded.warning {
            self.message = warning;
        }
        Ok(())
    }
    fn restore_sources(
        &mut self,
        data: &mut Manifest,
        sources: Sources,
        reopening: bool,
    ) -> io::Result<()> {
        let mut restored = None;
        for (i, result) in sources {
            let m = &mut data.members[i];
            let input = match result {
                Ok(v) => v,
                Err(e) => {
                    m.issue = Some(match e.kind() {
                        io::ErrorKind::NotFound => tr("Source introuvable").into(),
                        io::ErrorKind::PermissionDenied => "Lecture interdite".into(),
                        _ => e.to_string(),
                    });
                    continue;
                }
            };
            let existing = self.tabs.iter().position(|t| {
                t.source_path() == Some(&m.path)
                    && t.mapping.as_ref().map(|x| x.options) == m.mapped
            });
            let idx = if let Some(idx) = existing {
                let t = &mut self.tabs[idx];
                if reopening
                    && !t.doc.dirty()
                    && t.save.is_none()
                    && !t.external
                    && let Some(view) = &m.view
                {
                    t.text = Default::default();
                    t.analysis = Default::default();
                    t.structure = Default::default();
                    t.columns = Default::default();
                    view.apply(t);
                }
                idx
            } else {
                let mut tab = match input {
                    Input::File(doc) => {
                        let opening = self.files.options().opening;
                        let mut t = Tab {
                            doc,
                            opening,
                            language: hexaforge_models::language::Language::from_path(&m.path),
                            ..Default::default()
                        };
                        match opening.locked_for(&m.path) {
                            Ok(lock) => t.doc.set_locked(lock),
                            Err(e) => {
                                m.issue = Some(e.to_string());
                                continue;
                            }
                        }
                        if m.view.is_none()
                            && t.language.is_some()
                            && t.doc.len() <= hexaforge_models::language::MAX_SOURCE as u64
                        {
                            t.toggle_text()?;
                        }
                        t
                    }
                    Input::Image(img) => Tab::from_image(m.path.clone(), img),
                };
                self.profiles.attach(&mut tab)?;
                if let Some(view) = &m.view {
                    view.apply(&mut tab);
                }
                self.add_tab(tab);
                self.active
            };
            restored = Some(idx);
            let m = &mut data.members[i];
            m.id = Some(self.tabs[idx].id);
            m.issue = None;
        }
        let index = |i: usize| {
            self.tabs
                .iter()
                .position(|t| Some(t.id) == data.members[i].id)
        };
        if let Some(i) = data.active.and_then(index).or(restored) {
            self.active = i;
        }
        if (reopening || self.models.link().is_none())
            && let Some((a, b)) = data.model
            && let (Some(source), Some(target)) = (index(a), index(b))
        {
            self.models.suggest(&self.tabs[target], &self.tabs[source]);
        }
        if self.tabs[self.active].analysis.visible {
            self.history = false;
            self.search = false;
            self.show_marks = false;
        }
        if self.tabs[self.active].structure.visible {
            self.inspector = true;
        }
        let missing = data.members.iter().filter(|m| m.issue.is_some()).count();
        self.message = if missing > 0 {
            say!("{missing} source(s) à vérifier dans le projet" => "Sources to check in the project: {missing}")
        } else if self.projects.active() {
            tr("Projet ouvert").into()
        } else {
            tr("Session restaurée").into()
        };
        Ok(())
    }
    pub fn poll_projects(&mut self, ctx: &Context) {
        let result = (|| -> io::Result<()> {
            if !self.files.options().remember {
                self.projects.clear_recent()?;
            }
            if let Some(s) = &mut self.projects.current {
                s.poll(ctx)?;
            }
            if self.projects.loading.is_some()
                && !self.quitting
                && self.closing.is_none()
                && self.batch.is_none()
                && self.prompt.is_none()
                && !self.transfer.editing()
                && !self.profiles.editing()
                && !self.spaces.editing()
                && !self.home.editing()
                && !self.keys.editing()
                && !self.files.editing()
                && self.settings_manager.is_none()
                && !self.appearance.editing()
                && !self.toolbar.editing()
                && !self.palette.visible
                && !self.recovery.active()
            {
                ctx.request_repaint_after(Duration::from_millis(30));
                if let Some(r) = Job::poll(&mut self.projects.loading) {
                    self.restore_project(r?)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.projects.visible = true;
            self.message = say!("Projet — {e}" => "Project — {e}");
        }
    }
    fn export_010(&mut self, format: Format) -> io::Result<()> {
        self.observe_project();
        let mut data = if format == Format::Workspace || !self.projects.active() {
            let mut d = Manifest::default();
            add_tabs(&mut d, &self.tabs)?;
            d.active = d
                .members
                .iter()
                .position(|m| m.id == Some(self.tabs[self.active].id));
            d
        } else {
            self.projects.current_mut()?.data.clone()
        };
        data.workspace = format != Format::Project;
        let ext = format.extension();
        let Some(mut path) = crate::locations::ProjectExport
            .dialog()
            .add_filter("010 Editor", &[ext])
            .set_file_name(format!("Session.{ext}"))
            .save_file()
        else {
            return Ok(());
        };
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(ext))
        {
            path.as_mut_os_string().push(format!(".{ext}"));
        }
        exchange::export(&data, &path, format)?;
        self.message = say!("Export terminé — {}" => "Export complete — {}", path.display());
        if !data.detached.is_empty() {
            self.message.push_str(tr(
                " · Analyses détachées conservées uniquement dans le projet natif",
            ));
        }
        Ok(())
    }
    pub fn project_command(&mut self, c: Command) -> io::Result<()> {
        use Command::*;
        if self.projects.busy() {
            return Err(io::Error::other(tr("Ouverture de projet en cours")));
        }
        match c {
            Open(p) => self.projects.open(p)?,
            Folder(p) => {
                let p = p.canonicalize()?;
                let project = p.join("hexaforge.hfproj");
                if project.try_exists()? {
                    self.projects.open(project)?;
                } else {
                    self.create_project(project, Some(p), false)?;
                }
            }
            Close(discard) => {
                if !discard {
                    self.flush_project()?;
                } else if let Some(s) = &mut self.projects.current {
                    let _ = s.join();
                }
                self.projects.current = None;
                self.projects.explorer.select(Section::Open);
                self.message = tr("Projet fermé · onglets conservés").into();
            }
            Save => {
                self.observe_project();
                let s = self.projects.current_mut()?;
                if s.imported() {
                    self.project_dialog(true, true)?;
                } else {
                    s.flush()?;
                    self.message = tr("Métadonnées enregistrées").into();
                }
            }
            SaveAs => self.project_dialog(true, true)?,
            EditDefinition => {
                self.observe_project();
                self.projects.definition =
                    Some(definition::Editor::new(self.projects.current_mut()?)?);
            }
            ExplorerOptions => self.projects.options = Some(self.projects.library.layout),
            SaveLayout => self.projects.persist()?,
            Bundle => self.prepare_bundle()?,
            ManageFiles => self.manage_files()?,
            Detach(i) => self.detach_source(i)?,
            Detached => self.reuse_view(None, false)?,
            ApplyView(i) => self.reuse_view(Some(i), false)?,
            CopySource(i) => self.reuse_view(Some(i), true)?,
            Export010(format) => self.export_010(format)?,
            AddPath(r) => {
                let s = self.projects.current_mut()?;
                s.data.add(
                    r.path,
                    r.mapped.then_some(self.files.options().records.import),
                )?;
                s.changed();
                self.message = tr("Source ajoutée au projet").into();
            }
            AddCurrent | AddAll | AddFiles => {
                let s = self.projects.current_mut()?;
                s.changed();
                match c {
                    AddCurrent => {
                        add_tabs(&mut s.data, std::slice::from_ref(&self.tabs[self.active]))?
                    }
                    AddAll => add_tabs(&mut s.data, &self.tabs)?,
                    _ => {
                        if let Some(files) = crate::locations::ProjectFiles.dialog().pick_files() {
                            let options = self.files.options().records;
                            for p in files {
                                let mapped = options.applies(&p).then_some(options.import);
                                s.data.add(p.canonicalize()?, mapped)?;
                            }
                        }
                    }
                }
                self.projects.visible = true;
                self.projects.explorer.select(Section::Project);
            }
            View(i) | Replace(i) => {
                let s = self.projects.current_mut()?;
                if matches!(c, Replace(_)) {
                    let Some(p) = crate::locations::ReplaceSource.dialog().pick_file() else {
                        return Ok(());
                    };
                    let p = p.canonicalize()?;
                    if s.data
                        .find(&p, s.data.members[i].mapped)
                        .is_some_and(|j| j != i)
                    {
                        return Err(io::Error::other(tr("Cette source est déjà dans le projet")));
                    }
                    let m = &mut s.data.members[i];
                    m.path = p;
                    m.id = None;
                    s.changed();
                }
                let m = s.data.members[i].clone();
                if let Some(idx) = self.tabs.iter().position(|t| Some(t.id) == m.id) {
                    self.active = idx;
                } else {
                    s.data.active = Some(i);
                    s.data.members[i].open = true;
                    s.changed();
                    self.projects.loading =
                        Some(Job::named(tr("Ouverture des sources"), move |progress| {
                            Ok(Loaded {
                                resume: None,
                                warning: None,
                                project: None,
                                sources: vec![(i, load_source(&m, progress))],
                            })
                        }));
                }
            }
            Favorite(recent) => {
                let list = &mut self.projects.library.favorites;
                if let Some(i) = list.iter().position(|r| *r == recent) {
                    list.remove(i);
                } else {
                    list.insert(0, recent);
                }
                self.projects.persist()?;
            }
            File(r) => {
                if r.mapped {
                    self.startup.enqueue_image(r.path);
                } else {
                    self.open_with(r.path, self.files.options().opening);
                }
            }
            Tab(i) => self.active = i,
            ClearRecent => self.projects.clear_recent()?,
        }
        Ok(())
    }
}
