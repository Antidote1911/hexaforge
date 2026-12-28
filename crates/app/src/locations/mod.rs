mod dialog;
mod ui;
use crate::config;
use crate::interface::say;
use crate::interface::tr;
pub(crate) use dialog::{Kind, Kind::*};
use serde::{Deserialize, Serialize};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
};
pub(crate) use ui::{Dialogs, folder};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
enum Start {
    #[default]
    Automatic,
    Working,
    Document,
    Project,
    Last,
    Fixed,
    System,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(default, deny_unknown_fields)]
struct Rule {
    start: Start,
    #[serde(with = "config::portable")]
    folder: Option<PathBuf>,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    #[serde(with = "config::portable")]
    working: Option<PathBuf>,
    #[serde(with = "config::portable")]
    includes: Vec<PathBuf>,
    #[serde(with = "config::portable")]
    resources: Vec<PathBuf>,
    dialogs: BTreeMap<Kind, Rule>,
}

const MAX_ROOTS: usize = 16;
impl Settings {
    pub fn validate(&self) -> io::Result<()> {
        for list in [&self.includes, &self.resources] {
            if list.len() > MAX_ROOTS || list.iter().collect::<BTreeSet<_>>().len() != list.len() {
                return Err(io::Error::other(tr(
                    "Limite de 16 dossiers distincts par liste",
                )));
            }
        }
        let dirs = self.dialogs.values().filter_map(|r| r.folder.as_ref());
        for dir in self
            .working
            .iter()
            .chain(&self.includes)
            .chain(&self.resources)
            .chain(dirs)
        {
            if !dir.is_absolute() || !dir.is_dir() {
                return Err(io::Error::other(say!(
                    "Dossier inaccessible — {}" => "Folder not accessible — {}",
                    dir.display()
                )));
            }
        }
        for (&kind, rule) in &self.dialogs {
            if (rule.start == Start::Fixed) != rule.folder.is_some() {
                return Err(io::Error::other(say!(
                    "{} — choisissez un dossier" => "{} — choose a folder",
                    kind.label()
                )));
            }
        }
        Ok(())
    }

    fn candidates<'a>(
        &'a self,
        kind: Kind,
        context: &'a Context,
        suggested: Option<&'a Path>,
    ) -> impl Iterator<Item = &'a Path> {
        let rule = self.dialogs.get(&kind);
        let work = self.working.as_deref();
        let start = rule.map(|r| r.start).unwrap_or_default();
        let first = match start {
            Start::Automatic => suggested,
            Start::System => None,
            Start::Document => context.document.as_deref(),
            Start::Project => context.project.as_deref(),
            Start::Working => work,
            Start::Last => context.last.get(&kind).map(PathBuf::as_path),
            Start::Fixed => rule.and_then(|r| r.folder.as_deref()),
        };
        [first, work, suggested]
            .into_iter()
            .flatten()
            .filter(move |_| start != Start::System)
    }

    fn initial(&self, kind: Kind, context: &Context, suggested: Option<&Path>) -> Option<PathBuf> {
        self.candidates(kind, context, suggested)
            .find(|p| p.is_dir())
            .map(Path::to_owned)
    }
}

#[derive(Default)]
struct Context {
    document: Option<PathBuf>,
    project: Option<PathBuf>,
    last: BTreeMap<Kind, PathBuf>,
    error: Option<String>,
}

#[derive(Default)]
struct State {
    settings: Settings,
    context: Context,
}

// Only native dialogs on the UI thread use this state. Worker jobs receive a snapshot of the roots.
thread_local! { static STATE: RefCell<State> = RefCell::default(); }

pub(crate) fn load() -> io::Result<()> {
    let mut settings: Settings = config::load(&config::path("directories.json")?)?;
    settings.includes.truncate(MAX_ROOTS);
    settings.resources.truncate(MAX_ROOTS);
    let path = config::path("last-folders.json")?;
    let mut last: BTreeMap<Kind, PathBuf> = config::load(&path)?;
    for folder in last.values_mut() {
        config::portable::restore(folder)?;
    }
    last.retain(|kind, _| {
        settings
            .dialogs
            .get(kind)
            .is_some_and(|r| r.start == Start::Last)
    });
    STATE.with_borrow_mut(|state| {
        state.settings = settings;
        state.context.last = last;
    });
    Ok(())
}

