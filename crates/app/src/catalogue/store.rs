use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::io::Write;

#[derive(Clone, Debug)]
pub(super) struct Roots {
    pub profile: PathBuf,
    pub other: Vec<(PathBuf, bool)>,
}
impl Roots {
    pub fn current() -> io::Result<Self> {
        let mut other: Vec<_> = crate::locations::resources()
            .into_iter()
            .map(|p| (p, false))
            .collect();
        let profile = config::path("")?;
        if let Ok(Some(folder)) =
            config::load::<Option<PathBuf>>(&profile.join("model-library.json"))
            && folder != profile.join("models")
            && !other.iter().any(|(path, _)| path == &folder)
        {
            other.push((folder, false));
        }
        #[cfg(unix)]
        other.extend(
            ["/usr/local/share/hexaforge", "/usr/share/hexaforge"]
                .map(|p| (PathBuf::from(p), true)),
        );
        #[cfg(windows)]
        if let Some(dir) = std::env::var_os("ProgramData") {
            other.push((PathBuf::from(dir).join("HexaForge"), true));
        }
        Ok(Self { profile, other })
    }

    pub fn folder(&self, key: &Key, create: bool) -> io::Result<PathBuf> {
        let mut dir = self.profile.clone();
        for part in ["catalogue", key.kind.folder(), &key.filename] {
            dir.push(part);
            check_dir(&dir, create)?;
        }
        Ok(dir)
    }

    fn lookup(&self, key: &Key) -> Option<(PathBuf, bool)> {
        for (root, system) in &self.other {
            if !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                continue;
            }
            for path in [root.join(key.relative()), root.join(&key.filename)] {
                if !path.parent()?.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                    continue;
                }
                if path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                    return Some((path, *system));
                }
            }
        }
        None
    }
}

