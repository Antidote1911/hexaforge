//! Portable model and script lists. Records and file contents have independent
//! conflict policies, and nothing is written while preparing a preview.
#[cfg(test)]
mod tests;
mod ui;
use super::*;
use crate::interface::say;
use crate::interface::tr;
use base64::{Engine as _, engine::general_purpose::STANDARD};

const INDEX: &str = "hexaforge.hflist";
const MAX_LIST: u64 = 32 << 20;
const MAX_PAYLOAD: u64 = 20 << 20;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Collection {
    format: u8,
    records: Vec<Record>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    key: Key,
    info: Info,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<Attached>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Attached {
    sha256: String,
    base64: String,
}

impl Attached {
    fn bytes(&self, kind: Kind) -> io::Result<Vec<u8>> {
        let bytes = STANDARD
            .decode(&self.base64)
            .map_err(|_| invalid(tr("Pièce jointe Base64 illisible")))?;
        if bytes.is_empty()
            || bytes.len() as u64 > kind.limit()
            || digest(&bytes, Algorithm::Sha256)? != self.sha256
        {
            return Err(invalid(tr(
                "Pièce jointe vide, trop volumineuse ou altérée",
            )));
        }
        Ok(bytes)
    }
}
impl Collection {
    fn decode(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() as u64 > MAX_LIST {
            return Err(invalid(tr("Liste supérieure à 32 Mio")));
        }
        let list: Self = serde_json::from_slice(bytes)?;
        if list.format != 1 || list.records.is_empty() || list.records.len() > MAX_ITEMS {
            return Err(invalid(tr(
                "Version ou nombre d’entrées de la liste incorrect",
            )));
        }
        let mut names = BTreeSet::new();
        let mut total = 0;
        for r in &list.records {
            r.key.check()?;
            if !matches!(r.key.kind, Kind::Model | Kind::Script)
                || !names.insert(r.key.filename.to_ascii_lowercase())
                || r.info.version.trim().is_empty()
                || r.info.version.len() > 100
                || r.info.permissions.len() > 32
            {
                return Err(invalid(tr(
                    "Modèle ou script de version distincte attendu dans la liste",
                )));
            }
            if let Some(file) = &r.file {
                total += file.bytes(r.key.kind)?.len() as u64;
                if total > MAX_PAYLOAD {
                    return Err(invalid(tr("Pièces jointes supérieures à 20 Mio")));
                }
            }
        }
        Ok(list)
    }

    fn encode(&self) -> io::Result<Vec<u8>> {
        let data = serde_json::to_vec_pretty(self)?;
        if data.len() as u64 > MAX_LIST {
            return Err(invalid(tr("Liste supérieure à 32 Mio")));
        }
        Ok(data)
    }

    fn export(
        data: &Contents,
        ids: &[usize],
        attach: bool,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let mut records = Vec::new();
        let mut total = 0;
        for (i, &id) in ids.iter().enumerate() {
            if !progress(i as u64, ids.len() as u64) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export interrompu"),
                ));
            }
            let row = &data.rows[id];
            let key = &row.entry.key;
            if !matches!(key.kind, Kind::Model | Kind::Script) {
                continue;
            }
            let mut info = row.entry.releases[0].info.clone();
            let file = if attach {
                let bytes = if let Some(path) = &row.local.file {
                    let bytes = read_file(path, key.kind.limit())?;
                    if let Some(installed) = &row.local.receipt.current {
                        if let Some(found) = row
                            .entry
                            .releases
                            .iter()
                            .find(|r| r.info.version == installed.version)
                        {
                            info = found.info.clone();
                        } else {
                            info.version = installed.version.clone();
                        }
                    }
                    bytes
                } else {
                    row.entry.releases[0]
                        .read(key.kind)
                        .map_err(|e| invalid(format!("{} · {e}", key.filename)))?
                };
                total += bytes.len() as u64;
                if total > MAX_PAYLOAD {
                    return Err(invalid(tr("Pièces jointes supérieures à 20 Mio")));
                }
                Some(Attached {
                    sha256: digest(&bytes, Algorithm::Sha256)?,
                    base64: STANDARD.encode(bytes),
                })
            } else {
                None
            };
            records.push(Record {
                key: key.clone(),
                info,
                file,
            });
        }
        if records.is_empty() {
            return Err(invalid(tr("Aucun modèle ou script dans le filtre actif")));
        }
        Ok(Self { format: 1, records })
    }
}

