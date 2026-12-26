use super::*;
use language::include::{self, Missing, Sources};
use std::{
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
};

pub(super) enum Step {
    Evaluate(Result<Report, language::Error>),
    Permission(PendingRead),
}
pub(super) struct PendingRead {
    main: PathBuf,
    request: Missing,
    files: Sources,
}
impl PendingRead {
    pub(super) fn path(&self) -> PathBuf {
        self.main.with_file_name(&self.request.file)
    }
    fn read(self) -> io::Result<Sources> {
        let path = self.path();
        let base = self
            .main
            .parent()
            .ok_or_else(|| io::Error::other("Dossier du modèle introuvable"))?;
        let file = open_relative(base, &self.request.file)
            .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", path.display())))?;
        let metadata = file.metadata()?;
        if !metadata.is_file() {
            return Err(io::Error::other("L’inclusion exige un fichier ordinaire"));
        }
        let mut files = self.files;
        let remaining =
            language::MAX_SOURCE.saturating_sub(files.values().map(String::len).sum::<usize>());
        if metadata.len() > remaining as u64 {
            return Err(io::Error::other("Inclusions limitées à 1 Mio"));
        }
        let mut text = String::new();
        file.take(remaining as u64 + 1).read_to_string(&mut text)?;
        if text.len() > remaining {
            return Err(io::Error::other("Inclusions limitées à 1 Mio"));
        }
        files.insert(self.request.file, text);
        Ok(files)
    }
}

pub(super) fn open_relative(base: &Path, relative: &Path) -> io::Result<File> {
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(io::Error::other("Chemin d’inclusion interdit"));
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
                return Err(io::Error::other(
                    "Lien symbolique interdit pour une inclusion",
                ));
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
    ) -> Job<Step> {
        let data = self.data.clone();
        let source = self
            .source
            .as_ref()
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let path = self.source_path.clone();
        let request = self.request.clone();
        Job::classified(
            "Évaluation du modèle",
            |step| match step {
                Step::Evaluate(Ok(_)) => crate::job::Outcome::Success,
                Step::Evaluate(Err(e)) => crate::job::Outcome::Failed(e.to_string()),
                Step::Permission(_) => crate::job::Outcome::Permission,
            },
            move |progress| {
                source.check_sources()?;
                data.check_sources()?;
                let code = String::from_utf8(source.slice(0..source.len())?)
                    .map_err(|_| io::Error::other("Le modèle doit être encodé en UTF-8"))?;
                if !progress(0, 1) {
                    return Err(io::Error::other("Évaluation interrompue"));
                }
                let files = approved
                    .map(PendingRead::read)
                    .transpose()?
                    .unwrap_or_default();
                let expanded = match include::expand(&code, &files) {
                    Ok(source) => source,
                    Err(include::Issue::Invalid(e)) => return Ok(Step::Evaluate(Err(e))),
                    Err(include::Issue::Include(request)) => {
                        let main = path.ok_or_else(|| {
                            io::Error::other("Enregistrez le modèle pour résoudre ses inclusions")
                        })?;
                        return Ok(Step::Permission(PendingRead {
                            main,
                            request,
                            files,
                        }));
                    }
                };
                let mut hook = worker.map(|worker| debugger::Hook {
                    source: &expanded,
                    worker,
                });
                let result = language::evaluate_with_debugger(
                    &expanded.code,
                    &data,
                    request,
                    progress,
                    hook.as_mut()
                        .map(|d| d as &mut dyn language::debug::Debugger),
                )
                .map_err(|e| expanded.diagnostic(e));
                source.check_sources()?;
                Ok(Step::Evaluate(result))
            },
        )
    }
}
impl Runner {
    pub fn waiting(&self) -> bool {
        self.permission.is_some()
    }
    pub fn stop_automation(&mut self) {
        self.debug = None;
        self.auto = false;
        self.pending = None;
        self.job = None;
        self.permission = None;
        self.last = None;
        self.line = None;
    }
    pub(super) fn decide_read(&mut self, tabs: &[Tab], allow: bool) {
        let Some(pending) = self.permission.take() else {
            return;
        };
        if !allow {
            self.debug = None;
            self.line = Some(pending.request.root_line);
            self.log(
                format!("Lecture refusée · {}", pending.request.file.display()),
                true,
            );
            return;
        }
        let worker = if self.debug.is_some() {
            self.connect(tabs)
        } else {
            None
        };
        if let Some(last) = &self.last
            && self.capture(tabs).is_ok_and(|cur| last.same(&cur))
        {
            self.job = Some(last.start(Some(pending), worker));
        } else {
            self.debug = None;
            self.log("Source ou cible modifiée · lecture annulée", true);
        }
    }
    pub fn permission_modal(&mut self, ctx: &Context, tabs: &[Tab]) {
        let Some(pending) = &self.permission else {
            return;
        };
        let mut answer = None;
        let modal=Modal::new(Id::unique("model-read")).show(ctx,|ui|{
            ui.set_width((ctx.content_rect().width()-60.).clamp(280.,570.));
            ui.heading("Autoriser la lecture d’un fichier inclus ?");
            ui.add_space(6.);
            ui.label(small("MODÈLE EN COURS"));
            ui.label(mono(pending.main.display().to_string(),colors().text));
            if !pending.request.from.as_os_str().is_empty(){
                ui.label(format!("Demandé par {} à la ligne {}",pending.request.from.display(),pending.request.line));
            } else {
                ui.label(format!("Directive #include à la ligne {}",pending.request.line));
            }
            ui.add_space(6.);
            ui.label(small("FICHIER À LIRE"));
            ScrollArea::vertical().max_height(105.).show(ui,|ui|{
                ui.label(mono(pending.path().display().to_string(),colors().accent));
            });
            ui.add_space(8.);
            ui.label("Cette autorisation vaut pour une seule lecture sur disque pendant cette évaluation. Chaque autre fichier demandé fera l’objet d’une décision séparée.");
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                if ui.button("Refuser").clicked(){answer=Some(false);}
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if ui.add(Button::new("Autoriser cette lecture").fill(colors().selection)).clicked(){answer=Some(true);}
                });
            });
        });
        if modal.should_close() {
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
