use crate::interface::tr;
use crate::{Tab, analysis::SavedAnalysis, text_view::SavedView, timeline::TabId};
use hexaforge_core::records::ImportOptions;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::File,
    io::{self, Read, Write},
    ops::Range,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) const MAX_JSON: u64 = 16 << 20;
pub const MAX_MEMBERS: usize = 8192;
pub const MAX_FOLDERS: usize = 64;
pub const MAX_OPEN: usize = 128;
pub type Version = Arc<Vec<u8>>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct View {
    offset: u64,
    anchor: Option<u64>,
    ascii: bool,
    insert: bool,
    locked: bool,
    base: u64,
    big: bool,
    alias: String,
    pins: [Option<u64>; 2],
    text: SavedView,
    structure: Option<(String, Option<Range<u64>>)>,
    analysis: Option<SavedAnalysis>,
}
impl View {
    pub(super) fn positioned(offset: u64, anchor: Option<u64>, locked: bool) -> Self {
        Self {
            offset,
            anchor,
            locked,
            ..Self::capture(&Tab::default())
        }
    }
    pub(super) fn migrated(base: u64) -> Self {
        Self {
            base,
            ..Self::positioned(0, None, false)
        }
    }
    pub(super) fn position(&self) -> (u64, Option<u64>, bool) {
        (self.offset, self.anchor, self.locked)
    }

