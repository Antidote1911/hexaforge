//! Scripts can see only their own tab, the selected target and an optional
//! template tab. The result remains private until the user applies its preview.
use super::*;
use crate::interface::say;
use crate::{interface::tr, secondary};
use language::{include, script};
use std::sync::Arc;
#[cfg(test)]
mod tests;
mod ui;

impl Tab {
    pub(crate) fn is_script(&self) -> bool {
        self.source_path()
            .or(self.suggested_path.as_deref())
            .unwrap_or_else(|| std::path::Path::new(&self.alias))
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("1sc"))
    }
}

#[derive(Default)]
pub(crate) struct Scripts {
    open: bool,
    script: Option<TabId>,
    target: Option<TabId>,
    template: Option<TabId>,
    before: bool,
    selection: bool,
    arguments: String,
    job: Option<Job<Review>>,
    review: Option<Review>,
    error: String,
}

impl Scripts {
    #[cfg(test)]
    pub(crate) fn succeeded(&self) -> Option<bool> {
        let result = self.review.as_ref()?.outcome.as_ref();
        Some(result.is_ok_and(|r| !r.changes.is_empty()))
    }
    /// Open the window and run a script. Its result waits in the preview.
    pub(crate) fn demonstrate(
        &mut self,
        tabs: &[Tab],
        script: TabId,
        target: TabId,
    ) -> io::Result<()> {
        self.open = true;
        self.script = Some(script);
        self.target = Some(target);
        let launch = self.capture(tabs)?;
        self.job = Some(Job::named("Exécution du script", move |progress| {
            launch.run(progress)
        }));
        Ok(())
    }
}

struct Version {
    id: TabId,
    snapshot: Snapshot,
    revision: u64,
    name: String,
}

impl Version {
    fn capture(t: &Tab) -> io::Result<Self> {
        if t.external || t.loading || t.save.is_some() || t.doc.following() {
            return Err(io::Error::other(say!(
                "Onglet indisponible ou en cours de modification · {}" => "Tab unavailable or being modified · {}",
                t.title()
            )));
        }
        Ok(Self {
            id: t.id,
            snapshot: t.doc.snapshot().clone(),
            revision: t.doc.revision(),
            name: t
                .source_path()
                .map_or_else(|| t.title(), |p| p.display().to_string()),
        })
    }

    fn verify(&self, tabs: &[Tab]) -> io::Result<usize> {
        let i = find(tabs, Some(self.id))
            .ok_or_else(|| io::Error::other(tr("Un onglet du script a été fermé")))?;
        let current = Self::capture(&tabs[i])?;
        if self.revision != current.revision
            || !self.snapshot.same_root(&current.snapshot)
            || self.name != current.name
        {
            return Err(io::Error::other(say!(
                "Onglet modifié · {} · Relancez le script" => "Tab changed · {} · Run the script again",
                self.name
            )));
        }
        self.snapshot.check_sources()?;
        Ok(i)
    }

    fn prepare(&self, script: bool) -> io::Result<include::Expanded> {
        if self.snapshot.len() > language::MAX_SOURCE as u64 {
            return Err(io::Error::other(tr("Source limitée à 1 Mio")));
        }
        let bytes = self.snapshot.slice(0..self.snapshot.len())?;
        let code = std::str::from_utf8(&bytes)
            .map_err(|_| io::Error::other(tr("Source UTF-8 attendue")))?
            .trim_start_matches('\u{feff}');
        let files = include::Sources::new();
        if script {
            include::prepare_script(code, &files)
        } else {
            include::prepare(code, &files, Language::Template)
        }
        .map_err(|e| match e {
            include::Issue::Invalid(e) => io::Error::other(e.to_string()),
            include::Issue::Include(m) => io::Error::other(say!(
                "Ligne {} · inclusion non fournie au script · {}" => "Line {} · include not provided to the script · {}",
                m.line,
                m.file.display()
            )),
        })
    }
}

struct Launch {
    script: Version,
    target: Version,
    template: Option<Version>,
    before: bool,
    request: Request,
}

struct Review {
    launch: Launch,
    outcome: Result<script::Outcome, language::Error>,
    applied: bool,
}

