use super::*;
use crate::interface::say;
mod native;
pub(super) use native::Native;
pub(super) mod policy;
mod write;
use crate::interface::tr;
use language::include::{self, Missing, Sources};
use policy::{Action, Decision, Key};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
};
pub(super) use write::{Destination, PendingWrite};

fn dialog_width(ui: &mut Ui, width: f32) {
    let available = if ui.ctx().viewport_id() == ViewportId::ROOT {
        ui.ctx().content_rect().width() - 60.
    } else {
        ui.available_width()
    };
    ui.set_width(available.clamp(260., width));
}

pub(super) enum Step {
    Evaluate(Result<Arc<Report>, language::Error>),
    Permission(PendingRead),
    Write(Box<PendingWrite>),
}
pub(super) struct PendingRead {
    main: PathBuf,
    base: PathBuf,
    request: Missing,
    files: Sources,
    fingerprint: String,
    remember: bool,
}
impl PendingRead {
    fn key(&self) -> Key {
        Key {
            model: self.main.clone(),
            fingerprint: self.fingerprint.clone(),
            action: Action::Read,
            target: self.path(),
        }
    }

    pub(super) fn path(&self) -> PathBuf {
        self.base.join(&self.request.file)
    }
    // Only check metadata for a manual request. The chosen root is fixed before
    // confirmation, so a change on disk cannot redirect consent to a fallback.
    pub(super) fn choose_root(
        &mut self,
        previous: &std::collections::BTreeMap<PathBuf, PathBuf>,
        includes: &[PathBuf],
    ) {
        let local = self.base.clone();
        let parent = previous.get(&self.request.from);
        for root in parent
            .into_iter()
            .chain(std::iter::once(&local))
            .chain(includes)
        {
            if !missing(root, &self.request.file) {
                self.base.clone_from(root);
                break;
            }
        }
    }
    fn read(mut self) -> io::Result<Sources> {
        let path = self.path();
        load_source(&self.base, &self.request.file, &mut self.files)
            .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", path.display())))?;
        Ok(self.files)
    }
}

pub(crate) fn load_source(base: &Path, relative: &Path, files: &mut Sources) -> io::Result<()> {
    let file = open_relative(base, relative)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::other(tr(
            "L’inclusion exige un fichier ordinaire",
        )));
    }
    let remaining =
        language::MAX_SOURCE.saturating_sub(files.values().map(String::len).sum::<usize>());
    if metadata.len() > remaining as u64 {
        return Err(io::Error::other(tr("Inclusions limitées à 1 Mio")));
    }
    let mut text = String::new();
    file.take(remaining as u64 + 1).read_to_string(&mut text)?;
    if text.len() > remaining {
        return Err(io::Error::other(tr("Inclusions limitées à 1 Mio")));
    }
    files.insert(relative.to_path_buf(), text);
    Ok(())
}

fn missing(base: &Path, relative: &Path) -> bool {
    let mut path = base.to_owned();
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return false;
        };
        path.push(name);
        match path.symlink_metadata() {
            Ok(meta) if meta.is_symlink() => return false,
            Ok(_) => {}
            Err(e) => return e.kind() == io::ErrorKind::NotFound,
        }
    }
    false
}

