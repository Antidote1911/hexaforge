use super::{Options, Stored};
use crate::interface::say;
use crate::interface::tr;
use crate::{App, config, locations};
use eframe::egui::Context;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const LIMIT: u64 = 16 << 20;
const FORMAT: &str = "hexaforge-preferences";

macro_rules! groups {
    ($($kind:ident => ($file:literal, $label:literal)),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub(super) enum Group { $($kind),+ }
        impl Group {
            pub const ALL: &'static [Self] = &[$(Self::$kind),+];
            pub fn label(self) -> &'static str { match self { $(Self::$kind => tr($label)),+ } }
            fn file(self) -> &'static str { match self { $(Self::$kind => $file),+ } }
        }
    };
}

groups! {
    Appearance => ("appearance.json", "Apparence et éditeur"),
    Grid => ("grid.json", "Grille et mini-carte"),
    Windows => ("windows.json", "Fenêtres"),
    Workspaces => ("workspaces.json", "Espaces de travail"),
    Keys => ("shortcuts.json", "Raccourcis"),
    Toolbar => ("toolbar.json", "Barres et menus"),
    Launch => ("launch.json", "Démarrage"),
    Guide => ("guide-progress.json", "Mode simplifié"),
    Files => ("files.json", "Fichiers et récupération"),
    Directories => ("directories.json", "Dossiers et dialogues"),
    Services => ("services.json", "Services en ligne"),
    Models => ("model-library.json", "Dossier de modèles"),
    Suggestions => ("catalogue-suggestions-off.json", "Suggestions à l’ouverture"),
    Explorer => ("projects.json", "Explorateur"),
    Profiles => ("profiles.json", "Profils de fichier"),
    Formatting => ("formatting.json", "Formatage"),
    Programs => ("programs.json", "Programmes externes"),
    Encodings => ("encodings.json", "Encodages favoris"),
    Clipboard => ("clipboard.json", "Presse-papiers"),
    Transfer => ("transfer.json", "Import et export"),
}
use Group::*;

pub(crate) fn reset_files(layout_only: bool) -> Vec<&'static str> {
    if layout_only {
        return vec![Workspaces.file()];
    }
    // User documents, bookmarks, breakpoints, favorites and installed resources
    // are not application settings. Never enumerate arbitrary JSON files.
    Group::ALL
        .iter()
        .map(|g| g.file())
        .chain([
            "checksums.json",
            "character-sets.json",
            "last-folders.json",
            "previous-session.json",
            "updates.json",
            "releases-cache.json",
        ])
        .collect()
}

pub(super) type Selection = BTreeSet<Group>;
pub(super) type Values = BTreeMap<Group, Value>;

fn decode<T: Default + DeserializeOwned>(raw: Option<Value>) -> io::Result<T> {
    Ok(raw
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or_default())
}

impl Group {
    // Shared files contain personal data outside the exported preferences.
    fn extract(self, mut data: Value) -> Option<Value> {
        match self {
            Files => data.get_mut("options").map(Value::take),
            Explorer => data.get_mut("layout").map(Value::take),
            _ => {
                if let Some(fields) = data.as_object_mut() {
                    for &key in self.private() {
                        fields.remove(key);
                    }
                }
                Some(data)
            }
        }
    }