impl Launch {
    fn run(self, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Review> {
        let script = self.script.prepare(true)?;
        let template = self
            .template
            .as_ref()
            .map(|t| t.prepare(false))
            .transpose()?;
        let input = script::Input {
            filename: &self.script.name,
            script: &script,
            template: template.as_ref(),
            run_before: self.before,
        };
        let outcome = script::run(input, &self.target.snapshot, self.request.clone(), progress);
        Ok(Review {
            launch: self,
            outcome,
            applied: false,
        })
    }
}

impl Review {
    fn apply(&mut self, tabs: &mut [Tab]) -> io::Result<usize> {
        let target = self.launch.target.verify(tabs)?;
        self.launch.script.verify(tabs)?;
        if let Some(t) = &self.launch.template {
            t.verify(tabs)?;
        }
        let result = self
            .outcome
            .as_ref()
            .map_err(|e| io::Error::other(e.to_string()))?;
        let Some(first) = result.changes.first() else {
            return Err(io::Error::other(tr("Aucune modification à appliquer")));
        };
        let t = &mut tabs[target];
        if self.applied || t.big != self.launch.request.big {
            return Err(io::Error::other(tr(
                "Relancez le script avant de l’appliquer",
            )));
        }
        result.apply(&mut t.doc, tr("Script 010"))?;
        t.cursor.select(first.after.clone());
        t.invalidate();
        self.applied = true;
        Ok(target)
    }
}

impl Scripts {
    pub(crate) fn run_installed(
        &mut self,
        tabs: &[Tab],
        target: TabId,
        script: TabId,
    ) -> io::Result<()> {
        self.open = true;
        if self.job.is_some()
            || self.review.as_ref().is_some_and(|r| {
                !r.applied && r.outcome.as_ref().is_ok_and(|o| !o.changes.is_empty())
            })
        {
            return Err(io::Error::other(tr(
                "Terminez d’abord l’aperçu du script en cours",
            )));
        }
        self.review = None;
        self.script = Some(script);
        self.target = Some(target);
        self.template = None;
        self.before = false;
        self.selection = false;
        self.arguments.clear();
        self.error.clear();
        let launch = self.capture(tabs)?;
        self.job = Some(Job::named("Exécution du script", move |progress| {
            launch.run(progress)
        }));
        Ok(())
    }

    pub(crate) fn toggle(&mut self, tabs: &[Tab], active: usize) {
        self.open = !self.open;
        if !self.open || self.job.is_some() {
            return;
        }
        let current = &tabs[active];
        if current.is_script() {
            self.script = Some(current.id);
        } else if current.language == Some(Language::Template) {
            self.template = Some(current.id);
        } else if current.language.is_none() {
            self.target = Some(current.id);
        }
        self.defaults(tabs);
    }
    fn defaults(&mut self, tabs: &[Tab]) {
        if !tabs
            .iter()
            .any(|t| Some(t.id) == self.script && t.is_script())
        {
            self.script = tabs.iter().rev().find(|t| t.is_script()).map(|t| t.id);
        }
        let valid = |t: &&Tab| t.language.is_none() && !t.is_script();
        if !tabs.iter().filter(valid).any(|t| Some(t.id) == self.target) {
            self.target = tabs.iter().rev().find(valid).map(|t| t.id);
            self.selection = false;
        }
        if !tabs
            .iter()
            .any(|t| Some(t.id) == self.template && t.language == Some(Language::Template))
        {
            self.template = None;
            self.before = false;
        }
    }

    fn capture(&self, tabs: &[Tab]) -> io::Result<Launch> {
        let t =
            find(tabs, self.target).ok_or_else(|| io::Error::other(tr("Choisissez une cible")))?;
        let s =
            find(tabs, self.script).ok_or_else(|| io::Error::other(tr("Ouvrez un script .1sc")))?;
        let target = &tabs[t];
        if !tabs[s].is_script() || target.is_script() || target.language.is_some() || t == s {
            return Err(io::Error::other(tr(
                "Onglets du script et de la cible incorrects",
            )));
        }
        let range = if self.selection {
            target
                .cursor
                .selection(target.doc.len())
                .ok_or_else(|| io::Error::other(tr("Sélection vide dans la cible")))?
        } else {
            0..target.doc.len()
        };
        let mut editor = environment::capture(tabs, t, self.template, &range);
        editor.arguments = self.arguments.lines().map(str::to_owned).collect();
        let mut request = Request::new(Language::Template, range);
        request.editor = Arc::new(editor);
        request.environment = tabs[s].model_environment.clone();
        request.revision = target.doc.revision();
        request.big = target.big;
        let template = self
            .template
            .map(|id| {
                let model = tabs
                    .iter()
                    .find(|t| t.id == id && t.language == Some(Language::Template))
                    .ok_or_else(|| io::Error::other(tr("Modèle indisponible")))?;
                Version::capture(model)
            })
            .transpose()?;
        Ok(Launch {
            script: Version::capture(&tabs[s])?,
            target: Version::capture(target)?,
            template,
            before: self.before,
            request,
        })
    }
}