pub(super) fn open_relative(base: &Path, relative: &Path) -> io::Result<File> {
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(io::Error::other(tr("Chemin d’inclusion interdit")));
    }
    #[cfg(unix)]
    {
        use rustix::fs::{Mode, OFlags, open, openat};
        let common =
            OFlags::CLOEXEC | OFlags::RDONLY | OFlags::NONBLOCK | OFlags::NOFOLLOW | OFlags::NOCTTY;
        let mut fd = open(
            base,
            OFlags::CLOEXEC | OFlags::DIRECTORY | OFlags::RDONLY,
            Mode::empty(),
        )?;
        let mut parts = relative.components().peekable();
        while let Some(c) = parts.next() {
            let flags = if parts.peek().is_some() {
                common | OFlags::DIRECTORY
            } else {
                common
            };
            fd = openat(fd, c.as_os_str(), flags, Mode::empty())?;
        }
        Ok(File::from(fd))
    }
    #[cfg(not(unix))]
    {
        let mut path = base.to_owned();
        for c in relative.components() {
            path.push(c);
            if std::fs::symlink_metadata(&path)?.is_symlink() {
                return Err(io::Error::other(tr(
                    "Lien symbolique interdit pour une inclusion",
                )));
            }
        }
        File::open(path)
    }
}
impl Input {
    pub(super) fn start(
        &self,
        approved: Option<PendingRead>,
        worker: Option<debugger::Worker>,
        native: &mut Native,
    ) -> Job<Step> {
        let data = self.data.clone();
        let source = self
            .source
            .as_ref()
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let path = self.source_path.clone();
        let request = self.request.clone();
        *native = Native::default();
        let mut gate = request
            .editor
            .propose_output
            .then(|| native.connect(path.clone()));
        let destinations = self.destinations.clone();
        let warnings = self.warnings;
        Job::classified(
            tr("Évaluation du modèle"),
            |step| match step {
                Step::Evaluate(Ok(_)) => crate::job::Outcome::Success,
                Step::Evaluate(Err(e)) => crate::job::Outcome::Failed(e.to_string()),
                Step::Permission(_) | Step::Write(_) => crate::job::Outcome::Permission,
            },
            move |progress| {
                source.check_sources()?;
                data.check_sources()?;
                let code = String::from_utf8(source.slice(0..source.len())?)
                    .map_err(|_| io::Error::other(tr("Le modèle doit être encodé en UTF-8")))?;
                if !progress(0, 1) {
                    return Err(io::Error::other(tr("Évaluation interrompue")));
                }
                let files = approved
                    .map(PendingRead::read)
                    .transpose()?
                    .unwrap_or_default();
                let mut expanded = match include::prepare(&code, &files, request.language) {
                    Ok(source) => source,
                    Err(include::Issue::Invalid(e)) => return Ok(Step::Evaluate(Err(e))),
                    Err(include::Issue::Include(request)) => {
                        let main = path.ok_or_else(|| {
                            io::Error::other(tr(
                                "Enregistrez le modèle pour résoudre ses inclusions",
                            ))
                        })?;
                        let base = main
                            .parent()
                            .ok_or_else(|| io::Error::other(tr("Dossier du modèle introuvable")))?
                            .to_owned();
                        return Ok(Step::Permission(PendingRead {
                            main,
                            base,
                            request,
                            fingerprint: policy::fingerprint(&code, &files)?,
                            remember: false,
                            files,
                        }));
                    }
                };
                if let Err(e) = warnings.apply(&mut expanded) {
                    return Ok(Step::Evaluate(Err(e)));
                }
                let mut hook = worker.map(|worker| debugger::Hook {
                    source: &expanded,
                    worker,
                });
                if let Some(gate) = &mut gate {
                    gate.fingerprint = policy::fingerprint(&code, &files)?;
                }
                let mut result = language::evaluate_interactive(
                    &expanded,
                    &data,
                    request,
                    progress,
                    hook.as_mut()
                        .map(|d| d as &mut dyn language::debug::Debugger),
                    gate.as_mut()
                        .map(|g| g as &mut dyn language::native::Consent),
                );
                source.check_sources()?;
                if let Ok(report) = &mut result
                    && let Some((index, text)) = report.variables.output.file.take()
                    && !text.is_empty()
                {
                    let dest = destinations
                        .iter()
                        .find(|t| t.index == index)
                        .cloned()
                        .ok_or_else(|| {
                            io::Error::other(say!(
                                "FPrintf · onglet {index} indisponible ou protégé" => "FPrintf · tab {index} unavailable or protected"
                            ))
                        })?;
                    return Ok(Step::Write(Box::new(PendingWrite {
                        target: dest,
                        model: path,
                        text,
                        report: Arc::new(result.unwrap()),
                        fingerprint: gate
                            .ok_or_else(|| {
                                io::Error::other(tr("FPrintf · autorisation indisponible"))
                            })?
                            .fingerprint,
                        answer: None,
                        remember: false,
                    })));
                }
                Ok(Step::Evaluate(result.map(Arc::new)))
            },
        )
    }
}
impl Runner {
    fn verify_inputs(&self, tabs: &[Tab]) -> io::Result<()> {
        let last = self
            .last
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Modèle arrêté")))?;
        if !last.same(&self.capture(tabs)?) {
            return Err(io::Error::other(tr("Modèle ou données modifiés")));
        }
        last.data.check_sources()?;
        if let Some((_, source)) = &last.source {
            source.check_sources()?;
        }
        Ok(())
    }

