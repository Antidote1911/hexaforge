//! Remote input is always an explicitly requested read-only snapshot.
mod sftp;
#[cfg(test)]
mod tests;
mod transport;
mod ui;

use crate::{App, Tab, interface::tr, job::Job, services::Settings};
use hexaforge_core::{Access, Document, Snapshot, scratch::Cache};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum FileKind {
    Directory,
    Regular,
    Link,
    #[default]
    Other,
}

#[derive(Debug)]
struct Entry {
    name: String,
    kind: FileKind,
    size: Option<u64>,
}

#[derive(Default, Clone, PartialEq, Eq)]
struct Endpoint {
    host: String,
    user: String,
    port: String,
}

fn check_path(path: &str) -> io::Result<()> {
    if path.is_empty()
        || path.len() > 4096
        || path
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err(io::Error::other(tr(
            "Chemin distant vide, trop long ou contenant des caractères de contrôle",
        )));
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Browse,
    Direct,
}

#[derive(Clone)]
enum Action {
    List(String),
    Open(String, Mode),
}

impl Action {
    fn path(&self) -> &str {
        match self {
            Self::List(path) | Self::Open(path, _) => path,
        }
    }
}

enum Reply {
    Listed(String, Vec<Entry>),
    Loaded(String, Snapshot),
}

const MAX_SIZE: u64 = 512 << 20;
fn receive_file(
    size: u64,
    write: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<Snapshot> {
    if size > MAX_SIZE {
        return Err(io::Error::other(tr("Fichier distant limité à 512 Mio")));
    }
    Cache::default().generate(size, 8 << 20, None, write)
}

fn join(folder: &str, name: &str) -> String {
    format!("{}/{}", folder.trim_end_matches('/'), name)
}

fn parent(folder: &str) -> String {
    match folder.trim_end_matches('/').rsplit_once('/') {
        Some(("", _)) => "/".into(),
        Some((base, _)) => base.into(),
        None if folder.starts_with('/') => "/".into(),
        None => ".".into(),
    }
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    endpoint: Endpoint,
    mode: Mode,
    path: String,
    filter: String,
    folder: Option<String>,
    entries: Vec<Entry>,
    selected: Option<usize>,
    error: String,
    job: Option<Job<Reply>>,
    canceled: bool,
}

impl Tool {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.close();
        }
    }
    fn clear(&mut self) {
        self.folder = None;
        self.entries.clear();
        self.selected = None;
        self.filter.clear();
        self.error.clear();
    }
    fn cancel(&mut self) {
        if let Some(task) = &self.job {
            task.cancel();
            self.canceled = true;
        }
    }
    fn close(&mut self) {
        self.cancel();
        self.clear();
        self.endpoint = Default::default();
        self.path.clear();
    }
    fn start(&mut self, action: Action, online: bool) {
        if self.job.is_some() {
            return;
        }
        if !online {
            self.error = tr("Services en ligne désactivés").into();
            return;
        }
        let command = match self.endpoint.command(&action) {
            Ok(cmd) => cmd,
            Err(e) => {
                self.error = e.to_string();
                return;
            }
        };
        self.error.clear();
        if matches!(action, Action::List(_)) {
            self.selected = None;
        }
        self.canceled = false;
        self.job = Some(Job::named(tr("Lecture distante"), move |progress| {
            transport::transfer(command, action, progress)
        }));
    }
    fn finish(&mut self, ctx: &eframe::egui::Context) -> Option<Tab> {
        let Some(result) = Job::poll(&mut self.job) else {
            if self.job.is_some() {
                ctx.request_repaint_after(std::time::Duration::from_millis(75));
            }
            return None;
        };
        if !self.open || self.canceled {
            return None;
        }
        match result {
            Err(e) => self.error = e.to_string(),
            Ok(Reply::Listed(path, list)) => {
                self.clear();
                self.path.clone_from(&path);
                self.folder = Some(path);
                self.entries = list;
            }
            Ok(Reply::Loaded(path, data)) => {
                let name = path.rsplit('/').next().unwrap_or(&path);
                let alias = format!("{name} · {}", self.endpoint.host);
                let doc = match Document::from_source(data, Access::ReadOnly.capabilities()) {
                    Ok(doc) => doc,
                    Err(e) => {
                        self.error = e.to_string();
                        return None;
                    }
                };
                self.open = false;
                self.close();
                return Some(Tab {
                    doc,
                    alias,
                    ..Default::default()
                });
            }
        }
        None
    }
}

impl App {
    pub(crate) fn show_remote(&mut self, ctx: &eframe::egui::Context, enabled: bool) {
        let online = self.services != Settings::Offline;
        if !online {
            self.remote.cancel();
        }
        if let Some(tab) = self.remote.finish(ctx) {
            self.comparison.close();
            self.add_tab(tab);
            self.message = tr("Copie distante ouverte en lecture seule").into();
        }
        if self.remote.open {
            let settings = self.remote.show(ctx, enabled, online);
            if settings {
                self.settings_manager = Some(crate::preferences::Manager::services(self));
            }
        }
    }
}