    fn private(self) -> &'static [&'static str] {
        match self {
            Profiles => &["documents", "colors"],
            Workspaces => &["geometry"],
            Encodings => &["recent"],
            _ => &[],
        }
    }

    fn checked(self, raw: Option<Value>) -> io::Result<Value> {
        let raw = match self {
            Files | Explorer => raw,
            _ => raw.and_then(|v| self.extract(v)),
        };
        let value = match self {
            Appearance => {
                let v: crate::theme::Preferences = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Grid => {
                let mut v: crate::grid::LayoutOptions = decode(raw)?;
                v.normalize();
                serde_json::to_value(v)?
            }
            Windows => {
                let v: crate::views::Preferences = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Workspaces => {
                let mut v: crate::workspace::Stored = decode(raw)?;
                v.normalize();
                serde_json::to_value(v)?
            }
            Keys => return crate::shortcuts::preferences(raw),
            Toolbar => {
                let mut v: crate::toolbar::Configuration = decode(raw)?;
                v.normalize()?;
                serde_json::to_value(v)?
            }
            Guide => serde_json::to_value(decode::<crate::learning::Progress>(raw)?)?,
            Launch => serde_json::to_value(decode::<crate::home::Options>(raw)?)?,
            Files => {
                let v: Options = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Directories => {
                let v: locations::Settings = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Services => {
                let v: crate::services::Settings = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Suggestions => serde_json::to_value(decode::<bool>(raw)?)?,
            Models => {
                let v: Option<PathBuf> = decode(raw)?;
                if v.as_ref().is_some_and(|p| !p.is_absolute() || !p.is_dir()) {
                    return Err(io::Error::other(tr("Dossier de modèles inaccessible")));
                }
                serde_json::to_value(v)?
            }
            Explorer => {
                let v: crate::projects::ExplorerLayout = decode(raw)?;
                if v.first().is_none() {
                    return Err(io::Error::other(tr(
                        "Au moins une section doit rester visible",
                    )));
                }
                serde_json::to_value(v)?
            }
            Profiles => {
                let mut v: crate::profiles::Settings = decode(raw)?;
                v.normalize()?;
                serde_json::to_value(v)?
            }
            Formatting => {
                let v: crate::formatting::Profiles = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Programs => {
                let v: crate::programs::Profiles = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Encodings => serde_json::to_value(decode::<crate::encodings::List>(raw)?)?,
            Clipboard => {
                let v: crate::clipboard::Settings = decode(raw)?;
                v.validate()?;
                serde_json::to_value(v)?
            }
            Transfer => serde_json::to_value(decode::<crate::transfer::Preferences>(raw)?)?,
        };
        Ok(match self {
            Files | Explorer => value,
            _ => self.extract(value).unwrap_or_default(),
        })
    }

    fn merge(self, mut value: Value, old: Option<&[u8]>) -> io::Result<Value> {
        match self {
            Files => {
                let mut stored: Stored = old
                    .map(serde_json::from_slice)
                    .transpose()?
                    .unwrap_or_default();
                stored.options = serde_json::from_value(value)?;
                if !stored.options.remember {
                    stored.forget_history();
                }
                return Ok(serde_json::to_value(stored)?);
            }
            Explorer => {
                let mut stored: Value = old
                    .map(serde_json::from_slice)
                    .transpose()?
                    .unwrap_or_else(|| serde_json::json!({}));
                let fields = stored
                    .as_object_mut()
                    .ok_or_else(|| io::Error::other(tr("Préférences de projet invalides")))?;
                fields.insert("layout".into(), value);
                return Ok(stored);
            }
            _ => {}
        }
        if !self.private().is_empty()
            && let Some(bytes) = old
        {
            let previous: Value = serde_json::from_slice(bytes)?;
            for &key in self.private() {
                if let Some(local) = previous.get(key) {
                    value[key] = local.clone();
                }
            }
        }
        Ok(value)
    }

    fn annotate(self, error: io::Error) -> io::Error {
        io::Error::new(error.kind(), format!("{} — {error}", self.label()))
    }
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    if !path.is_file() {
        return Err(io::Error::other(say!(
            "Fichier ordinaire requis — {}" => "Regular file required — {}",
            path.display()
        )));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > LIMIT {
        return Err(io::Error::other(tr(
            "Fichier de préférences supérieur à 16 Mio",
        )));
    }
    Ok(bytes)
}

fn current(root: &Path, group: Group) -> io::Result<Option<Vec<u8>>> {
    let path = root.join(group.file());
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_file() => read(&path).map(Some),
        Ok(_) => Err(io::Error::other(say!(
            "Fichier de configuration non ordinaire — {}" => "Configuration file is not a regular file — {}",
            path.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Archive {
    format: String,
    version: u32,
    pub groups: Values,
}
impl Archive {
    pub fn from_local(root: &Path, selection: &Selection) -> io::Result<Self> {
        let mut groups = Values::new();
        for &group in selection {
            let local = current(root, group)?
                .map(|bytes| serde_json::from_slice(&bytes))
                .transpose()?;
            let payload = group
                .checked(local.and_then(|v| group.extract(v)))
                .map_err(|e| group.annotate(e))?;
            groups.insert(group, payload);
        }
        Self::new(groups)
    }
    pub fn defaults(selection: &Selection) -> io::Result<Self> {
        Self::new(
            selection
                .iter()
                .map(|&g| Ok((g, g.checked(None)?)))
                .collect::<io::Result<_>>()?,
        )
    }
    pub fn new(groups: Values) -> io::Result<Self> {
        if groups.is_empty() {
            return Err(io::Error::other(tr("Sélectionnez au moins un groupe")));
        }
        Ok(Self {
            format: FORMAT.into(),
            version: 1,
            groups,
        })
    }
    pub fn open(path: &Path) -> io::Result<Self> {
        let data: Self = serde_json::from_slice(&read(path)?)?;
        if data.format != FORMAT || data.version != 1 {
            return Err(io::Error::other(tr(
                "Format ou version de préférences non pris en charge",
            )));
        }
        Self::new(data.groups)
    }
    pub fn export(&self, path: &Path) -> io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self)?;
        if bytes.len() as u64 > LIMIT {
            return Err(io::Error::other(tr("Export supérieur à 16 Mio")));
        }
        let parent = path
            .parent()
            .ok_or_else(|| io::Error::other(tr("Destination invalide")))?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        temp.write_all(&bytes)?;
        temp.as_file().sync_all()?;
        temp.persist_noclobber(path).map_err(|e| e.error)?;
        Ok(())
    }
    pub fn selected(&self, selection: &Selection) -> io::Result<Self> {
        Self::new(
            self.groups
                .iter()
                .filter(|(k, _)| selection.contains(k))
                .map(|(&g, v)| (g, v.clone()))
                .collect(),
        )
    }

    pub fn install(
        &self,
        root: &Path,
        mut reload: impl FnMut(&Selection) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut changes = Vec::new();
        for (&group, raw) in &self.groups {
            let old = current(root, group)?;
            let next = group
                .checked(Some(raw.clone()))
                .and_then(|v| group.merge(v, old.as_deref()))
                .map_err(|e| group.annotate(e))?;
            changes.push((group, old, next));
        }
        let selection = self.groups.keys().copied().collect();
        let mut written = 0;
        let result = (|| {
            for (group, old, next) in &changes {
                if current(root, *group)? != *old {
                    return Err(io::Error::other(say!(
                        "{} — réglages modifiés sur disque" => "{} — settings changed on disk",
                        group.label()
                    )));
                }
                config::save(&root.join(group.file()), next).map_err(|e| group.annotate(e))?;
                written += 1;
            }
            reload(&selection)
        })();
        if let Err(cause) = result {
            let mut errors = Vec::new();
            for (group, old, _) in changes[..written].iter().rev() {
                let path = root.join(group.file());
                let undo = if let Some(bytes) = old {
                    config::write_atomic(&path, |out| out.write_all(bytes))
                } else {
                    fs::remove_file(path)
                };
                if let Err(e) = undo {
                    errors.push(group.annotate(e).to_string());
                }
            }
            if written == changes.len()
                && let Err(e) = reload(&selection)
            {
                errors.push(e.to_string());
            }
            if !errors.is_empty() {
                return Err(io::Error::other(say!(
                    "{cause} · Restauration incomplète — {}" => "{cause} · Incomplete restore — {}",
                    errors.join(" · ")
                )));
            }
            return Err(cause);
        }
        Ok(())
    }
}

impl App {
    pub(super) fn reload_preferences(
        &mut self,
        ctx: &Context,
        selected: &Selection,
    ) -> io::Result<()> {
        for &group in selected {
            match group {
                Appearance => self.appearance.load(ctx)?,
                Grid => {
                    self.layout = crate::grid::LayoutOptions::load()?;
                    self.store_layout = true;
                    for tab in &mut self.tabs {
                        if tab.profile.layout.is_none() {
                            self.layout.sync(tab);
                            tab.cursor.reveal = true;
                        }
                    }
                }
                Windows => self.views.load()?,
                Workspaces => self.spaces = crate::workspace::Workspaces::load()?,
                Keys => self.keys.load()?,
                Toolbar => self.toolbar.load()?,
                Launch => self.home.load(true)?,
                Guide => self.learning.load()?,
                Files => self.files.load()?,
                Directories => locations::load()?,
                Services => self.services = crate::services::Settings::load()?,
                Models => self.library.load()?,
                Suggestions => self.catalogue.load_settings()?,
                Explorer => self.projects.load(self.files.options().remember)?,
                Profiles => self.profiles.load()?,
                Formatting => self.formatting = crate::formatting::Profiles::load()?,
                Programs => self.programs.load()?,
                Encodings => crate::encodings::invalidate(ctx),
                Clipboard => self.clipboard.reload_settings()?,
                Transfer => self.transfer.load()?,
            }
        }
        if selected.contains(&Directories) && !selected.contains(&Models) {
            self.library.refresh()?;
        }
        if selected.contains(&Workspaces) {
            self.apply_workspace();
        }
        ctx.request_repaint();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn complete_export_round_trips_into_a_new_profile_without_overwriting() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let other = root.join("other");
        let all: Selection = Group::ALL.iter().copied().collect();
        let archive = Archive::from_local(root, &all)?;
        assert_eq!(archive.groups, Archive::defaults(&all)?.groups);
        assert_eq!(archive.groups.len(), Group::ALL.len());
        let target = root.join("all.json");
        archive.export(&target)?;
        assert_eq!(
            archive.export(&target).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        Archive::open(&target)?.install(&other, |selection| {
            assert_eq!(selection, &all);
            Ok(())
        })?;
        assert_eq!(Archive::from_local(&other, &all)?.groups, archive.groups);
        Ok(())
    }

    #[test]
    fn histories_and_associations_stay_local_during_import_and_reset() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut local = Archive::defaults(&Selection::from([
            Files, Explorer, Profiles, Encodings, Workspaces,
        ]))?;
        local.install(root, |_| Ok(()))?;
        let personal = [
            (
                Files,
                "recent",
                json!([{"path":"private.bin","mapped":false}]),
            ),
            (Files, "last_model", json!("private.bt")),
            (Explorer, "favorites", json!(["private.hfp"])),
            (Profiles, "documents", json!(["private.txt"])),
            (Encodings, "recent", json!(["private"])),
            (Workspaces, "geometry", json!({"private":1})),
        ];
        for (group, field, content) in &personal {
            let path = root.join(group.file());
            let mut value: Value = config::load(&path)?;
            value[field] = content.clone();
            config::save(&path, &value)?;
        }
        let groups = local.groups.keys().copied().collect();
        let exported = Archive::from_local(root, &groups)?;
        assert!(!serde_json::to_string(&exported)?.contains("private"));
        local.groups.get_mut(&Files).unwrap()["preserve_time"] = json!(true);
        local.groups.get_mut(&Encodings).unwrap()["recent"] = json!(["foreign"]);
        local.install(root, |_| Ok(()))?;
        let options: Stored = config::load(&root.join(Files.file()))?;
        assert!(options.options.preserve_time);
        Archive::defaults(&groups)?.install(root, |_| Ok(()))?;
        for (group, field, content) in personal {
            let value: Value = config::load(&root.join(group.file()))?;
            assert_eq!(value[field], content);
        }
        Ok(())
    }

    #[test]
    fn selected_groups_are_validated_together_before_any_write() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let archive = Archive::new(Values::from([
            (Files, json!({"preserve_time":true})),
            (Clipboard, json!({"source_mib":0})),
        ]))?;
        assert!(archive.install(root, |_| panic!()).is_err());
        assert!(!root.join(Files.file()).exists());
        assert!(archive.selected(&Selection::new()).is_err());
        let files = Selection::from([Files]);
        archive.selected(&files)?.install(root, |_| Ok(()))?;
        assert!(
            config::load::<Stored>(&root.join(Files.file()))?
                .options
                .preserve_time
        );
        Archive::defaults(&files)?.install(root, |_| Ok(()))?;
        assert!(
            !config::load::<Stored>(&root.join(Files.file()))?
                .options
                .preserve_time
        );
        assert!(!root.join(Clipboard.file()).exists());
        Ok(())
    }

    #[test]
    fn failed_reload_restores_exact_contents_and_removes_new_files() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let old = br#"{ "options": {"preserve_time":true} }"#;
        fs::write(root.join(Files.file()), old)?;
        let mut calls = 0;
        let result = Archive::defaults(&Selection::from([Clipboard, Files]))?.install(root, |_| {
            calls += 1;
            if calls == 1 {
                assert!(root.join(Clipboard.file()).is_file());
                return Err(io::Error::other("test"));
            }
            assert_eq!(fs::read(root.join(Files.file()))?, old);
            assert!(!root.join(Clipboard.file()).exists());
            Ok(())
        });
        assert_eq!(result.unwrap_err().to_string(), "test");
        assert_eq!(calls, 2);
        Ok(())
    }

    #[test]
    fn reject_invalid_archives_and_oversized_input() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("preferences.json");
        for bad in [
            json!({"format":FORMAT,"version":2,"groups":{"clipboard":{}}}),
            json!({"format":"other","version":1,"groups":{"clipboard":{}}}),
            json!({"format":FORMAT,"version":1,"groups":{}}),
            json!({"format":FORMAT,"version":1,"groups":{"unknown":{}}}),
        ] {
            config::save(&path, &bad)?;
            assert!(Archive::open(&path).is_err());
        }
        fs::File::create(path.clone())?.set_len(LIMIT + 1)?;
        assert!(Archive::open(&path).is_err());
        Ok(())
    }
}
