//! Save a project view independently of its source and apply it to a new target.
use super::*;
use crate::interface::say;
use crate::interface::tr;
use storage::Detached;
#[cfg(test)]
mod tests;
mod ui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Member(usize),
    Detached(usize),
}
impl Manifest {
    fn analysis(&self, origin: Origin) -> io::Result<Detached> {
        let missing = || io::Error::other(tr("Analyse introuvable"));
        let i = match origin {
            Origin::Detached(i) => return self.detached.get(i).cloned().ok_or_else(missing),
            Origin::Member(i) => i,
        };
        let m = self.members.get(i).ok_or_else(missing)?;
        let peer = match self.model {
            Some((a, b)) if i == a => Some((b, true)),
            Some((a, b)) if i == b => Some((a, false)),
            _ => None,
        };
        Ok(Detached {
            name: m
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into(),
            mapped: m.mapped,
            group: m.group.clone(),
            view: m.view.clone(),
            peer,
        })
    }

    fn detach(&mut self, i: usize) -> io::Result<()> {
        let a = self.analysis(Origin::Member(i))?;
        if a.view.is_none() {
            return Err(io::Error::other(tr(
                "Ouvrez la source pour enregistrer son analyse",
            )));
        }
        self.detached.push(a);
        if let Err(e) = self.validate() {
            self.detached.pop();
            return Err(e);
        }
        self.remove(i);
        Ok(())
    }
}

pub(super) struct Transfer {
    origin: Origin,
    target: Option<PathBuf>,
    copy: bool,
    original: bool,
    name: String,
    keep: bool,
    job: Option<Job<Prepared>>,
    error: String,
}

struct Plan {
    data: Manifest,
    target: usize,
    source: PathBuf,
    copy: Option<disk::Import>,
    peer: Option<usize>,
}
struct Prepared {
    data: Manifest,
    target: usize,
    sources: Sources,
}
impl Plan {
    fn read(mut self, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Prepared> {
        if !progress(0, 1) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Application annulée"),
            ));
        }
        let mut sources = vec![];
        if let Some(i) = self.peer
            && self.data.members[i].id.is_none()
        {
            let input = load_source(&self.data.members[i], progress)
                .map_err(|e| io::Error::other(say!("Source associée indisponible · {e}" => "Associated source unavailable · {e}")))?;
            sources.push((i, Ok(input)));
        }
        let m = &self.data.members[self.target];
        let mut source = m.clone();
        source.path = self.source;
        let mut input = load_source(&source, progress)?;
        if !progress(0, 1) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Application annulée"),
            ));
        }
        if let Some(copy) = self.copy.take() {
            copy.run(progress)?;
            if matches!(input, Input::File(_)) {
                input = Input::File(Document::open(&m.path).map_err(|e| {
                    io::Error::other(say!("Copie créée mais ouverture impossible · {e}" => "Copy created but could not be opened · {e}"))
                })?);
            }
        }
        sources.push((self.target, Ok(input)));
        Ok(Prepared {
            data: self.data,
            target: self.target,
            sources,
        })
    }
}

fn check_target(tabs: &[Tab], path: &Path) -> io::Result<()> {
    for t in tabs {
        if t.source_path() == Some(path)
            && (t.doc.dirty()
                || t.save.is_some()
                || t.loading
                || t.external
                || t.doc.changed_on_disk()
                || t.cursor.high.is_some()
                || !t.cursor.digits.is_empty()
                || t.doc.following())
        {
            return Err(io::Error::other(tr(
                "Terminez l’édition ou rechargez le fichier cible avant d’appliquer l’analyse",
            )));
        }
    }
    Ok(())
}

impl App {
    pub(super) fn detach_source(&mut self, i: usize) -> io::Result<()> {
        self.observe_project();
        let s = self.projects.current_mut()?;
        s.data.detach(i)?;
        s.changed();
        self.message = tr("Analyse détachée · le fichier et ses onglets sont conservés").into();
        Ok(())
    }
    pub(super) fn reuse_view(&mut self, i: Option<usize>, copy: bool) -> io::Result<()> {
        self.observe_project();
        let data = &self.projects.current_mut()?.data;
        let origin = i.map_or(Origin::Detached(0), Origin::Member);
        let a = data.analysis(origin)?;
        let target = i.filter(|_| copy).map(|i| data.members[i].path.clone());
        self.projects.reuse = Some(Transfer {
            origin,
            target,
            copy,
            original: copy,
            name: a.name,
            keep: false,
            job: None,
            error: String::new(),
        });
        Ok(())
    }

    fn reuse_plan(&mut self, transfer: &Transfer) -> io::Result<Plan> {
        self.observe_project();
        let source = transfer
            .target
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Choisissez une cible")))?
            .canonicalize()?;
        if !source.is_file() || is_project(&source) {
            return Err(io::Error::other(tr("Choisissez un fichier de données")));
        }
        check_target(&self.tabs, &source)?;
        let s = self.projects.current_mut()?;
        let copy = transfer
            .copy
            .then(|| disk::Import::new(s, &source, &transfer.name))
            .transpose()?;
        let path = copy
            .as_ref()
            .map_or_else(|| source.clone(), |c| c.to.clone());
        let mut data = s.data.clone();
        if copy.is_some()
            && (self
                .tabs
                .iter()
                .any(|t| t.source_path().or(t.suggested_path.as_deref()) == Some(&path))
                || data.members.iter().any(|m| m.path == path)
                || self.books.annotated().any(|r| r.path == path))
        {
            return Err(io::Error::other(tr(
                "Nom déjà associé à une source ou à des signets",
            )));
        }
        let a = data.analysis(transfer.origin)?;
        let prior = data.find(&path, a.mapped);
        let target = data.add(path.clone(), a.mapped)?;
        if transfer.origin == Origin::Member(target) || a.peer.is_some_and(|(i, _)| i == target) {
            return Err(io::Error::other(tr(
                "Choisissez un autre fichier que la source et son modèle associé",
            )));
        }
        if a.mapped.is_none() {
            self.files.options().opening.locked_for(&path)?;
        }
        let member = &mut data.members[target];
        if prior.is_none() {
            member.group = a.group;
        }
        member.view = a.view;
        member.open = true;
        data.active = Some(target);
        if let Origin::Detached(i) = transfer.origin
            && !transfer.keep
        {
            data.detached.remove(i);
        }
        if let Some((peer, is_model)) = a.peer {
            data.model = Some(if is_model {
                (target, peer)
            } else {
                (peer, target)
            });
        }
        data.validate()?;
        Ok(Plan {
            data,
            target,
            source,
            copy,
            peer: a.peer.map(|(i, _)| i),
        })
    }
    fn accept_view(&mut self, mut loaded: Prepared) -> io::Result<()> {
        let target = loaded.target;
        let path = loaded.data.members[target].path.clone();
        check_target(&self.tabs, &path)?;
        self.models.stop_automation();
        self.restore_sources(&mut loaded.data, loaded.sources, true)?;
        if let Some(e) = &loaded.data.members[target].issue {
            return Err(io::Error::other(e.clone()));
        }
        let s = self.projects.current_mut()?;
        s.data = loaded.data;
        s.changed();
        self.observe_project();
        self.projects.explorer.select(Section::Project);
        self.projects.visible = true;
        self.message =
            say!("Vue du projet appliquée · {}" => "Project view applied · {}", path.display());
        Ok(())
    }
}
