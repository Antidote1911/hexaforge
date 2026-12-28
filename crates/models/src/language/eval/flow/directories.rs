//! A template can inspect the names granted for this run. No host paths,
//! descriptors, file contents or mutations cross this boundary.
use super::*;
use crate::language::{
    EntryKind::{self, Directory as Folder, File},
    string::Units,
    valid_virtual_name,
};
use hexaforge_core::language::tr;
use hexaforge_core::say;

const MAX_ENTRIES: usize = 1024;

#[derive(Default)]
pub(in super::super) struct Directory {
    entries: BTreeMap<String, EntryKind>,
    current: String,
    temp: Option<String>,
    next: u64,
    document: Option<String>,
}

impl Directory {
    fn path(&self, user: &str) -> Option<String> {
        if user.is_empty() || user.len() > 1024 {
            return None;
        }
        let normalized = user.replace('\\', "/");
        let mut path = if normalized.starts_with('/') {
            String::new()
        } else {
            self.current.clone()
        };
        for part in normalized.split('/') {
            match part {
                "" | "." => (),
                ".." => {
                    let i = path.rfind('/')?;
                    path.truncate(i);
                }
                _ => {
                    path.push('/');
                    path.push_str(part);
                }
            }
        }
        (path.is_empty() || valid_virtual_name(&path[1..])).then_some(path)
    }

    fn folder(&self, path: &str) -> bool {
        path.is_empty() || self.entries.get(path) == Some(&Folder)
    }

    fn create(&mut self, path: &str) -> bool {
        let mut new = Vec::new();
        for end in path
            .match_indices('/')
            .skip(1)
            .map(|p| p.0)
            .chain([path.len()])
        {
            let item = &path[..end];
            if self.folder(item) {
                continue;
            }
            if self.entries.contains_key(item) || self.entries.len() + new.len() >= MAX_ENTRIES {
                return false;
            }
            new.push(item);
        }
        for item in new {
            self.entries.insert(item.into(), Folder);
        }
        true
    }

    fn temporary(&mut self, file: bool, line: usize) -> Result<String> {
        if self.temp.is_none() {
            let path = (0..=MAX_ENTRIES)
                .map(|i| format!("/temp-{i}"))
                .find(|key| !self.entries.contains_key(key))
                .filter(|key| self.create(key))
                .ok_or_else(|| Error::new(line, tr("Répertoire virtuel saturé")))?;
            self.temp = Some(path);
        }
        let dir = self.temp.as_deref().unwrap();
        if !file {
            return Ok(format!("{dir}/"));
        }
        loop {
            self.next += 1;
            let name = format!("{dir}/fichier-{}.tmp", self.next);
            if !self.entries.contains_key(&name) {
                return Ok(name);
            }
        }
    }

    fn change(&mut self, operation: &str, path: String, dest: Option<String>) -> i128 {
        match operation {
            "DirectoryExists" => self.folder(&path).into(),
            "FileExists" => (self.entries.get(&path) == Some(&File)).into(),
            "MakeDir" => self.create(&path).into(),
            "SetWorkingDirectory" | "SetWorkingDirectoryW" if self.folder(&path) => {
                self.current = path;
                0
            }
            "DeleteFile" | "RenameFile"
                if self.entries.get(&path) == Some(&File)
                    && self.document.as_ref() != Some(&path) =>
            {
                if operation == "RenameFile" {
                    let Some(dest) = dest else {
                        return -1;
                    };
                    let Some((parent, _)) = dest.rsplit_once('/') else {
                        return -1;
                    };
                    if !self.folder(parent) || self.entries.contains_key(&dest) {
                        return -1;
                    }
                    self.entries.insert(dest, File);
                }
                self.entries.remove(&path);
                0
            }
            _ => -1,
        }
    }
}

#[derive(Default)]
struct Names {
    files: Vec<Units>,
    folders: Vec<Units>,
}

#[derive(Clone)]
pub(super) struct Listing {
    names: Arc<Names>,
    slot: usize,
}

impl Listing {
    pub(super) fn count(&self, member: &str) -> Option<i128> {
        match member {
            "filecount" => Some(self.names.files.len() as i128),
            "dircount" => Some(self.names.folders.len() as i128),
            _ => None,
        }
    }
    pub(super) fn entry(&self, member: &str) -> Option<&Units> {
        let (prefix, rest) = member.split_once('[')?;
        let (i, attr) = rest.split_once("].")?;
        let i = i.parse::<usize>().ok()?;
        match (prefix, attr) {
            ("file", "filename") => self.names.files.get(i),
            ("dir", "dirname") => self.names.folders.get(i),
            _ => None,
        }
    }
}

fn wildcard(filter: &str, line: usize) -> Result<regex::Regex> {
    if filter.len() > 1024 {
        return Err(Error::new(line, tr("Filtre de noms trop long")));
    }
    let alternatives = filter
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| regex::escape(s).replace(r"\*", ".*").replace(r"\?", "."))
        .collect::<Vec<_>>();
    let pattern = if alternatives.is_empty() {
        ".*".into()
    } else {
        alternatives.join("|")
    };
    regex::RegexBuilder::new(&format!(r"\A(?:{pattern})\z"))
        .size_limit(1 << 20)
        .build()
        .map_err(|_| Error::new(line, tr("Filtre de noms trop complexe")))
}