fn check_dir(dir: &Path, create: bool) -> io::Result<()> {
    match dir.symlink_metadata() {
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(invalid(say!(
            "Dossier ordinaire requis · {}" => "Expected a regular folder · {}",
            dir.display()
        ))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if create {
                fs::create_dir(dir)
            } else {
                Ok(())
            }
        }
        Err(e) => Err(e),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub current: Option<Stamp>,
    pub previous: Option<Stamp>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stamp {
    pub version: String,
    pub hash: String,
    // hash identifies the exact recoverable copy. base is the pristine
    // package when the copy also contains the user's edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Status {
    Available,
    Installed,
    Update,
    Modified,
    Local,
    External,
    System,
    Removed,
    Error,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Available => "Disponible",
            Self::Installed => "Installé",
            Self::Update => "Mise à jour",
            Self::Modified => "Modifié",
            Self::Local => "Hors catalogue",
            Self::External => "Dossier externe",
            Self::System => "Géré par le système",
            Self::Removed => "Désinstallé",
            Self::Error => "Erreur",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Local {
    pub status: Status,
    pub receipt: Receipt,
    pub file: Option<PathBuf>,
    pub sha256: Option<String>,
    pub detail: String,
}

impl Local {
    pub fn inspect(roots: &Roots, entry: &Entry) -> Self {
        Self::scan(roots, entry).unwrap_or_else(|e| Self {
            status: Status::Error,
            receipt: Receipt::default(),
            file: None,
            sha256: None,
            detail: e.to_string(),
        })
    }
    fn scan(roots: &Roots, entry: &Entry) -> io::Result<Self> {
        let key = &entry.key;
        key.check()?;
        let path = roots.profile.join(key.relative());
        check_dir(path.parent().unwrap(), false)?;
        let dir = roots.folder(key, false)?;
        let receipt_path = dir.join("receipt.json");
        let receipt: Receipt = match read_file(&receipt_path, 16384) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Receipt::default(),
            Err(e) => return Err(e),
        };
        let mut local = Self {
            status: Status::Available,
            receipt,
            file: None,
            sha256: None,
            detail: String::new(),
        };
        match read_file(&path, key.kind.limit()) {
            Ok(bytes) => {
                let sha = digest(&bytes, Algorithm::Sha256)?;
                local.file = Some(path);
                local.sha256 = Some(sha.clone());
                if let Some(stamp) = &local.receipt.current {
                    local.status = if sha != *stamp.base.as_ref().unwrap_or(&stamp.hash) {
                        Status::Modified
                    } else if matches_release(&entry.releases[0], &bytes, &sha)? {
                        Status::Installed
                    } else if older(&stamp.version, &entry.releases[0].info.version) {
                        Status::Update
                    } else {
                        Status::Installed
                    };
                    local.detail = say!("Version locale {}" => "Local version {}", stamp.version);
                } else {
                    local.status = Status::Local;
                    let old = if entry.releases[0].digest.len() == 40 {
                        digest(&bytes, Algorithm::Sha1)?
                    } else {
                        sha
                    };
                    local.detail = match entry.releases.iter().find(|r| r.digest == old) {
                        Some(r) => say!(
                            "Version {} · fichier non géré, conservé en place" => "Version {} · unmanaged file, left in place",
                            r.info.version
                        ),
                        None => tr("Fichier non géré, conservé en place").into(),
                    };
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if local.receipt.current.is_some() {
                    local.status = Status::Modified;
                    local.detail = tr("Fichier installé introuvable").into();
                } else if let Some((path, system)) = roots.lookup(key) {
                    let bytes = read_file(&path, key.kind.limit())?;
                    local.sha256 = Some(digest(&bytes, Algorithm::Sha256)?);
                    local.file = Some(path);
                    local.status = if system {
                        Status::System
                    } else {
                        Status::External
                    };
                } else if local.receipt.previous.is_some() {
                    local.status = Status::Removed;
                }
            }
            Err(e) => return Err(e),
        }
        Ok(local)
    }
    pub fn allows(&self, action: Action, release: &Release) -> bool {
        match action {
            Action::Install => {
                matches!(self.status, Status::Available | Status::Removed) && release.available()
            }
            Action::Update => self.status == Status::Update && release.available(),
            Action::Merge | Action::Replace => {
                self.file.is_some()
                    && self.receipt.current.is_some()
                    && matches!(
                        self.status,
                        Status::Installed | Status::Update | Status::Modified
                    )
                    && release.available()
            }
            Action::Remove => matches!(self.status, Status::Installed | Status::Update),
            Action::Restore => {
                matches!(
                    self.status,
                    Status::Installed | Status::Update | Status::Removed | Status::Modified
                ) && self.receipt.previous.is_some()
                    && (self.file.is_some() || self.status == Status::Removed)
            }
        }
    }
}

fn matches_release(release: &Release, bytes: &[u8], sha: &str) -> io::Result<bool> {
    Ok(if release.digest.len() == 40 {
        digest(bytes, Algorithm::Sha1)? == release.digest
    } else {
        sha == release.digest
    })
}
fn older(current: &str, candidate: &str) -> bool {
    fn parts(version: &str) -> Option<Vec<u64>> {
        version
            .trim_start_matches('v')
            .split('.')
            .map(|n| n.parse().ok())
            .collect()
    }
    match (parts(current), parts(candidate)) {
        (Some(a), Some(b)) => a < b,
        _ => false,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Action {
    Install,
    Update,
    Replace,
    Merge,
    Remove,
    Restore,
}
impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Install => "Installer",
            Self::Update => "Mettre à jour",
            Self::Merge => "Appliquer la fusion",
            Self::Replace => "Remplacer par la version du dépôt",
            Self::Remove => "Désinstaller",
            Self::Restore => tr("Restaurer"),
        }
    }
}

pub(super) fn create_file(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(data)?;
    tmp.as_file().sync_all()?;
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}
pub(super) fn pristine(dir: &Path, stamp: &Stamp, limit: u64) -> io::Result<Vec<u8>> {
    if stamp.hash.len() != 64 || !stamp.hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid(tr("Empreinte de sauvegarde incorrecte")));
    }
    let bytes = read_file(&dir.join(&stamp.hash), limit)?;
    if digest(&bytes, Algorithm::Sha256)? != stamp.hash {
        return Err(invalid(tr("La sauvegarde a changé")));
    }
    Ok(bytes)
}
fn cache(dir: &Path, stamp: &Stamp, bytes: &[u8], limit: u64) -> io::Result<()> {
    match create_file(&dir.join(&stamp.hash), bytes) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            pristine(dir, stamp, limit).map(|_| ())
        }
        Err(e) => Err(e),
    }
}

/// Exclusive use of a resource folder for the duration of one operation.
pub(super) struct Lock(pub(super) fs::File);
impl Lock {
    pub(super) fn acquire(path: &Path) -> io::Result<Self> {
        if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(invalid(tr("Verrou de ressource invalide")));
        }
        let file = fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        file.try_lock()
            .map_err(|_| invalid(tr("Installation déjà en cours pour cette ressource")))?;
        Ok(Self(file))
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        // A concurrently forked process may still hold a duplicate descriptor
        // until exec, so closing this one is not enough to release the lock.
        let _ = self.0.unlock();
    }
}