pub(super) fn catalogue(path: &Path) -> io::Result<Vec<Entry>> {
    decode(&read_file(path, MAX_LIST)?)
}

pub(super) fn decode(bytes: &[u8]) -> io::Result<Vec<Entry>> {
    let list = Collection::decode(bytes)?;
    list.records
        .into_iter()
        .map(|r| {
            let (digest, payload) = if let Some(file) = r.file {
                let bytes = file.bytes(r.key.kind)?;
                (file.sha256, Payload::Attached(bytes.into()))
            } else {
                (String::new(), Payload::Record)
            };
            Ok(Entry {
                key: r.key,
                releases: vec![Release {
                    info: r.info,
                    digest,
                    payload,
                }],
            })
        })
        .collect()
}

#[derive(Default, Clone, Copy)]
struct Policy {
    replace_records: bool,
    replace_files: bool,
    discard_files: bool,
}

fn existing(path: &Path, max: u64) -> io::Result<Option<Vec<u8>>> {
    match read_file(path, max) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
struct Write {
    path: PathBuf,
    old: Option<Vec<u8>>,
    new: Vec<u8>,
}
struct Preview {
    root: PathBuf,
    writes: Vec<Write>,
    details: Vec<String>,
    importing: bool,
}
impl Preview {
    fn export(
        data: &Contents,
        ids: &[usize],
        attach: bool,
        path: &Path,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("hflist"))
        {
            return Err(invalid(tr("Extension .hflist attendue")));
        }
        if path.symlink_metadata().is_ok() {
            return Err(invalid(tr("Choisissez un nouveau fichier de liste")));
        }
        let root = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()?;
        let document = Collection::export(data, ids, attach, progress)?;
        let details = document
            .records
            .iter()
            .map(|r| {
                format!(
                    "{} · {} · {}",
                    r.key.filename,
                    r.info.version,
                    if attach {
                        tr("fichier joint")
                    } else {
                        tr("fiche seule")
                    }
                )
            })
            .collect();
        let path = root.join(path.file_name().unwrap());
        Ok(Self {
            root,
            writes: vec![Write {
                path,
                old: None,
                new: document.encode()?,
            }],
            details,
            importing: false,
        })
    }

    fn import(
        path: &Path,
        folder: &Path,
        policy: Policy,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let root = folder.canonicalize()?;
        if !root.is_dir() {
            return Err(invalid(tr("Dossier de destination attendu")));
        }
        let index = root.join(INDEX);
        if path.canonicalize()? == index {
            return Err(invalid(tr(
                "Choisissez une liste distincte du registre de destination",
            )));
        }
        let source = Collection::decode(&read_file(path, MAX_LIST)?)?;
        let old = existing(&index, MAX_LIST)?;
        let mut registry = BTreeMap::new();
        if let Some(bytes) = &old {
            for r in Collection::decode(bytes)?.records {
                if r.file.is_some() {
                    return Err(invalid(tr(
                        "Le registre de destination contient des pièces jointes",
                    )));
                }
                registry.insert(r.key.filename.to_ascii_lowercase(), r);
            }
        }
        let mut preview = Self {
            root,
            writes: vec![],
            details: vec![],
            importing: true,
        };
        let count = source.records.len();
        let mut old_bytes = 0;
        let mut changed = false;
        for (i, mut r) in source.records.into_iter().enumerate() {
            if !progress(i as u64, count as u64) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Import interrompu"),
                ));
            }
            let name = r.key.filename.clone();
            let slug = name.to_ascii_lowercase();
            let duplicate = registry.get(&slug);
            if duplicate.is_some_and(|prev| prev.key != r.key) {
                return Err(invalid(
                    say!("Différence de casse ambiguë · {name}" => "Names differ only by case · {name}"),
                ));
            }
            let mut description = match duplicate {
                None => tr("nouvelle fiche"),
                Some(_) if policy.replace_records => tr("fiche remplacée"),
                Some(_) => tr("fiche conservée"),
            }
            .to_string();
            if let Some(file) = r.file.take() {
                if policy.discard_files {
                    description.push_str(tr(" · fichier ignoré"));
                } else {
                    let dest = preview.root.join(&name);
                    let old = existing(&dest, r.key.kind.limit())?;
                    let bytes = file.bytes(r.key.kind)?;
                    if old.as_deref() == Some(&bytes) {
                        description.push_str(tr(" · fichier identique"));
                    } else if old.is_some() && !policy.replace_files {
                        description.push_str(tr(" · fichier conservé"));
                    } else {
                        description.push_str(if old.is_some() {
                            tr(" · fichier remplacé")
                        } else {
                            tr(" · nouveau fichier")
                        });
                        old_bytes += old.as_ref().map_or(0, Vec::len) as u64;
                        if old_bytes > MAX_PAYLOAD {
                            return Err(invalid(tr("Sauvegardes supérieures à 20 Mio")));
                        }
                        preview.writes.push(Write {
                            path: dest,
                            old,
                            new: bytes,
                        });
                    }
                }
            }
            preview.details.push(format!("{name} · {description}"));
            if duplicate.is_none() || policy.replace_records {
                registry.insert(slug, r);
                changed = true;
            }
        }
        if registry.len() > MAX_ITEMS {
            return Err(invalid(tr("Plus de 4 096 fiches après import")));
        }
        if changed {
            let new = Collection {
                format: 1,
                records: registry.into_values().collect(),
            }
            .encode()?;
            preview.writes.push(Write {
                path: index,
                old,
                new,
            });
        }
        Ok(preview)
    }

    fn apply(self, open: &BTreeSet<PathBuf>) -> io::Result<String> {
        if self.root.canonicalize()? != self.root {
            return Err(invalid(tr("Dossier de destination modifié")));
        }
        for op in &self.writes {
            if open.contains(&op.path) {
                return Err(invalid(
                    say!("Fichier ouvert · {}" => "File is open · {}", op.path.display()),
                ));
            }
            op.verify()?;
        }
        let mut backup = None;
        if self.writes.iter().any(|op| op.old.is_some()) {
            let dir = tempfile::Builder::new()
                .prefix("avant-import-")
                .tempdir_in(&self.root)?;
            for op in &self.writes {
                if let Some(bytes) = &op.old {
                    store::create_file(&dir.path().join(op.path.file_name().unwrap()), bytes)?;
                }
            }
            backup = Some(dir.keep());
        }
        for (i, op) in self.writes.iter().enumerate() {
            if let Err(e) = op.write() {
                let mut errors = vec![e.to_string()];
                for previous in self.writes[..i].iter().rev() {
                    if let Err(message) = previous.undo() {
                        errors.push(message.to_string());
                    }
                }
                if let Some(path) = backup {
                    errors.push(say!("Sauvegarde · {}" => "Backup · {}", path.display()));
                }
                return Err(invalid(errors.join("\n")));
            }
        }
        let mut result = if self.importing {
            say!(
                "{} · {} écriture(s) · {}" => "{} · files written: {} · {}",
                INDEX,
                self.writes.len(),
                self.root.display()
            )
        } else {
            say!("Liste exportée · {}" => "List exported · {}", self.writes[0].path.display())
        };
        if let Some(dir) = backup {
            result.push_str(&say!(" · Sauvegarde dans {}" => " · Backup in {}", dir.display()));
        }
        Ok(result)
    }
}
impl Write {
    fn verify(&self) -> io::Result<()> {
        if existing(&self.path, MAX_LIST)? != self.old {
            return Err(invalid(say!(
                "Fichier modifié depuis l’aperçu · {}" => "File changed since the preview · {}",
                self.path.display()
            )));
        }
        Ok(())
    }
    fn write(&self) -> io::Result<()> {
        use std::io::Write;
        self.verify()?;
        if self.old.is_some() {
            config::write_atomic(&self.path, |f| f.write_all(&self.new))
        } else {
            store::create_file(&self.path, &self.new)
        }
    }
    fn undo(&self) -> io::Result<()> {
        use std::io::Write;
        if read_file(&self.path, MAX_LIST)? != self.new {
            return Err(invalid(say!(
                "Fichier modifié depuis l’import · {}" => "File changed since the import · {}",
                self.path.display()
            )));
        }
        if let Some(old) = &self.old {
            config::write_atomic(&self.path, |f| f.write_all(old))
        } else {
            fs::remove_file(&self.path)
        }
    }
}

#[derive(Default)]
pub(super) struct Exchange {
    pub open: bool,
    importing: bool,
    file: String,
    folder: String,
    policy: Policy,
    attach: bool,
    preparing: Option<Job<Preview>>,
    preview: Option<Preview>,
    applying: Option<Job<String>>,
    error: String,
    result: String,
}