impl Engine<'_, '_> {
    fn ensure_directory(&mut self, at: Place) -> Result<()> {
        if self.directory.is_some() {
            return Ok(());
        }
        let mut data = Directory::default();
        let host = &self.request.editor;
        if let Some(entries) = &self.request.resources.listing {
            if entries.len() > MAX_ENTRIES {
                return Err(Error::new(at.line, tr("Liste limitée à 1 024 noms")));
            }
            for (name, &kind) in entries {
                if name.contains('/') || !valid_virtual_name(name) {
                    return Err(Error::new(at.line, tr("Nom de fichier virtuel invalide")));
                }
                self.budget.charge(at.line, 128 + name.len())?;
                data.entries.insert(format!("/{name}"), kind);
            }
        } else if matches!(host.information.get("provider_type"), Some(EnvValue::Text(s)) if s=="file")
            && let Some(base) = host.document.rsplit(['/', '\\']).next()
            && valid_virtual_name(base)
        {
            let key = format!("/{base}");
            data.entries.insert(key.clone(), File);
            data.document = Some(key);
        }
        self.directory = Some(Box::new(data));
        Ok(())
    }

    pub(super) fn directory_text(&mut self, name: &str, at: Place) -> Result<Units> {
        self.ensure_directory(at)?;
        let dir = self.directory.as_mut().unwrap();
        let value = match name {
            "GetTempDirectory" | "GetTempFileName" => {
                dir.temporary(name == "GetTempFileName", at.line)?
            }
            _ => format!("{}/", dir.current),
        };
        Ok(Units::from_str(&value, name.ends_with('W')))
    }

    pub(super) fn directory_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        if self.protected_scopes > 0 && !matches!(name, "DirectoryExists" | "FileExists") {
            return Err(Error::new(
                at.line,
                tr("Dossier protégé pendant une lecture différée"),
            ));
        }
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let [source, rest @ ..] = args else {
            return Err(bad());
        };
        let src = self.string_value(source, parent, at)?.string();
        let dst = match rest {
            [] if name != "RenameFile" => None,
            [target] if name == "RenameFile" => {
                Some(self.string_value(target, parent, at)?.string())
            }
            _ => return Err(bad()),
        };
        self.ensure_directory(at)?;
        self.budget.charge(
            at.line,
            src.len() + dst.as_ref().map_or(0, String::len) + 64,
        )?;
        let dir = self.directory.as_mut().unwrap();
        let Some(path) = dir.path(&src) else {
            return Ok(
                if matches!(name, "FileExists" | "DirectoryExists" | "MakeDir") {
                    0
                } else {
                    -1
                },
            );
        };
        let dest = dst.and_then(|s| dir.path(&s));
        Ok(dir.change(name, path, dest))
    }

    fn find_files(&mut self, expr: &Value, parent: &str, at: Place) -> Result<Arc<Names>> {
        let bad = || {
            Error::new(
                at.line,
                tr("FindFiles(dossier, filtre) attendu pour TFileList"),
            )
        };
        let Value::Call(name, args) = expr else {
            return Err(bad());
        };
        let [path, filter] = args.as_slice() else {
            return Err(bad());
        };
        if name != "FindFiles" {
            return Err(bad());
        }
        let path = self.string_value(path, parent, at)?.string();
        let filter = self.string_value(filter, parent, at)?.string();
        self.ensure_directory(at)?;
        let dir = self.directory.as_ref().unwrap();
        let mut results = Names::default();
        let Some(path) = dir.path(&path).filter(|p| dir.folder(p)) else {
            return Ok(Arc::new(results));
        };
        self.budget
            .charge(at.line, 1024 + 64 * filter.len() + dir.entries.len() * 32)?;
        let matcher = wildcard(&filter, at.line)?;
        for (key, kind) in &dir.entries {
            let Some((base, leaf)) = key.rsplit_once('/') else {
                continue;
            };
            if base != path {
                continue;
            }
            let out = match kind {
                File if matcher.is_match(leaf) => &mut results.files,
                File => continue,
                Folder => &mut results.folders,
            };
            self.budget.charge(at.line, 48 + leaf.len() * 2)?;
            out.push(Units::from_str(leaf, false));
        }
        Ok(Arc::new(results))
    }

    pub(super) fn list_member<'n>(&self, name: &'n str) -> Option<(&Listing, &'n str)> {
        let (root, member) = name.split_once('.')?;
        let scope = self.visible_scope(root)?;
        Some((self.locals[scope].listings.get(root)?, member))
    }

    pub(super) fn declare_listing(
        &mut self,
        name: &str,
        init: Option<&Value>,
        fixed: bool,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let names = match init {
            Some(expr) => self.find_files(expr, parent, at)?,
            None => Arc::default(),
        };
        let slot = self.record_local("TFileList", name, 0, fixed, at.line, parent)?;
        self.recorded[slot].text = Some(names.label());
        self.locals
            .last_mut()
            .unwrap()
            .listings
            .insert(name.into(), Listing { names, slot });
        Ok(())
    }

    pub(super) fn assign_listing(
        &mut self,
        name: &str,
        expr: &Value,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let i = self.visible_scope(name).unwrap();
        let slot = self.locals[i].listings[name].slot;
        if i < self.protected_scopes || self.recorded[slot].fixed {
            return Err(Error::new(at.line, tr("Liste de fichiers protégée")));
        }
        let names = self.find_files(expr, parent, at)?;
        self.recorded[slot].text = Some(names.label());
        self.locals[i].listings.get_mut(name).unwrap().names = names;
        Ok(())
    }
}

impl Names {
    fn label(&self) -> String {
        say!(
            "{} fichier(s) · {} dossier(s)" => "Files: {} · Folders: {}",
            self.files.len(),
            self.folders.len()
        )
    }
}