pub(super) fn apply(
    roots: &Roots,
    entry: &Entry,
    index: usize,
    expected: &Local,
    action: Action,
    merged: Option<&str>,
) -> io::Result<()> {
    let key = &entry.key;
    key.check()?;
    let release = entry
        .releases
        .get(index)
        .ok_or_else(|| invalid(tr("Version inconnue")))?;
    if !expected.allows(action, release) || (action == Action::Update && index != 0) {
        return Err(invalid(tr("Opération indisponible pour cette ressource")));
    }
    if &Local::scan(roots, entry)? != expected {
        return Err(invalid(tr("État local modifié, actualisez la liste")));
    }
    let path = roots.profile.join(key.relative());
    // Validate the source before creating any installation files.
    let mut replacement = match action {
        Action::Install | Action::Update | Action::Replace | Action::Merge => {
            let bytes = release.read(key.kind)?;
            let stamp = Stamp {
                version: release.info.version.clone(),
                hash: digest(&bytes, Algorithm::Sha256)?,
                base: None,
            };
            Some((stamp, bytes))
        }
        Action::Restore => {
            let stamp = expected.receipt.previous.clone().unwrap();
            let bytes = pristine(&roots.folder(key, false)?, &stamp, key.kind.limit())?;
            Some((stamp, bytes))
        }
        Action::Remove => None,
    };
    fs::create_dir_all(&roots.profile)?;
    check_dir(path.parent().unwrap(), true)?;
    let dir = roots.folder(key, true)?;
    // Serialize competing HexaForge instances for this item, including portable profiles.
    let _lock = Lock::acquire(&dir.join("operation.lock"))?;
    let mut current = expected.receipt.current.clone();
    let limit = key.kind.limit();
    if let Some((stamp, bytes)) = &mut replacement {
        cache(&dir, stamp, bytes, limit)?;
        if action == Action::Merge {
            let text = merged
                .filter(|s| !s.is_empty() && s.len() as u64 <= limit && !s.contains('\0'))
                .ok_or_else(|| invalid(tr("Résultat de fusion vide ou trop volumineux")))?;
            *bytes = text.as_bytes().to_vec();
            let hash = digest(bytes, Algorithm::Sha256)?;
            if hash != stamp.hash {
                stamp.base = Some(std::mem::replace(&mut stamp.hash, hash));
                cache(&dir, stamp, bytes, limit)?;
            }
        }
    }
    let old = if let Some(stamp) = &mut current {
        let bytes = read_file(&path, limit)?;
        let hash = digest(&bytes, Algorithm::Sha256)?;
        if expected.sha256.as_ref() != Some(&hash) {
            return Err(invalid(tr(
                "Fichier local modifié, recommencez la comparaison",
            )));
        }
        let base = stamp.base.take().unwrap_or_else(|| stamp.hash.clone());
        stamp.base = (base != hash).then_some(base);
        stamp.hash = hash;
        cache(&dir, stamp, &bytes, limit)?;
        Some(bytes)
    } else {
        None
    };
    let next = Receipt {
        current: replacement.as_ref().map(|(stamp, _)| stamp.clone()),
        previous: current.or_else(|| {
            if action == Action::Install {
                expected.receipt.previous.clone()
            } else {
                None
            }
        }),
    };
    // A changed file is never silently replaced, including after a long import.
    if &Local::scan(roots, entry)? != expected {
        return Err(invalid(tr("La ressource a changé pendant la vérification")));
    }
    if let Some((_, bytes)) = &replacement {
        if old.is_some() {
            config::write_atomic(&path, |f| f.write_all(bytes))?;
        } else {
            create_file(&path, bytes)?;
        }
    } else {
        fs::remove_file(&path)?;
    }
    if let Err(error) = config::save(&dir.join("receipt.json"), &next) {
        let result = match (replacement, old) {
            (Some((stamp, _)), prior) => {
                let disk = read_file(&path, key.kind.limit())?;
                if digest(&disk, Algorithm::Sha256)? != stamp.hash {
                    return Err(invalid(say!(
                        "{error} · modification simultanée, sauvegarde dans {}" => "{error} · concurrent change, backup in {}",
                        dir.display()
                    )));
                }
                if let Some(bytes) = prior {
                    config::write_atomic(&path, |f| f.write_all(&bytes))
                } else {
                    fs::remove_file(&path)
                }
            }
            (None, Some(bytes)) => create_file(&path, &bytes),
            (None, None) => Ok(()),
        };
        return match result {
            Ok(()) => Err(error),
            Err(e) => Err(invalid(say!(
                "{error} · restauration impossible ({e}), sauvegarde dans {}" => "{error} · unable to restore ({e}), backup in {}",
                dir.display()
            ))),
        };
    }
    Ok(())
}
