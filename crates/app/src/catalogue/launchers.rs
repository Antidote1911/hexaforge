//! Per-profile launch preferences for installed models and scripts.
//! An automatic rule is valid only for the exact file explicitly approved.
use super::*;
use crate::{App, Tab, interface::tr, shortcuts, timeline::TabId};
use std::collections::VecDeque;
mod run;
#[cfg(test)]
mod tests;
mod ui;

const SETTINGS: &str = "catalogue-lancements.json";
const MAX_RULES: usize = 512;
const MAX_HOOKS: usize = 16;

#[derive(Default, Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Opening {
    #[default]
    Never,
    Show,
    Run,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Rule {
    category: String,
    hidden: bool,
    shortcut: String,
    masks: String,
    opening: Opening,
    startup: bool,
    shutdown: bool,
    sha256: String,
}
impl Rule {
    fn accepts(&self, name: &str) -> bool {
        self.opening != Opening::Never
            && self
                .masks
                .split([',', ';'])
                .map(str::trim)
                .any(|s| !s.is_empty() && crate::identify::matches_name(s, name))
    }
    fn schedules(&self) -> bool {
        self.opening != Opening::Never || self.startup || self.shutdown
    }
}

fn key(filename: &str) -> io::Result<Key> {
    let kind = if filename.to_ascii_lowercase().ends_with(".1sc") {
        Kind::Script
    } else {
        Kind::Model
    };
    let key = Key {
        kind,
        filename: filename.into(),
    };
    key.check()?;
    Ok(key)
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
struct Rules(BTreeMap<String, Rule>);
impl Rules {
    fn validate(&self) -> io::Result<()> {
        if self.0.len() > MAX_RULES {
            return Err(invalid(tr("Trop de règles de lancement")));
        }
        let mut shortcuts = BTreeSet::new();
        let mut hooks = 0;
        for (name, r) in &self.0 {
            let item = key(name)?;
            if r.category.len() > 128
                || r.category.chars().any(char::is_control)
                || r.masks.len() > 512
                || r.masks.contains(['/', '\\'])
                || r.masks.chars().any(char::is_control)
                || !shortcuts::valid(&r.shortcut)
                || r.sha256.len() != 64
                || !r.sha256.bytes().all(|b| b.is_ascii_hexdigit())
            {
                return Err(invalid(tr("Règle ou raccourci de lancement incorrect")));
            }
            if !r.shortcut.is_empty() && !shortcuts.insert(&r.shortcut) {
                return Err(invalid(tr("Raccourci déjà attribué à une autre ressource")));
            }
            if r.opening != Opening::Never
                && !r.masks.split([',', ';']).any(|s| !s.trim().is_empty())
            {
                return Err(invalid(tr(
                    "Indiquez les noms de fichiers concernés, par exemple *.bmp",
                )));
            }
            if (r.startup || r.shutdown) && item.kind != Kind::Script {
                return Err(invalid(tr(
                    "Seuls les scripts peuvent démarrer ou terminer avec l’application",
                )));
            }
            if r.schedules() {
                hooks += 1;
            }
        }
        if hooks > MAX_HOOKS {
            return Err(invalid(tr("Limite de 16 règles automatiques actives")));
        }
        Ok(())
    }

    fn load(profile: &Path) -> io::Result<Self> {
        let rules: Self = match read_file(&profile.join(SETTINGS), 1 << 20) {
            Ok(bytes) => serde_json::from_slice(&bytes)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(e),
        };
        rules.validate()?;
        Ok(rules)
    }

    fn update(
        &mut self,
        profile: &Path,
        name: &str,
        change: Option<Rule>,
        keys: &shortcuts::Keys,
    ) -> io::Result<()> {
        let mut next = self.clone();
        if let Some(rule) = change {
            if keys.assigned(&rule.shortcut) {
                return Err(invalid(tr(
                    "Raccourci déjà attribué à une commande de l’éditeur",
                )));
            }
            next.0.insert(name.into(), rule);
        } else {
            next.0.remove(name);
        }
        next.validate()?;
        config::save(&profile.join(SETTINGS), &next)?;
        *self = next;
        Ok(())
    }
}

fn checked(profile: &Path, item: &Key, sha: &str) -> io::Result<Vec<u8>> {
    item.check()?;
    let path = profile.join(item.relative());
    if !path.parent().unwrap().symlink_metadata()?.is_dir() {
        return Err(invalid(tr("Dossier d’installation incorrect")));
    }
    let bytes = read_file(&path, item.kind.limit())?;
    if digest(&bytes, Algorithm::Sha256)? != sha {
        return Err(invalid(tr(
            "Source modifiée · vérifiez le contenu puis enregistrez à nouveau la règle",
        )));
    }
    Ok(bytes)
}

struct Item {
    key: Key,
    sha: String,
    category: String,
    masks: String,
}

impl Item {
    fn preset(&self, rules: &Rules) -> Rule {
        rules
            .0
            .get(&self.key.filename)
            .cloned()
            .unwrap_or_else(|| Rule {
                category: self.category.clone(),
                masks: self.masks.clone(),
                ..Rule::default()
            })
    }
}

fn profile_only(profile: PathBuf) -> Roots {
    Roots {
        profile,
        other: vec![],
    }
}

fn scan(profile: PathBuf, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Item>> {
    let roots = profile_only(profile);
    let entries = inventory::entries(&roots)?
        .into_iter()
        .filter(|e| matches!(e.key.kind, Kind::Model | Kind::Script))
        .collect();
    let data = Contents::inspect(Source::Inventory, roots, entries, progress)?;
    Ok(data
        .rows
        .into_iter()
        .filter_map(|row| {
            let sha = row.local.sha256?;
            let info = &row.entry.releases[0].info;
            Some(Item {
                key: row.entry.key,
                sha,
                category: info.category.clone(),
                masks: info.masks.clone(),
            })
        })
        .collect())
}

struct Install {
    path: PathBuf,
    entry: Entry,
}
impl Install {
    fn prepare(path: PathBuf) -> io::Result<Self> {
        let key = key(path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default())?;
        let bytes = read_file(&path, key.kind.limit())?;
        std::str::from_utf8(&bytes).map_err(|_| invalid(tr("Source UTF-8 attendue")))?;
        let release = Release {
            info: Info {
                version: "locale".into(),
                ..Default::default()
            },
            digest: digest(&bytes, Algorithm::Sha256)?,
            payload: Payload::Attached(bytes.into()),
        };
        Ok(Self {
            path,
            entry: Entry {
                key,
                releases: vec![release],
            },
        })
    }
    fn apply(self, profile: PathBuf) -> io::Result<String> {
        let roots = profile_only(profile);
        let local = Local::inspect(&roots, &self.entry);
        store::apply(&roots, &self.entry, 0, &local, Action::Install, None)?;
        Ok(self.entry.key.filename)
    }
}

#[derive(Default)]
pub(crate) struct Manager {
    profile: PathBuf,
    rules: Rules,
    enabled: bool,
    queue: VecDeque<run::Pending>,
    running: Option<Job<run::Completion>>,
    exiting: bool,
    exit_job: Option<Job<()>>,
    log: VecDeque<String>,
    panel: ui::Panel,
}

impl Manager {
    pub(crate) fn load(&mut self, manual: bool) -> io::Result<()> {
        self.profile = config::path("")?;
        self.rules = Rules::load(&self.profile)?;
        self.enabled = !manual;
        self.restore_log();
        self.startup();
        Ok(())
    }
    fn hidden(&self) -> BTreeSet<PathBuf> {
        self.rules
            .0
            .iter()
            .filter(|(_, r)| r.hidden)
            .filter_map(|(name, _)| key(name).ok())
            .map(|k| self.profile.join(k.relative()))
            .collect()
    }
    fn record(&mut self, line: String) {
        if self.log.len() >= 64 {
            self.log.pop_back();
        }
        self.log.push_front(line);
    }
}

impl App {
    pub(crate) fn refresh_launchers(&mut self) {
        self.library.set_hidden(self.launchers.hidden());
    }
}
