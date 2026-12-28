use crate::interface::tr;
use crate::{
    Tab,
    identify::matches_name,
    query::{Query, Settings},
    timeline::TabId,
};
use hexaforge_core::{
    Document, Snapshot,
    records::{self, ImportOptions},
};
use hexaforge_search::Matches;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

pub(super) const MAX_FILES: usize = 20_000;
const MAX_ENTRIES: usize = 100_000;
pub(super) const MAX_HITS: u64 = 1_000_000;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;
pub struct Project {
    pub members: Vec<(PathBuf, Option<ImportOptions>)>,
    pub folders: Vec<(PathBuf, String, bool)>,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub(super) enum Scope {
    #[default]
    Open,
    Project,
    Directory,
}
#[derive(Clone, PartialEq)]
pub(super) struct Spec {
    pub input: String,
    pub settings: Settings,
    pub big: bool,
    pub scope: Scope,
    pub directory: PathBuf,
    pub masks: String,
    pub recursive: bool,
    pub follow: bool,
    pub empty: bool,
    pub count: bool,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            input: String::new(),
            settings: Default::default(),
            big: false,
            scope: Scope::Open,
            directory: PathBuf::new(),
            masks: "*".into(),
            recursive: true,
            follow: false,
            empty: false,
            count: false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stamp {
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}
impl Stamp {
    pub fn read(path: &Path) -> io::Result<Self> {
        let meta = fs::metadata(path)?;
        if !meta.is_file() {
            return Err(io::Error::other(tr("Fichier ordinaire attendu")));
        }
        Ok(Self {
            len: meta.len(),
            modified: meta.modified()?,
            #[cfg(unix)]
            identity: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
            },
        })
    }
}
#[derive(Clone)]
pub(super) struct Live {
    pub id: TabId,
    pub revision: u64,
    pub data: Snapshot,
    pub editable: bool,
}
#[derive(Clone)]
pub(super) struct Source {
    pub name: String,
    pub path: Option<PathBuf>,
    pub mapped: Option<ImportOptions>,
    pub live: Option<Live>,
    pub stamp: Option<Stamp>,
}
impl Source {
    fn path(path: PathBuf, mapped: Option<ImportOptions>) -> Self {
        Self {
            name: filename(&path),
            path: Some(path),
            mapped,
            live: None,
            stamp: None,
        }
    }
    pub fn from_tab(t: &Tab) -> Self {
        let path = t
            .source_path()
            .or(t.suggested_path.as_deref())
            .map(PathBuf::from);
        Self {
            name: path.as_deref().map_or_else(|| t.source_name(), filename),
            path,
            mapped: t.mapping.as_ref().map(|m| m.options),
            live: Some(Live {
                id: t.id,
                revision: t.doc.revision(),
                editable: t.doc.capabilities().editable(),
                data: t.doc.snapshot().clone(),
            }),
            stamp: None,
        }
    }
    pub fn label(&self) -> String {
        self.path
            .as_ref()
            .map_or_else(|| self.name.clone(), |p| p.display().to_string())
    }
    fn read(&mut self, progress: Progress<'_>) -> io::Result<Snapshot> {
        if let Some(live) = &self.live {
            return Ok(live.data.clone());
        }
        let path = self
            .path
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Chemin absent")))?;
        self.stamp = Some(Stamp::read(path)?);
        let doc = if let Some(options) = self.mapped {
            records::open_with(path, options, progress)?.document
        } else {
            Document::open(path)?
        };
        Ok(doc.snapshot().clone())
    }
    pub fn check_disk(&self) -> io::Result<()> {
        if let (Some(stamp), Some(path)) = (&self.stamp, &self.path)
            && &Stamp::read(path)? != stamp
        {
            return Err(io::Error::other(tr(
                "Le fichier a changé depuis la recherche",
            )));
        }
        Ok(())
    }
}
fn filename(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

pub(super) struct Row {
    pub source: Source,
    pub hits: Matches,
    pub error: Option<String>,
}
pub(super) struct Report {
    pub imported: bool,
    pub spec: Spec,
    pub width: u64,
    pub rows: Vec<Row>,
    pub total: u128,
    pub examined: usize,
    pub found: usize,
    pub errors: usize,
    pub listed: u64,
}
fn cancel() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, tr("Recherche annulée"))
}
fn check(progress: Progress<'_>, done: u64, total: u64) -> io::Result<()> {
    if progress(done, total) {
        Ok(())
    } else {
        Err(cancel())
    }
}
fn mask(masks: &str, name: &str) -> bool {
    let mut positive = false;
    let mut accepted = false;
    for m in masks.split(';').map(str::trim).filter(|m| !m.is_empty()) {
        if let Some(m) = m.strip_prefix('!') {
            if matches_name(m, name) {
                return false;
            }
        } else {
            positive = true;
            accepted |= matches_name(m, name);
        }
    }
    !positive || accepted
}
type FileKey = (PathBuf, Option<ImportOptions>);
struct Inputs<'a> {
    spec: &'a Spec,
    known: HashMap<FileKey, Source>,
    seen: HashSet<FileKey>,
    rows: Vec<(Source, Option<String>)>,
    entries: usize,
}
impl Inputs<'_> {
    fn push(&mut self, source: Source, error: Option<String>) -> io::Result<()> {
        if self.rows.len() >= MAX_FILES {
            return Err(io::Error::other(tr(
                "Plus de 20 000 fichiers. Affinez les masques ou le périmètre.",
            )));
        }
        self.rows.push((source, error));
        Ok(())
    }
    fn issue(&mut self, path: PathBuf, e: io::Error) -> io::Result<()> {
        self.push(Source::path(path, None), Some(e.to_string()))
    }
    fn add(&mut self, path: PathBuf, mapped: Option<ImportOptions>) -> io::Result<()> {
        if !mask(&self.spec.masks, &filename(&path)) {
            return Ok(());
        }
        if !self.spec.follow && path.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
            return Ok(());
        }
        let path = path.canonicalize().unwrap_or(path);
        let key = (path.clone(), mapped);
        if !self.seen.insert(key.clone()) {
            return Ok(());
        }
        let source = self
            .known
            .remove(&key)
            .unwrap_or_else(|| Source::path(path, mapped));
        self.push(source, None)
    }
    fn walk(
        &mut self,
        dir: PathBuf,
        pattern: &str,
        recursive: bool,
        progress: Progress<'_>,
    ) -> io::Result<()> {
        let mut pending = vec![dir];
        let mut dirs = HashSet::new();
        while let Some(dir) = pending.pop() {
            check(progress, 0, 1)?;
            if !self.spec.follow && dir.symlink_metadata().is_ok_and(|m| m.is_symlink()) {
                self.issue(dir, io::Error::other(tr("Dossier symbolique ignoré")))?;
                continue;
            }
            let dir = match dir.canonicalize() {
                Ok(p) => p,
                Err(e) => {
                    self.issue(dir, e)?;
                    continue;
                }
            };
            if !dirs.insert(dir.clone()) {
                continue;
            }
            let iter = match fs::read_dir(&dir) {
                Ok(it) => it,
                Err(e) => {
                    self.issue(dir, e)?;
                    continue;
                }
            };
            for entry in iter {
                self.entries += 1;
                if self.entries > MAX_ENTRIES {
                    return Err(io::Error::other(tr(
                        "Parcours limité à 100 000 entrées. Choisissez un dossier plus précis.",
                    )));
                }
                if self.entries.is_multiple_of(32) {
                    check(progress, 0, 1)?;
                }
                let entry = match entry {
                    Ok(e) => e,
                    Err(e) => {
                        self.issue(dir.clone(), e)?;
                        continue;
                    }
                };
                let path = entry.path();
                let kind = match entry.file_type().and_then(|kind| {
                    if self.spec.follow && kind.is_symlink() {
                        fs::metadata(&path).map(|m| m.file_type())
                    } else {
                        Ok(kind)
                    }
                }) {
                    Ok(k) => k,
                    Err(e) => {
                        self.issue(path, e)?;
                        continue;
                    }
                };
                if kind.is_dir() && recursive && !crate::projects::is_trash(&path) {
                    pending.push(path);
                } else if kind.is_file() && mask(pattern, &filename(&path)) {
                    self.add(path, None)?;
                }
            }
        }
        Ok(())
    }
}
fn enumerate(
    spec: &Spec,
    open: Vec<Source>,
    project: Option<Project>,
    progress: Progress<'_>,
) -> io::Result<Vec<(Source, Option<String>)>> {
    let mut inputs = Inputs {
        spec,
        known: HashMap::new(),
        seen: HashSet::new(),
        rows: Vec::new(),
        entries: 0,
    };
    for src in open {
        if spec.scope == Scope::Open {
            if mask(&spec.masks, &src.name) {
                inputs.push(src, None)?;
            }
        } else if let Some(p) = &src.path {
            inputs.known.insert((p.clone(), src.mapped), src);
        }
    }
    match spec.scope {
        Scope::Open => {}
        Scope::Directory => {
            if spec.directory.as_os_str().is_empty() {
                return Err(io::Error::other(tr("Choisissez un dossier")));
            }
            inputs.walk(spec.directory.clone(), "*", spec.recursive, progress)?;
        }
        Scope::Project => {
            let p = project.ok_or_else(|| io::Error::other(tr("Aucun projet ouvert")))?;
            for (file, options) in p.members {
                check(progress, 0, 1)?;
                inputs.add(file, options)?;
            }
            for (dir, pattern, recursive) in p.folders {
                inputs.walk(dir, &pattern, recursive && spec.recursive, progress)?;
            }
        }
    }
    inputs
        .rows
        .sort_by(|(a, _), (b, _)| a.path.cmp(&b.path).then_with(|| a.name.cmp(&b.name)));
    Ok(inputs.rows)
}

