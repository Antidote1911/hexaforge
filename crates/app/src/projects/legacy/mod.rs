//! Migrate a legacy ImHex archive into a separate native project.
mod archive;
mod patches;
#[cfg(test)]
mod tests;
mod ui;
use super::{Document, Manifest, Stage, disk, storage::View};
use crate::interface::say;
use crate::interface::tr;
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};
pub(super) use ui::Migration;

pub(super) fn matches(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("hexproj"))
}

type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;
fn check(progress: Progress<'_>, n: u64, total: u64) -> io::Result<()> {
    if progress(n, total.max(1)) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Migration annulée"),
        ))
    }
}
#[derive(Clone, Default)]
struct Source {
    id: u32,
    path: Option<PathBuf>,
    base: u64,
    selected: bool,
    issue: Option<String>,
    assets: BTreeMap<&'static str, Arc<[u8]>>,
}
#[derive(Clone)]
struct Plan {
    sources: Vec<Source>,
}
struct Report {
    project: PathBuf,
    lines: Vec<(bool, String)>,
    copied: usize,
}

impl Source {
    fn open(&self) -> Result<(Document, &str), String> {
        if let Some(issue) = &self.issue {
            return Err(issue.clone());
        }
        let path = self
            .path
            .as_deref()
            .ok_or(tr("Chemin absent ou invalide"))?;
        if !self.selected {
            return Err(tr("Copie non demandée").into());
        }
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or(tr("Nom de fichier invalide"))?;
        disk::checked_name(name).map_err(|e| e.to_string())?;
        let meta = path.symlink_metadata().map_err(|e| {
            let reason = match e.kind() {
                io::ErrorKind::NotFound => "introuvable".to_owned(),
                io::ErrorKind::PermissionDenied => tr("lecture interdite").to_owned(),
                _ => e.to_string(),
            };
            say!("Fichier inaccessible · {name} — {reason}" => "File inaccessible · {name} — {reason}")
        })?;
        if !meta.is_file() {
            return Err(tr("Lien ou fichier spécial non repris").into());
        }
        let doc = Document::open(path).map_err(
            |e| say!("Lecture impossible · {name} — {e}" => "Unable to read · {name} — {e}"),
        )?;
        Ok((doc, name))
    }

    fn migrate(
        &self,
        root: &Path,
        data: &mut Manifest,
        report: &mut Report,
        progress: Progress<'_>,
    ) -> io::Result<()> {
        let group = format!("Source {}", self.id);
        let dir = root.join(self.id.to_string());
        fs::create_dir(&dir)?;
        data.groups.push(group.clone());
        let edits = self.assets.get("patches.json");
        let (warning, summary) = match self.open() {
            Ok((doc, name)) => {
                let folder = dir.join("fichier");
                fs::create_dir(&folder)?;
                let dest = folder.join(name);
                doc.save_plan(&dest)?
                    .run(|n, total| progress(n.saturating_mul(9) / total.max(1), 10))?;
                let index = data.add(dest.clone(), None)?;
                let member = &mut data.members[index];
                member.group.clone_from(&group);
                member.view = Some(View::migrated(self.base));
                if data.active.is_none() {
                    data.active = Some(index);
                    member.open = true;
                }
                report.copied += 1;
                let mut summary = say!(
                    "{name}    ·    {} octet{}    ·    base 0x{:X}" => "{name}    ·    {} byte{}    ·    base 0x{:X}",
                    doc.len(),
                    if doc.len() > 1 { "s" } else { "" },
                    self.base
                );
                let mut warning = false;
                if let Some(bytes) = edits {
                    let (note, incomplete) =
                        patches::apply(bytes, self.base, &dest, &mut |_, _| progress(9, 10))?;
                    summary.push_str(&format!("\n{note}"));
                    warning = incomplete;
                }
                (warning, summary)
            }
            Err(mut issue) => {
                if edits.is_some() {
                    issue.push_str(tr("\nCorrectifs non appliqués · aucune copie"));
                }
                (true, issue)
            }
        };
        for (&name, bytes) in &self.assets {
            check(progress, 9, 10)?;
            let path = dir.join(name);
            fs::write(&path, bytes)?;
            let index = data.add(path, None)?;
            data.members[index].group.clone_from(&group);
        }
        report.lines.push((
            warning,
            say!(
                "{group}    ·    {summary}\nAnnexes conservées · {}" => "{group}    ·    {summary}\nAttachments kept · {}",
                self.assets.len()
            ),
        ));
        Ok(())
    }
}

impl Plan {
    fn write(&self, destination: &Path, progress: Progress<'_>) -> io::Result<Report> {
        let dest = destination.canonicalize()?;
        let stage = Stage::new(&dest)?;
        let mut data = Manifest::default();
        let mut report = Report {
            project: PathBuf::new(),
            lines: Vec::new(),
            copied: 0,
        };
        let total = self.sources.len() as u64 * 100;
        for (i, source) in self.sources.iter().enumerate() {
            let start = i as u64 * 100;
            check(progress, start, total)?;
            source.migrate(stage.path(), &mut data, &mut report, &mut |n, len| {
                progress(start + n.saturating_mul(100) / len.max(1), total)
            })?;
        }
        let path = stage.path().join("migration.txt");
        let mut text = String::from(tr(
            "Migration du projet ImHex\nLes correctifs concernent uniquement les copies locales. Les annexes sont conservées dans leur format original.\n",
        ));
        for (_, line) in &report.lines {
            text.push_str(&format!("\n{line}\n"));
        }
        fs::write(&path, text)?;
        data.add(path, None)?;
        check(progress, total, total)?;
        report.project = stage.publish(data)?;
        Ok(report)
    }
}
