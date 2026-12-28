//! Pattern file handles live exclusively inside one evaluation. Only the host
//! can provide inputs and publish a file. No model-supplied path reaches std::fs.
use super::*;
use crate::language::{EnvValue, VirtualFile, valid_virtual_name};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::collections::BTreeSet;

pub(super) const PREFIX: &str = "builtin::std::file::";
const MAX_FILE: usize = 8 << 20;
const MAX_STRING: usize = 64 << 10;

#[derive(Clone, Default)]
pub(super) struct Handles {
    next: u64,
    open: BTreeMap<u64, Handle>,
    directories: BTreeSet<String>,
}

#[derive(Clone)]
struct Handle {
    path: String,
    offset: usize,
    writable: bool,
}

impl Handles {
    pub fn directory(&self, path: &str) -> bool {
        self.directories.contains(path)
    }
    fn get(&self, id: u64, line: usize) -> Result<&Handle> {
        self.open
            .get(&id)
            .ok_or_else(|| Error::new(line, tr("Fichier virtuel inconnu ou fermé")))
    }
}

fn bounded(n: u64, max: usize, line: usize) -> Result<usize> {
    if n > max as u64 {
        return Err(Error::new(
            line,
            say!("Taille ou position limitée à {max} octets" => "Size or offset limited to {max} bytes"),
        ));
    }
    Ok(n as usize)
}

fn file(data: Vec<u8>) -> VirtualFile {
    VirtualFile {
        section: 0,
        has_origin: false,
        range: 0..data.len() as u64,
        data,
    }
}

fn content(data: &[u8]) -> EnvValue {
    match std::str::from_utf8(data) {
        Ok(s) => EnvValue::Text(s.into()),
        Err(_) => EnvValue::Bytes(data.into()),
    }
}

impl Engine<'_, '_> {
    pub(super) fn mount_resources(&mut self) -> Result<()> {
        let grants = &self.request.resources;
        if grants.files.len() + grants.responses.len() > 64 {
            return Err(Error::new(1, tr("Au plus 64 ressources par modèle")));
        }
        for (path, bytes) in &grants.files {
            self.memory.validate_path(path, 1)?;
            self.memory.reserve_copy(bytes.len() as u64, 1)?;
            self.budget.charge(1, path.len() + bytes.len() + 160)?;
            self.memory
                .output
                .files
                .insert(path.clone(), file(bytes.to_vec()));
        }
        for (url, bytes) in &grants.responses {
            if url.is_empty() || url.len() > 2048 || bytes.len() > MAX_STRING {
                return Err(Error::new(1, tr("Adresse ou réponse HTTP trop longue")));
            }
            self.budget.charge(1, url.len() + bytes.len() + 64)?;
        }
        Ok(())
    }

    fn directories(&mut self, path: &str, line: usize) -> Result<()> {
        if !valid_virtual_name(path) {
            return Err(Error::new(line, tr("Nom de dossier virtuel invalide")));
        }
        for end in path.match_indices('/').map(|(i, _)| i).chain([path.len()]) {
            let name = &path[..end];
            if self.memory.output.files.contains_key(name) {
                return Err(Error::new(line, tr("Un fichier virtuel occupe ce chemin")));
            }
            if self.memory.files.directories.insert(name.into()) {
                if self.memory.files.directories.len() > 512 {
                    return Err(Error::new(line, tr("Au plus 512 dossiers virtuels")));
                }
                self.budget.charge(line, name.len() + 64)?;
            }
        }
        Ok(())
    }

    fn open_file(&mut self, path: String, mode: u64, line: usize) -> Result<i128> {
        if !valid_virtual_name(&path) || !(1..=3).contains(&mode) {
            return Err(Error::new(
                line,
                tr("Nom virtuel ou mode d’ouverture invalide"),
            ));
        }
        if self.memory.files.open.len() >= 64 {
            return Err(Error::new(
                line,
                tr("Au plus 64 fichiers ouverts simultanément"),
            ));
        }
        let exists = self.memory.output.files.contains_key(&path);
        if mode == 3 {
            if !exists {
                self.memory.validate_path(&path, line)?;
                if let Some((parent, _)) = path.rsplit_once('/')
                    && !self.memory.files.directory(parent)
                    && !self
                        .memory
                        .output
                        .files
                        .keys()
                        .any(|key| key.strip_prefix(parent).is_some_and(|s| s.starts_with('/')))
                {
                    return Err(Error::data(
                        line,
                        tr("Créez d’abord le dossier virtuel parent"),
                    ));
                }
                self.budget.charge(line, path.len() + 160)?;
            }
            self.memory
                .output
                .files
                .insert(path.clone(), file(Vec::new()));
        } else if !exists {
            return Err(Error::data(
                line,
                say!("Fichier virtuel absent « {path} »" => "Virtual file not found “{path}”"),
            ));
        }
        self.budget.charge(line, path.len() + 96)?;
        let handles = &mut self.memory.files;
        handles.next += 1;
        handles.open.insert(
            handles.next,
            Handle {
                path,
                offset: 0,
                writable: mode != 1,
            },
        );
        Ok(handles.next.into())
    }