    pub fn capture(t: &Tab) -> Self {
        Self {
            offset: t.cursor.pos,
            anchor: t.cursor.anchor,
            ascii: t.cursor.ascii,
            insert: t.cursor.insert,
            locked: t.doc.locked(),
            base: t.base.0,
            big: t.big,
            alias: t.alias.clone(),
            pins: t.doc.pins(),
            text: t.text.state(),
            structure: t.structure.state(),
            analysis: t.analysis.state(),
        }
    }
    pub fn apply(&self, t: &mut Tab) {
        let len = t.doc.len();
        t.doc.set_locked(t.doc.locked() || self.locked);
        t.cursor.go(self.offset, false, len);
        t.cursor.anchor = self.anchor.map(|p| p.min(len));
        t.cursor.ascii = self.ascii;
        t.cursor.insert = self.insert && t.doc.capabilities().can_insert();
        t.base.0 = self.base;
        t.big = self.big;
        t.alias.clone_from(&self.alias);
        t.doc.clear_pins();
        for (i, pin) in self.pins.into_iter().enumerate() {
            if let Some(pos) = pin.filter(|&p| p < len) {
                let _ = t.doc.pin(i == 1, pos);
            }
        }
        t.text.restore(&self.text, t.doc.snapshot().has_gaps());
        if let Some((name, scope)) = &self.structure {
            t.structure.restore(name, scope.clone(), len);
        }
        if let Some(a) = &self.analysis {
            t.analysis.restore(a, &t.doc);
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Member {
    pub path: PathBuf,
    pub mapped: Option<ImportOptions>,
    pub group: String,
    pub open: bool,
    pub view: Option<View>,
    #[serde(skip)]
    pub id: Option<TabId>,
    #[serde(skip)]
    pub issue: Option<String>,
}
impl Member {
    pub fn new(path: PathBuf, mapped: Option<ImportOptions>) -> Self {
        Self {
            path,
            mapped,
            group: String::new(),
            open: false,
            view: None,
            id: None,
            issue: None,
        }
    }
    pub fn observe(&mut self, tab: &Tab) -> bool {
        let view = View::capture(tab);
        self.id = Some(tab.id);
        self.issue = None;
        if self.open && self.view.as_ref() == Some(&view) {
            return false;
        }
        self.open = true;
        self.view = Some(view);
        true
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    pub mask: String,
    pub recursive: bool,
}
impl Folder {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            mask: "*".into(),
            recursive: false,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Detached {
    pub name: String,
    pub mapped: Option<ImportOptions>,
    pub group: String,
    pub view: Option<View>,
    pub peer: Option<(usize, bool)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Manifest {
    schema: u32,
    pub relative: bool,
    #[serde(default = "enabled")]
    pub auto_save: bool,
    #[serde(default = "enabled")]
    pub workspace: bool,
    pub members: Vec<Member>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) detached: Vec<Detached>,
    pub active: Option<usize>,
    pub model: Option<(usize, usize)>,
    pub groups: Vec<String>,
    pub folders: Vec<Folder>,
}
fn enabled() -> bool {
    true
}
impl Default for Manifest {
    fn default() -> Self {
        Self {
            schema: 1,
            relative: true,
            auto_save: true,
            workspace: true,
            members: vec![],
            detached: vec![],
            active: None,
            model: None,
            groups: vec![],
            folders: vec![],
        }
    }
}
impl Manifest {
    pub(super) fn remap_links(&mut self, index: impl Fn(usize) -> Option<usize>) {
        self.active = self.active.and_then(&index);
        self.model = self.model.and_then(|(a, b)| Some((index(a)?, index(b)?)));
        for detached in &mut self.detached {
            detached.peer = detached.peer.and_then(|(i, role)| Some((index(i)?, role)));
        }
    }

    // Move to the indicated side of the destination row and adopt its virtual group.
    pub(super) fn move_member(&mut self, from: usize, target: usize, after: bool) -> bool {
        if from == target || from >= self.members.len() || target >= self.members.len() {
            return false;
        }
        let to = target + usize::from(after) - usize::from(from < target);
        let group = self.members[target].group.clone();
        if from == to && self.members[from].group == group {
            return false;
        }
        let mut item = self.members.remove(from);
        item.group = group;
        self.members.insert(to, item);
        self.remap_links(|i| {
            Some(if i == from {
                to
            } else if from < i && i <= to {
                i - 1
            } else if to <= i && i < from {
                i + 1
            } else {
                i
            })
        });
        true
    }
    pub fn remove(&mut self, index: usize) {
        self.members.remove(index);
        let shift = |i: usize| (i != index).then(|| if i > index { i - 1 } else { i });
        self.remap_links(shift);
    }
    pub fn find(&self, path: &Path, mapped: Option<ImportOptions>) -> Option<usize> {
        self.members
            .iter()
            .position(|m| m.path == path && m.mapped == mapped)
    }
    pub fn add(&mut self, path: PathBuf, mapped: Option<ImportOptions>) -> io::Result<usize> {
        if let Some(i) = self.find(&path, mapped) {
            return Ok(i);
        }
        if self.members.len() >= MAX_MEMBERS {
            return Err(io::Error::other(tr("Limite de 8 192 sources par projet")));
        }
        self.members.push(Member::new(path, mapped));
        Ok(self.members.len() - 1)
    }
    fn paths(&mut self) -> impl Iterator<Item = &mut PathBuf> {
        self.members
            .iter_mut()
            .map(|m| &mut m.path)
            .chain(self.folders.iter_mut().map(|d| &mut d.path))
    }
    pub(super) fn validate(&self) -> io::Result<()> {
        if self.schema != 1 {
            return Err(io::Error::other(tr("Version de projet inconnue")));
        }
        if self.members.len() > MAX_MEMBERS
            || self.detached.len() > MAX_MEMBERS
            || self.folders.len() > MAX_FOLDERS
            || self.groups.len() > 512
        {
            return Err(io::Error::other(tr("Trop d’éléments dans le projet")));
        }
        let valid = |i| i < self.members.len();
        if self.active.is_some_and(|i| !valid(i))
            || self
                .model
                .is_some_and(|(a, b)| a == b || !valid(a) || !valid(b))
        {
            return Err(io::Error::other(tr("Référence de source invalide")));
        }
        if self.detached.iter().any(|a| {
            a.view.is_none()
                || a.name.is_empty()
                || a.name.len() > 4096
                || a.name.contains(['/', '\\'])
                || a.peer.is_some_and(|(i, _)| !valid(i))
                || (!a.group.is_empty() && !self.groups.contains(&a.group))
        }) {
            return Err(io::Error::other(tr("Analyse détachée invalide")));
        }
        let mut keys = HashSet::new();
        if self.members.iter().any(|m| {
            !keys.insert((&m.path, m.mapped))
                || (!m.group.is_empty() && !self.groups.contains(&m.group))
        }) {
            return Err(io::Error::other(tr("Source en double ou groupe absent")));
        }
        if self.groups.iter().collect::<HashSet<_>>().len() != self.groups.len()
            || self.folders.iter().any(|d| d.mask.len() > 512)
            || self
                .groups
                .iter()
                .any(|g| g.trim().is_empty() || g.len() > 512)
        {
            return Err(io::Error::other(tr("Groupe ou filtre invalide")));
        }
        Ok(())
    }
}
pub(super) fn read_bytes(path: &Path) -> io::Result<Vec<u8>> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other(tr(
            "Un fichier de projet ordinaire est attendu",
        )));
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_JSON + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_JSON {
        return Err(io::Error::other(tr("Projet supérieur à 16 Mio")));
    }
    Ok(bytes)
}
pub fn read(path: &Path) -> io::Result<(Manifest, Version)> {
    let bytes = read_bytes(path)?;
    let mut data: Manifest = if super::exchange::foreign(path) {
        super::exchange::parse(path, &bytes)?
    } else {
        serde_json::from_slice(&bytes)?
    };
    data.validate()?;
    let root = path
        .parent()
        .ok_or_else(|| io::Error::other(tr("Dossier du projet manquant")))?;
    for p in data.paths() {
        if p.as_os_str().is_empty() {
            return Err(io::Error::other(tr("Chemin de source vide")));
        }
        let full = root.join(&*p);
        *p = full.canonicalize().unwrap_or(full);
    }
    data.validate()?;
    Ok((data, Arc::new(bytes)))
}

pub fn write(path: &Path, mut data: Manifest, previous: Option<&Version>) -> io::Result<Version> {
    if super::exchange::foreign(path) || super::legacy::matches(path) {
        return Err(io::Error::other(tr(
            "Choisissez un nom de projet HexaForge",
        )));
    }

    data.validate()?;
    let root = path
        .parent()
        .ok_or_else(|| io::Error::other(tr("Dossier du projet manquant")))?;
    if data.relative {
        for p in data.paths() {
            if let Ok(local) = p.strip_prefix(root) {
                *p = if local.as_os_str().is_empty() {
                    ".".into()
                } else {
                    local.to_owned()
                };
            }
        }
    }
    let mut bytes = serde_json::to_vec_pretty(&data)?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_JSON {
        return Err(io::Error::other(tr("Projet supérieur à 16 Mio")));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(root)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    if let Some(previous) = previous {
        if path.symlink_metadata()?.file_type().is_symlink() || read_bytes(path)? != **previous {
            return Err(io::Error::other(tr(
                "Le projet a changé sur disque. Enregistrez une copie sous un autre nom.",
            )));
        }
        tmp.persist(path).map_err(|e| e.error)?;
    } else {
        tmp.persist_noclobber(path).map_err(|e| e.error)?;
    }
    Ok(Arc::new(bytes))
}

pub fn is_project(path: &Path) -> bool {
    super::legacy::matches(path)
        || super::exchange::foreign(path)
        || path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("hfproj"))
}