    pub(crate) fn load_permissions(&mut self) -> io::Result<()> {
        self.policy
            .load(crate::config::path("model-permissions.json")?)
    }

    pub(super) fn request_read(&mut self, tabs: &[Tab], mut pending: PendingRead) {
        self.policy.refresh();
        if !self.policy.rules.blocked(Action::Read) {
            pending.choose_root(&self.include_roots, &crate::locations::includes());
        }
        let decision = self.policy.rules.lookup(Action::Read, Some(&pending.key()));
        self.permission = Some(pending);
        match decision {
            Decision::Ask => {}
            Decision::Deny => self.decide_read(tabs, false),
            Decision::Allow => self.decide_read(tabs, true),
        }
    }

    pub fn waiting(&self) -> bool {
        self.permission.is_some()
            || self.policy.draft.is_some()
            || self.write.is_some()
            || self.native.waiting()
    }
    pub fn stop_automation(&mut self) {
        self.debug = None;
        self.diagnostic = None;
        self.auto = false;
        self.pending = None;
        self.job = None;
        self.permission = None;
        self.write = None;
        self.native = Native::default();
        self.last = None;
        self.line = None;
    }
    pub(super) fn decide_read(&mut self, tabs: &[Tab], allow: bool) {
        let Some(pending) = self.permission.take() else {
            return;
        };
        if let Err(e) = self.verify_inputs(tabs) {
            self.debug = None;
            self.log(
                say!("Source ou cible modifiée · lecture annulée · {e}" => "Source or target changed · read canceled · {e}"),
                true,
            );
            return;
        }
        self.policy.refresh();
        let allowed_by_policy =
            self.policy.rules.lookup(Action::Read, Some(&pending.key())) != Decision::Deny;
        if pending.remember && allowed_by_policy {
            let decision = if allow {
                Decision::Allow
            } else {
                Decision::Deny
            };
            if let Err(e) = self.policy.remember(pending.key(), decision) {
                self.log(
                    say!("Décision non enregistrée · {e}" => "Decision not saved · {e}"),
                    true,
                );
                self.debug = None;
                return;
            }
        }
        if !allow || !allowed_by_policy {
            self.debug = None;
            self.line = Some(pending.request.root_line);
            self.log(
                say!("Lecture refusée · {}" => "Read denied · {}", pending.request.file.display()),
                true,
            );
            return;
        }
        let worker = if self.debug.is_some() {
            self.connect(tabs)
        } else {
            None
        };
        if let Some(last) = &self.last {
            self.include_roots
                .insert(pending.request.file.clone(), pending.base.clone());
            self.job = Some(last.start(Some(pending), worker, &mut self.native));
        }
    }
    pub fn permission_modal(&mut self, ctx: &Context, tabs: &[Tab]) {
        if self.policy.draft.is_some() {
            self.policy.show(ctx);
            return;
        }
        if self.native.waiting() {
            if let Some(answer) = self.native.show(ctx) {
                self.decide_native(tabs, answer);
                ctx.request_repaint();
            }
            return;
        }
        if let Some(write) = &mut self.write {
            if self
                .policy
                .rules
                .lookup(Action::Write, write.key().as_ref())
                == Decision::Ask
            {
                write.show(ctx);
            }
            return;
        }
        let Some(pending) = &mut self.permission else {
            return;
        };
        let mut answer = None;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("model-read"),
            "Autorisation de lecture",
            |ui| {
                dialog_width(ui, 570.);
                ui.heading(tr("Autoriser la lecture d’un fichier inclus ?"));
                ui.add_space(6.);
                ui.label(small(tr("MODÈLE EN COURS")));
                ui.label(mono(pending.main.display().to_string(), colors().text));
                if !pending.request.from.as_os_str().is_empty() {
                    ui.label(say!(
                        "Demandé par {} à la ligne {}" => "Requested by {} at line {}",
                        pending.request.from.display(),
                        pending.request.line
                    ));
                } else {
                    ui.label(say!(
                        "Inclusion ou import à la ligne {}" => "Include or import at line {}",
                        pending.request.line
                    ));
                }
                ui.add_space(6.);
                ui.label(small(tr("FICHIER À LIRE")));
                ScrollArea::vertical().max_height(105.).show(ui, |ui| {
                    ui.label(mono(pending.path().display().to_string(), colors().accent));
                });
                ui.add_space(8.);
                ui.checkbox(
                    &mut pending.remember,
                    tr("Mémoriser pour cette version du modèle et ce fichier"),
                );
                ui.label(small(tr("Par défaut, cette décision vaut pour une seule lecture. Échap annule sans la mémoriser.")));
                ui.label(small(format!("SHA-256 · {}", pending.fingerprint)));
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Refuser")).clicked() {
                        answer = Some(false);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                Button::new(tr("Autoriser cette lecture")).fill(colors().selection),
                            )
                            .clicked()
                        {
                            answer = Some(true);
                        }
                    });
                });
            },
        );
        if modal.should_close() {
            pending.remember = false;
            answer = Some(false);
        }
        if let Some(allow) = answer {
            self.decide_read(tabs, allow);
            ctx.request_repaint();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_regular_files_beneath_authorized_folder_are_read() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        fs::create_dir(d.path().join("types"))?;
        fs::write(d.path().join("types/one.bt"), "typedef uint Word;")?;
        assert!(open_relative(d.path(), Path::new("types/one.bt")).is_ok());
        assert!(open_relative(d.path(), Path::new("../one.bt")).is_err());
        assert!(open_relative(d.path(), Path::new("/tmp/test")).is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("types/one.bt", d.path().join("file.bt"))?;
            std::os::unix::fs::symlink("types", d.path().join("link"))?;
            assert!(open_relative(d.path(), Path::new("file.bt")).is_err());
            assert!(open_relative(d.path(), Path::new("link/one.bt")).is_err());
        }
        Ok(())
    }
}