    pub(super) fn read_resource(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<EnvValue> {
        let line = at.line;
        match (name, args) {
            ("builtin::hex::http::get", [url]) => {
                let url = self.pattern_string(url, parent, at)?;
                let bytes = self.request.resources.responses.get(&url).ok_or_else(|| {
                    Error::new(
                        line,
                        tr("Réponse non fournie pour cette adresse · utilisez --response ou --fetch"),
                    )
                })?;
                self.memory.reserve_copy(bytes.len() as u64, line)?;
                self.budget.charge(line, bytes.len() + 32)?;
                Ok(content(bytes))
            }
            ("builtin::std::file::read", [id, len]) => {
                let id = self.value(id, parent, at)?;
                let len = bounded(self.value(len, parent, at)?, MAX_STRING, line)?;
                let handle = self.memory.files.get(id, line)?;
                let file = &self.memory.output.files[&handle.path];
                let start = handle.offset.min(file.data.len());
                let end = (start + len).min(file.data.len());
                self.budget.charge(line, end - start + 32)?;
                let data = content(&file.data[start..end]);
                self.memory.reserve_copy((end - start) as u64, line)?;
                self.memory.files.open.get_mut(&id).unwrap().offset += end - start;
                Ok(data)
            }
            _ => Err(Error::new(
                line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )),
        }
    }

    pub(super) fn file_op(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let line = at.line;
        let invalid = || {
            Error::new(
                line,
                say!("Fonction ou arguments non pris en charge « {name} »" => "Unsupported function or arguments “{name}”"),
            )
        };
        let op = &name[PREFIX.len()..];
        match (op, args) {
            ("open", [path, mode]) => {
                let path = self.pattern_string(path, parent, at)?;
                let mode = self.value(mode, parent, at)?;
                return self.open_file(path, mode, line);
            }
            ("create_directories", [path]) => {
                let path = self.pattern_string(path, parent, at)?;
                self.directories(&path, line)?;
            }
            ("close" | "flush" | "size" | "remove", [id]) => {
                let id = self.value(id, parent, at)?;
                let h = self.memory.files.get(id, line)?;
                match op {
                    "size" => return Ok(self.memory.output.files[&h.path].data.len() as i128),
                    "close" => {
                        self.memory.files.open.remove(&id);
                    }
                    "remove" => {
                        if !h.writable {
                            return Err(Error::new(line, tr("Fichier virtuel en lecture seule")));
                        }
                        let path = h.path.clone();
                        self.memory.output.files.remove(&path);
                        self.memory.files.open.retain(|_, h| h.path != path);
                    }
                    // flush only needs to validate the handle. Writes are immediate.
                    _ => (),
                }
            }
            ("seek" | "resize" | "write", [id, arg]) => {
                let id = self.value(id, parent, at)?;
                // Evaluate the argument before looking up the handle again. A user
                // function may have changed the file or closed it in the meantime.
                let (size, bytes) = if op == "write" {
                    (0, Some(self.pattern_data(arg, parent, at)?))
                } else {
                    (bounded(self.value(arg, parent, at)?, MAX_FILE, line)?, None)
                };
                let h = self.memory.files.get(id, line)?;
                if op == "seek" {
                    self.memory.files.open.get_mut(&id).unwrap().offset = size;
                    return Ok(0);
                }
                if !h.writable {
                    return Err(Error::new(line, tr("Fichier virtuel en lecture seule")));
                }
                let f = self.memory.output.files.get_mut(&h.path).unwrap();
                let start = h.offset;
                let end = if let Some(b) = &bytes {
                    if b.is_empty() {
                        return Ok(0);
                    }
                    bounded((start + b.len()) as u64, MAX_FILE, line)?
                } else {
                    size
                };
                let len = if bytes.is_some() {
                    end.max(f.data.len())
                } else {
                    end
                };
                self.budget.charge(line, len.saturating_sub(f.data.len()))?;
                f.data.resize(len, 0);
                f.has_origin = false;
                f.range = 0..len as u64;
                if let Some(data) = bytes {
                    f.data[start..end].copy_from_slice(&data);
                    self.memory.files.open.get_mut(&id).unwrap().offset = end;
                }
            }
            _ => return Err(invalid()),
        }
        Ok(0)
    }
}