fn scan(
    source: &mut Source,
    query: &Query,
    spec: &Spec,
    limit: u64,
    progress: Progress<'_>,
) -> io::Result<Matches> {
    let data = source.read(&mut |_, _| progress(0, 1))?;
    let options = hexaforge_search::Options {
        alignment: spec.settings.alignment,
        whole_word: None,
        limit: Some(limit),
    };
    let hits = query.scan(&data, 0..data.len(), options, progress)?;
    source.check_disk()?;
    Ok(hits)
}
pub(super) fn run(
    spec: Spec,
    open: Vec<Source>,
    project: Option<Project>,
    progress: Progress<'_>,
) -> io::Result<Report> {
    check(progress, 0, 1)?;
    let query = spec.settings.compile(&spec.input, spec.big)?;
    let files = enumerate(&spec, open, project, progress)?;
    let examined = files.len();
    let mut report = Report {
        imported: false,
        spec,
        width: query.width() as u64,
        rows: Vec::new(),
        total: 0,
        found: 0,
        examined,
        errors: 0,
        listed: 0,
    };
    for (i, (mut source, issue)) in files.into_iter().enumerate() {
        let mut part = |n: u64, total: u64| {
            progress(
                i as u64 * 1000 + (u128::from(n) * 1000 / u128::from(total.max(1))) as u64,
                examined as u64 * 1000,
            )
        };
        check(&mut part, 0, 1)?;
        let limit = if report.spec.count {
            0
        } else {
            MAX_HITS - report.listed
        };
        let result = if let Some(e) = issue {
            Err(io::Error::other(e))
        } else {
            scan(&mut source, &query, &report.spec, limit, &mut part)
        };
        let row = match result {
            Ok(hits) => {
                report.total += u128::from(hits.total());
                report.listed += hits.len();
                if hits.total() > 0 {
                    report.found += 1;
                } else if !report.spec.empty {
                    continue;
                }
                Row {
                    source,
                    hits,
                    error: None,
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => return Err(e),
            Err(e) => {
                report.errors += 1;
                Row {
                    source,
                    hits: Default::default(),
                    error: Some(e.to_string()),
                }
            }
        };
        report.rows.push(row);
    }
    check(progress, 1, 1)?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn spec() -> Spec {
        Spec {
            input: "41 42".into(),
            ..Default::default()
        }
    }
    #[test]
    fn search_tabs_includes_unsaved_contents_and_counting_does_not_store_offsets() -> io::Result<()>
    {
        let mut t = Tab::default();
        t.doc.replace(0..0, b"xxABAB".to_vec(), "Essai")?;
        let source = Source::from_tab(&t);
        let report = run(spec(), vec![source.clone()], None, &mut |_, _| true)?;
        assert_eq!(report.total, 2);
        assert_eq!(report.rows[0].hits.get(1), Some(4));
        let report = run(
            Spec {
                count: true,
                ..spec()
            },
            vec![source],
            None,
            &mut |_, _| true,
        )?;
        assert_eq!((report.total, report.listed), (2, 0));
        assert!(report.rows[0].hits.is_empty());
        Ok(())
    }
    #[test]
    fn project_members_and_folders_deduplicate_and_prefer_unsaved_tabs() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("notes.bin");
        fs::write(&path, b"zzz")?;
        fs::write(dir.path().join("second.bin"), b"xxAB")?;
        fs::write(dir.path().join("vide.bin"), b"")?;
        fs::write(dir.path().join("autre.txt"), b"AB")?;
        let mut tab = Tab {
            doc: Document::open(&path)?,
            ..Default::default()
        };
        tab.doc.replace(0..3, b"ABAB".to_vec(), "Essai")?;
        let project = Project {
            members: vec![(path, None), (dir.path().join("absent"), None)],
            folders: vec![(dir.path().to_owned(), "*.bin".into(), true)],
        };
        let report = run(
            Spec {
                scope: Scope::Project,
                ..spec()
            },
            vec![Source::from_tab(&tab)],
            Some(project),
            &mut |_, _| true,
        )?;
        assert_eq!(
            (report.examined, report.found, report.errors, report.total),
            (4, 2, 1, 3)
        );
        assert_eq!(report.rows.len(), 3);
        assert!(
            report
                .rows
                .iter()
                .any(|r| r.source.live.is_some() && r.hits.total() == 2)
        );
        Ok(())
    }
    #[test]
    fn masks_recursion_link_cycles_and_errors_are_bounded() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let sub = dir.path().join("sub");
        fs::create_dir(&sub)?;
        fs::write(dir.path().join("a.BIN"), b"AB")?;
        fs::write(dir.path().join("test.bin"), b"AB")?;
        fs::write(dir.path().join("x.abc"), b"none")?;
        fs::write(sub.join("z.bin"), b"ABAB")?;
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(dir.path(), sub.join("cycle"))?;
            std::os::unix::fs::symlink(sub.join("z.bin"), dir.path().join("link.bin"))?;
        }
        let mut s = Spec {
            directory: dir.path().to_owned(),
            scope: Scope::Directory,
            empty: true,
            masks: "*.bin;?.abc;!te*".into(),
            recursive: false,
            ..spec()
        };
        let r = run(s.clone(), vec![], None, &mut |_, _| true)?;
        assert_eq!((r.rows.len(), r.total), (2, 1));
        s.recursive = true;
        s.follow = true;
        let r = run(s.clone(), vec![], None, &mut |_, _| true)?;
        assert_eq!((r.rows.len(), r.total, r.errors), (3, 3, 0));
        fs::write(dir.path().join("a.BIN"), b"nouveau")?;
        assert!(
            r.rows
                .iter()
                .find(|r| r.source.name == "a.BIN")
                .unwrap()
                .source
                .check_disk()
                .is_err()
        );
        let err = run(s, vec![], None, &mut |_, _| false).err().unwrap();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
        Ok(())
    }
}
