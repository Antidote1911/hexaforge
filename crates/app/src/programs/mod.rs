mod arguments;
pub(crate) mod command;
mod ui;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, config, job::Job};
use eframe::egui::Context;
use serde::{Deserialize, Serialize};
use std::{io, path::PathBuf, time::Duration};

const MAX_PROGRAMS: usize = 64;
const FILE: &str = "programs.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Program {
    name: String,
    #[serde(with = "config::portable")]
    executable: PathBuf,
    #[serde(with = "config::portable")]
    directory: Option<PathBuf>,
    arguments: String,
    hex: bool,
    displayed: bool,
}

impl Program {
    fn validate(&self) -> io::Result<()> {
        if self.name.trim().is_empty()
            || self.name.chars().count() > 80
            || self.name.contains(['\n', '\r', '\0'])
        {
            return Err(io::Error::other(tr(
                "Nom de programme requis, 80 caractères au maximum",
            )));
        }
        if !self.executable.is_absolute() {
            return Err(io::Error::other(tr(
                "Choisissez le chemin absolu du programme",
            )));
        }
        #[cfg(windows)]
        if !self
            .executable
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        {
            return Err(io::Error::other(tr(
                "Choisissez un exécutable Windows .exe",
            )));
        }
        if let Some(dir) = &self.directory
            && !dir.is_absolute()
        {
            return Err(io::Error::other(tr(
                "Le dossier de travail doit être absolu",
            )));
        }
        if self.arguments.len() > (32 << 10)
            || self.arguments.lines().count() > 256
            || self.arguments.contains('\0')
        {
            return Err(io::Error::other(tr(
                "Arguments invalides ou supérieurs à 256 lignes ou 32 Kio",
            )));
        }
        Ok(())
    }
}

#[derive(Default, Debug, PartialEq, Eq, Clone, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct Profiles(Vec<Program>);

impl Profiles {
    pub fn validate(&self) -> io::Result<()> {
        if self.0.len() > MAX_PROGRAMS {
            return Err(io::Error::other(tr("Limite de 64 programmes")));
        }
        let mut names = std::collections::BTreeSet::new();
        let tab = Tab::default();
        for p in &self.0 {
            p.validate()
                .and_then(|_| p.expand(&tab))
                .map_err(|e| io::Error::other(format!("{} — {e}", p.name)))?;
            if !names.insert(p.name.trim().to_lowercase()) {
                return Err(io::Error::other(say!(
                    "Nom de programme en double — {}" => "Duplicate program name — {}",
                    p.name
                )));
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub(crate) struct Programs {
    open: bool,
    saved: Profiles,
    draft: Profiles,
    selected: usize,
    error: String,
    notice: String,
    jobs: Vec<Job<String>>,
}

impl Programs {
    pub fn load(&mut self) -> io::Result<()> {
        let profiles: Profiles = config::load(&config::path(FILE)?)?;
        profiles.validate()?;
        self.saved = profiles;
        self.revert();
        Ok(())
    }
    fn save(&mut self) -> io::Result<()> {
        self.draft.validate()?;
        config::save(&config::path(FILE)?, &self.draft)?;
        self.saved = self.draft.clone();
        Ok(())
    }
    fn revert(&mut self) {
        self.draft = self.saved.clone();
        self.selected = self.selected.min(self.draft.0.len().saturating_sub(1));
        self.error.clear();
        self.notice.clear();
    }
    pub fn toggle(&mut self) {
        self.open = !self.open;
    }
    fn launch(&mut self, tab: &Tab) -> io::Result<()> {
        let p = &self.draft.0[self.selected];
        let command = p.command(tab)?;
        let name = p.name.clone();
        self.spawn(command, name)
    }

    fn spawn(&mut self, mut command: std::process::Command, name: String) -> io::Result<()> {
        if self.jobs.len() >= 64 {
            return Err(io::Error::other(tr("Limite de 64 programmes en cours")));
        }
        let mut child = command
            .spawn()
            .map_err(|e| io::Error::new(e.kind(), format!("{name} — {e}")))?;
        self.notice = format!("{} · PID {}", name, child.id());
        self.jobs.push(Job::spawn(move |_| {
            let status = child.wait()?;
            if status.success() {
                Ok(name)
            } else {
                Err(io::Error::other(format!("{name} — {status}")))
            }
        }));
        Ok(())
    }
    pub(crate) fn once(&mut self, path: PathBuf, arguments: &[String]) -> io::Result<String> {
        use std::process::{Command, Stdio};
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut command = Command::new(path);
        command
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        self.spawn(command, name)?;
        Ok(self.notice.clone())
    }

    pub(crate) fn browse(&mut self, address: url::Url) -> io::Result<String> {
        if self.jobs.len() >= 64 {
            return Err(io::Error::other(tr("Limite de 64 programmes en cours")));
        }
        let browser = crate::interface::tr("Navigateur").to_owned();
        let notice = browser.clone();
        self.jobs.push(Job::spawn(move |_| {
            if crate::documents::open_with_system(address.as_str().as_ref())? {
                Ok(browser)
            } else {
                Err(io::Error::other(tr("Impossible d’ouvrir le navigateur")))
            }
        }));
        Ok(notice)
    }
    fn poll(&mut self, ctx: &Context, message: &mut String) {
        self.jobs.retain_mut(|job| {
            let Some(result) = job.finished() else {
                return true;
            };
            match result {
                Ok(name) => self.notice = format!("{name} · {}", crate::interface::tr("Terminé")),
                Err(e) => {
                    self.notice.clear();
                    self.error = e.to_string();
                    *message = self.error.clone();
                }
            }
            false
        });
        if !self.jobs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(650));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn configuration_round_trips_and_rejects_duplicate_or_invalid_entries() -> io::Result<()> {
        let p = Program {
            name: "Lecteur".into(),
            executable: std::env::current_exe()?,
            arguments: "%f\n%s\n%z".into(),
            ..Default::default()
        };
        let mut list = Profiles(vec![p.clone()]);
        list.validate()?;
        assert_eq!(
            list,
            serde_json::from_slice::<Profiles>(&serde_json::to_vec(&list)?)?
        );
        list.0.push(Program {
            name: " lecteur ".into(),
            ..p
        });
        assert!(list.validate().is_err());
        list.0.pop();
        list.0[0].arguments = "%inconnu".into();
        assert!(list.validate().is_err());
        list.0[0].arguments.clear();
        list.0[0].directory = Some("dossier relatif".into());
        assert!(list.validate().is_err());
        Ok(())
    }
}
