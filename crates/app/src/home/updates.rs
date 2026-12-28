//! Release metadata only. The server cannot choose a download URL or invoke
//! an installer. A browser link is built from the project and a SemVer tag.
use crate::{config, interface::tr, job::Job, services::Settings};
use eframe::egui::Context;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[cfg(test)]
mod tests;
mod ui;

const API: &str = "https://api.github.com/repos/Antidote1911/hexaforge/releases?per_page=100";
const TAGS: &str = "https://github.com/Antidote1911/hexaforge/releases/tag/";
const LIMIT: u64 = 4 << 20;
const DAY: u64 = 86400;
const CACHE: &str = "releases-cache.json";
const PREFERENCES: &str = "updates.json";

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn installed() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("Cargo version")
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    development: bool,
    daily: bool,
}

#[derive(Deserialize, Serialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    body: Option<String>,
    published_at: Option<String>,
}
impl Release {
    fn version(&self) -> Option<Version> {
        if self.draft || self.tag_name.len() > 128 {
            return None;
        }
        let tag = self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name);
        Version::parse(tag).ok()
    }
    fn stable(&self) -> bool {
        !self.prerelease && self.version().is_some_and(|v| v.pre.is_empty())
    }
    fn url(&self) -> Option<String> {
        self.version()?;
        Some(format!("{TAGS}{}", self.tag_name))
    }
}

#[derive(Deserialize, Serialize, Default)]
struct Feed {
    checked: u64,
    releases: Vec<Release>,
}

#[derive(PartialEq, Eq, Debug)]
enum Status {
    Newer,
    StableReturn,
    Same,
    Older,
}

impl Feed {
    fn normalized(mut self) -> io::Result<Self> {
        if self.releases.len() > 100 {
            return Err(io::Error::other(tr("Trop de versions dans la réponse")));
        }
        let input = self.releases.len();
        self.releases.retain(|r| r.version().is_some());
        if input > 0 && self.releases.is_empty() {
            return Err(io::Error::other(tr("Aucune étiquette de version reconnue")));
        }
        self.releases.sort_by(|a, b| {
            b.version()
                .unwrap()
                .cmp_precedence(&a.version().unwrap())
                .then_with(|| a.prerelease.cmp(&b.prerelease))
        });
        Ok(self)
    }
    fn visible(&self, development: bool) -> impl Iterator<Item = &Release> {
        self.releases
            .iter()
            .filter(move |r| development || r.stable())
    }
    fn status(&self, local: &Version, development: bool) -> Option<Status> {
        let candidate = self.visible(development).next()?.version()?;
        Some(match candidate.cmp_precedence(local) {
            std::cmp::Ordering::Greater => Status::Newer,
            std::cmp::Ordering::Equal => Status::Same,
            std::cmp::Ordering::Less if !development && !local.pre.is_empty() => {
                Status::StableReturn
            }
            std::cmp::Ordering::Less => Status::Older,
        })
    }
    fn read(path: &Path) -> io::Result<Self> {
        let mut bytes = vec![];
        File::open(path)?.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err(io::Error::other(tr("Copie des versions trop grande")));
        }
        serde_json::from_slice::<Self>(&bytes)?.normalized()
    }
}

fn check(path: &Path, download: impl FnOnce(&str, u64) -> io::Result<Vec<u8>>) -> io::Result<Feed> {
    let bytes = download(API, LIMIT)?;
    let feed = Feed {
        checked: now(),
        releases: serde_json::from_slice(&bytes)?,
    }
    .normalized()?;
    let encoded = serde_json::to_vec(&feed)?;
    if encoded.len() as u64 > LIMIT {
        return Err(io::Error::other(tr("Liste des versions trop grande")));
    }
    config::write_atomic(path, |out| {
        use io::Write as _;
        out.write_all(&encoded)
    })?;
    Ok(feed)
}

#[derive(Default)]
pub(crate) struct Updates {
    root: Option<PathBuf>,
    prefs: Preferences,
    feed: Feed,
    retry: u64,
    working: Option<Job<Feed>>,
    browser: Option<Job<bool>>,
    error: String,
    selected: usize,
    page: usize,
}

impl Updates {
    pub(crate) fn restore(&mut self) -> io::Result<()> {
        self.restore_from(config::path("")?)
    }
    fn restore_from(&mut self, root: PathBuf) -> io::Result<()> {
        self.root = Some(root.clone());
        self.prefs = config::load(&root.join(PREFERENCES))?;
        let cache = root.join(CACHE);
        if cache.try_exists()? {
            match Feed::read(&cache) {
                Ok(list) => self.feed = list,
                Err(err) => self.error = err.to_string(),
            }
        }
        Ok(())
    }
    fn store(&mut self, prefs: Preferences) -> io::Result<()> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Profil absent")))?;
        config::save(&root.join(PREFERENCES), &prefs)?;
        if prefs.development != self.prefs.development {
            self.selected = 0;
            self.page = 0;
        }
        self.prefs = prefs;
        Ok(())
    }
    fn start(&mut self, settings: &Settings) {
        let Some(root) = &self.root else { return };
        if self.working.is_some() || *settings == Settings::Offline {
            return;
        }
        let path = root.join(CACHE);
        let settings = settings.clone();
        self.error.clear();
        self.working = Some(Job::named(
            "Vérifier les versions d’HexaForge",
            move |_| check(&path, |url, max| settings.download(url, max)),
        ));
    }
    fn delay(&self, settings: &Settings, current: u64) -> Option<u64> {
        if !self.prefs.daily
            || *settings == Settings::Offline
            || self.working.is_some()
            || self.root.is_none()
        {
            return None;
        }
        let last = self.feed.checked;
        let due = if last == 0 || last > current {
            0
        } else {
            last.saturating_add(DAY)
        };
        Some(due.max(self.retry).saturating_sub(current))
    }
    pub(crate) fn poll(&mut self, ctx: &Context, settings: &Settings, message: &mut String) {
        if let Some(result) = Job::poll(&mut self.working) {
            match result {
                Ok(feed) => {
                    self.feed = feed;
                    self.selected = 0;
                    self.page = 0;
                    self.retry = 0;
                    if self.feed.status(&installed(), self.prefs.development) == Some(Status::Newer)
                        && let Some(r) = self.feed.visible(self.prefs.development).next()
                    {
                        *message = format!(
                            "HexaForge {} · {}",
                            r.tag_name,
                            tr("Nouvelle version disponible dans Aide → Mises à jour")
                        );
                    }
                }
                Err(e) => {
                    self.error = e.to_string();
                    self.retry = now().saturating_add(DAY);
                }
            }
        }
        if let Some(result) = Job::poll(&mut self.browser)
            && !matches!(result, Ok(true))
        {
            self.error = tr("Impossible d’ouvrir le navigateur.").into();
        }
        match self.delay(settings, now()) {
            Some(0) => self.start(settings),
            Some(s) => ctx.request_repaint_after(Duration::from_secs(s.min(3600))),
            None => (),
        }
        if self.working.is_some() || self.browser.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}