pub(crate) fn bind(document: Option<&Path>, project: Option<&Path>) -> Option<String> {
    STATE.with_borrow_mut(|state| {
        let c = &mut state.context;
        for (src, dest) in [(document, &mut c.document), (project, &mut c.project)] {
            if src != dest.as_deref() {
                *dest = src.map(Path::to_owned);
            }
        }
        c.error.take()
    })
}

pub(crate) fn settings() -> Settings {
    STATE.with_borrow(|s| s.settings.clone())
}

pub(crate) fn includes() -> Vec<PathBuf> {
    STATE.with_borrow(|s| s.settings.includes.clone())
}

pub(crate) fn resources() -> Vec<PathBuf> {
    STATE.with_borrow(|s| s.settings.resources.clone())
}

pub(crate) fn working() -> Option<PathBuf> {
    STATE.with_borrow(|s| s.settings.working.clone().filter(|p| p.is_dir()))
}

pub(crate) fn forget_unused() -> io::Result<()> {
    STATE.with_borrow(|s| save_last(&s.context.last))
}

fn save_last(last: &BTreeMap<Kind, PathBuf>) -> io::Result<()> {
    let mut stored = last.clone();
    for folder in stored.values_mut() {
        config::portable::store(folder);
    }
    config::save(&config::path("last-folders.json")?, &stored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn dialog_rules_choose_a_directory_and_fall_back_when_it_disappears() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = |name| dir.path().join(name);
        for name in ["work", "suggestion", "project", "document", "fixed", "last"] {
            fs::create_dir(path(name))?;
        }
        let context = Context {
            document: Some(path("document")),
            project: Some(path("project")),
            last: BTreeMap::from([(Open, path("last"))]),
            error: None,
        };
        let mut settings = Settings {
            working: Some(path("work")),
            ..Default::default()
        };
        let suggested = path("suggestion");
        for (start, name) in [
            (Start::Automatic, Some("suggestion")),
            (Start::Working, Some("work")),
            (Start::Document, Some("document")),
            (Start::Project, Some("project")),
            (Start::System, None),
            (Start::Fixed, Some("fixed")),
            (Start::Last, Some("last")),
        ] {
            settings.dialogs.insert(
                Open,
                Rule {
                    start,
                    folder: (start == Start::Fixed).then(|| path("fixed")),
                },
            );
            settings.validate()?;
            assert_eq!(
                settings.initial(Open, &context, Some(&suggested)),
                name.map(path)
            );
            assert_eq!(settings.initial(Save, &context, None), Some(path("work")));
        }
        fs::remove_dir(path("last"))?;
        assert_eq!(
            settings.initial(Open, &context, Some(&suggested)),
            Some(path("work"))
        );
        fs::remove_dir(path("work"))?;
        assert_eq!(
            settings.initial(Open, &context, Some(&suggested)),
            Some(suggested)
        );
        Ok(())
    }

    #[test]
    fn settings_require_distinct_roots_and_complete_fixed_rules() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().to_owned();
        let mut settings = Settings {
            includes: vec![path.clone(), path.clone()],
            ..Default::default()
        };
        assert!(settings.validate().is_err());
        settings.includes.pop();
        settings.dialogs.insert(
            Save,
            Rule {
                start: Start::Fixed,
                folder: None,
            },
        );
        assert!(settings.validate().is_err());
        settings.dialogs.get_mut(&Save).unwrap().folder = Some(path);
        settings.validate()?;
        settings.resources.push("relative".into());
        assert!(settings.validate().is_err());
        Ok(())
    }

    #[test]
    fn dialog_names_are_unique_and_persistent() -> io::Result<()> {
        let mut settings = Settings::default();
        for &kind in Kind::ALL {
            settings.dialogs.insert(
                kind,
                Rule {
                    start: Start::Last,
                    folder: None,
                },
            );
        }
        let copy: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
        assert_eq!(copy, settings);
        assert_eq!(
            Kind::ALL.len(),
            Kind::ALL
                .iter()
                .map(|k| k.label())
                .collect::<BTreeSet<_>>()
                .len()
        );
        Ok(())
    }
}