#[cfg(test)]
mod decisions {
    use super::*;
    use crate::models::tests::{include_session, wait};
    #[test]
    fn inclusion_grants_require_the_same_source_and_are_never_used_automatically() -> io::Result<()>
    {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        std::fs::write(dir.path().join("word.bt"), "typedef ushort Word;")?;
        let mut app = include_session(&ctx, dir.path())?;
        let policy = dir.path().join("autorisation.json");
        app.models.policy.load(policy.clone())?;
        app.models.permission.as_mut().unwrap().remember = true;
        app.models.decide_read(&app.tabs, true);
        wait(&mut app, &ctx);
        assert!(policy.is_file());
        let mut next = App::new(&ctx);
        next.models.policy.load(policy)?;
        next.open(dir.path().join("frame.bin"));
        next.open(dir.path().join("main.bt"));
        next.model_command(Command::Run)?;
        wait(&mut next, &ctx);
        assert!(!next.models.waiting());
        assert!(
            next.models
                .console
                .iter()
                .any(|(s, err)| !err && s.contains("1 champ"))
        );
        next.models.launch(&mut next.tabs, false)?;
        wait(&mut next, &ctx);
        assert!(!next.models.waiting());
        assert!(
            next.models
                .console
                .back()
                .unwrap()
                .0
                .contains("mode automatique arrêté")
        );
        let src = find(&next.tabs, next.models.source).unwrap();
        next.tabs[src]
            .doc
            .replace(0..0, "// remanié\n".as_bytes().to_vec(), "Modèle")?;
        next.model_command(Command::Run)?;
        wait(&mut next, &ctx);
        assert!(next.models.waiting());
        next.models.permission.as_mut().unwrap().remember = true;
        next.models.decide_read(&next.tabs, false);
        next.model_command(Command::Run)?;
        wait(&mut next, &ctx);
        assert!(!next.models.waiting());
        assert!(
            next.models
                .console
                .back()
                .unwrap()
                .0
                .contains("Lecture refusée")
        );
        Ok(())
    }
}
