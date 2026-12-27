mod files;
pub use files::{FileAction, FileRequest};
mod attributes;
use super::*;
use chrono::{DateTime, Utc};
use hexaforge_core::Saved;
use std::{ops::Range, path::Path, time::SystemTime};

pub enum Completion {
    Trashed(PathBuf),
    Loaded(hexaforge_core::Loaded),
    Substituted(crate::substitution::Prepared),
    Filtered(hexaforge_editor::text::filter::Filtered),
    Sorted(hexaforge_editor::sort::Prepared),
    Formatted(crate::formatting::Prepared),
    Expression(hexaforge_editor::text::expressions::Prepared),
    Edit {
        edit: crate::range_edit::Edit,
        block: hexaforge_core::Snapshot,
    },
    Saved(Saved),
    Published {
        revision: u64,
        data: hexaforge_core::Snapshot,
    },
    Exported {
        path: PathBuf,
        backup: Option<PathBuf>,
    },
}

pub struct Batch {
    command: Action,
    remaining: Vec<usize>,
    original: usize,
}

impl App {
    pub fn begin_batch(&mut self, command: Action) -> io::Result<()> {
        if self.tabs.iter().any(|t| t.save.is_some()) {
            return Err(io::Error::other("Un enregistrement est déjà en cours"));
        }
        let mut remaining: Vec<_> = (0..self.tabs.len())
            .filter(|&i| match command {
                Action::SaveAll => self.tabs[i].doc.dirty(),
                Action::CloseOthers => i != self.active,
                _ => true,
            })
            .collect();
        if command == Action::SaveAll {
            remaining.reverse();
        }
        self.batch = Some(Batch {
            command,
            remaining,
            original: self.active,
        });
        self.advance_batch()
    }
    pub fn advance_batch(&mut self) -> io::Result<()> {
        if self.prompt.is_some()
            || self.closing.is_some()
            || self.tabs.iter().any(|t| t.save.is_some())
        {
            return Ok(());
        }
        let Some(mut batch) = self.batch.take() else {
            return Ok(());
        };
        // Close in descending order so each pending index remains valid.
        while let Some(i) = batch.remaining.pop() {
            self.active = i;
            if batch.command == Action::SaveAll {
                if !self.save(!self.tabs[i].doc.capabilities().save)? {
                    return Ok(());
                }
                self.batch = Some(batch);
                return Ok(());
            }
            self.close();
            if self.prompt.is_some() || self.recovery.keeping() {
                self.batch = Some(batch);
                return Ok(());
            }
        }
        if batch.command == Action::SaveAll {
            self.active = batch.original;
        }
        Ok(())
    }

    pub fn export(&mut self, selection: bool) -> io::Result<()> {
        let t = &self.tabs[self.active];
        let range = if selection {
            t.cursor
                .selection(t.doc.len())
                .ok_or_else(|| io::Error::other("Sélectionnez des octets à enregistrer"))?
        } else {
            0..t.doc.len()
        };
        if t.save.is_some() || !t.doc.capabilities().save_as {
            return Err(io::Error::other("Export indisponible"));
        }
        let name = if selection {
            format!("selection-{:X}.bin", range.start)
        } else {
            format!("copie-{}", t.source_name())
        };
        let mut dialog = (if selection {
            crate::locations::Selection
        } else {
            crate::locations::Copy
        })
        .dialog()
        .set_file_name(name);
        if let Some(parent) = t.source_path().and_then(Path::parent) {
            dialog = dialog.set_directory(parent);
        }
        if let Some(dest) = dialog.save_file() {
            self.export_to(dest, range)?;
        }
        Ok(())
    }

    pub fn export_to(&mut self, path: PathBuf, range: Range<u64>) -> io::Result<()> {
        if let Ok(p) = path.canonicalize()
            && self.tabs.iter().any(|t| t.source_path() == Some(&p))
        {
            return Err(io::Error::other(
                "Choisissez un fichier qui n’est pas déjà ouvert",
            ));
        }
        let t = &mut self.tabs[self.active];
        let plan = t.doc.export_plan(&path, range)?;
        let backup = self.files.options().backup();
        let preserve = self.files.options().preserve_time;
        t.save = Some(Job::blocking("Export d’une plage", move |progress| {
            let backup = plan.run(backup.as_ref(), preserve, progress)?;
            Ok(Completion::Exported { path, backup })
        }));
        Ok(())
    }
}

fn date(time: io::Result<SystemTime>) -> String {
    let Some(time) = time.ok() else {
        return "Indisponible".into();
    };
    let secs = match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).ok(),
        Err(e) => i64::try_from(e.duration().as_secs())
            .ok()
            .and_then(|v| (-v).checked_sub(i64::from(e.duration().subsec_nanos() != 0))),
    };
    secs.and_then(|s| DateTime::<Utc>::from_timestamp(s, 0))
        .map_or_else(
            || "Indisponible".into(),
            |d| d.format("%d/%m/%Y   %H:%M:%S UTC").to_string(),
        )
}

pub struct Properties {
    details: Box<attributes::Details>,
    path: Option<PathBuf>,
    rows: Vec<(&'static str, String)>,
}
impl Properties {
    pub fn new(t: &Tab) -> Self {
        let mut rows = Vec::new();
        use hexaforge_core::SourceKind;
        let kind = match t.doc.source_kind() {
            _ if t.provider.is_some() => "Copie locale d’une source par commandes",
            _ if t.process_map.is_some() => "Capture de processus",
            SourceKind::Live if t.device.is_some() => "Périphérique en lecture seule",
            SourceKind::Live => "Fichier suivi en direct",
            SourceKind::Persistent => "Fichier persistant",
            SourceKind::Discontinuous => "Espace discontinu",
            SourceKind::Temporary if t.mapping.is_some() => "Image importée",
            SourceKind::Temporary => "Document temporaire",
        };
        rows.push(("Type de source", kind.into()));
        let path = t.source_path().map(Path::to_owned);
        let caps = t.doc.capabilities();
        let size = |n: u64| format!("{n} octets   ·   0x{n:X}");
        if let Some(map) = &t.process_map {
            rows.push(("Source", map.description()));
            rows.push(("Régions", map.count().to_string()));
            rows.push(("Données", size(map.readable())));
            rows.push(("Taille du document", size(t.doc.len())));
        } else if let Some(m) = &t.mapping {
            rows.push(("Format", m.format.label().to_owned()));
            rows.push(("Régions", m.regions.len().to_string()));
            rows.push(("Données", size(m.byte_count)));
            if let (Some(first), Some(last)) = (m.regions.first(), m.regions.last()) {
                rows.push((
                    "Adresses",
                    format!("0x{:X} → 0x{:X}", first.start, last.end - 1),
                ));
            }
        } else {
            rows.push((
                "Source",
                if t.device.is_some() {
                    "Lecture directe par secteurs"
                } else if path.is_some() {
                    if t.loading {
                        "Chargement en mémoire"
                    } else if t.doc.direct() {
                        "Fichier en accès direct"
                    } else {
                        "Fichier chargé en mémoire"
                    }
                } else {
                    "En mémoire"
                }
                .into(),
            ));
            rows.push(("Taille du document", size(t.doc.len())));
        }
        rows.push((
            "Accès",
            if !caps.editable() {
                "Lecture seule"
            } else if caps.resize {
                "Lecture et écriture"
            } else {
                "Taille fixe"
            }
            .into(),
        ));
        if t.provider.is_some() && caps.save {
            rows.push((
                "Envoi à la source",
                "Sur confirmation, sans annulation externe".into(),
            ));
        }
        rows.push((
            "Modifications",
            if t.doc.dirty() {
                "Non enregistrées"
            } else {
                "Aucune"
            }
            .into(),
        ));
        if let Some(p) = &path {
            match p.metadata() {
                Ok(meta) => {
                    rows.push(("Taille sur disque", size(meta.len())));
                    rows.push(("Création", date(meta.created())));
                    rows.push(("Modification", date(meta.modified())));
                    rows.push(("Dernier accès", date(meta.accessed())));
                }
                Err(e) => rows.push(("Sur disque", e.to_string())),
            }
        }
        t.detection.properties(&mut rows);
        Self {
            path,
            rows,
            details: Default::default(),
        }
    }
    pub fn show(&mut self, ui: &mut Ui) {
        ui.set_width((ui.ctx().content_rect().width() - 60.).clamp(360., 575.));
        ui.heading("Propriétés du document");
        ui.add_space(6.);
        if let Some(p) = &self.path {
            ui.horizontal(|ui| {
                if ui.small_button("Copier le chemin").clicked() {
                    ui.ctx().copy_text(p.display().to_string());
                }
            });
            ui.add(
                Label::new(mono(p.display().to_string(), colors().accent))
                    .wrap()
                    .selectable(true),
            );
            ui.separator();
        }
        let page = if self.path.is_some() {
            self.details.tabs(ui)
        } else {
            0
        };
        ScrollArea::vertical()
            .id_salt(("properties-page", page))
            .max_height((ui.ctx().content_rect().height() - 270.).clamp(135., 470.))
            .show(ui, |ui| {
                if page > 0
                    && let Some(path) = &self.path
                {
                    self.details.show(ui, path);
                    return;
                }
                egui::Grid::new("properties")
                    .num_columns(2)
                    .striped(true)
                    .min_col_width(156.)
                    .max_col_width((ui.available_width() - 184.).max(156.))
                    .spacing([16., 8.])
                    .show(ui, |ui| {
                        for (name, value) in &self.rows {
                            ui.label(small(*name));
                            ui.add(Label::new(value.as_str()).wrap().selectable(true));
                            ui.end_row();
                        }
                    });
            });
    }
}

fn system_path(tab: &Tab, folder: bool) -> io::Result<PathBuf> {
    let file = tab
        .source_path()
        .ok_or_else(|| io::Error::other("Cet onglet n’a pas de fichier associé"))?;
    let path = if folder {
        file.parent()
            .ok_or_else(|| io::Error::other("Aucun dossier parent"))?
    } else {
        file
    };
    Ok(path.to_owned())
}
pub(crate) fn open_with_system(target: &std::ffi::OsStr) -> io::Result<bool> {
    use std::process::{Command, Stdio};
    let opener = if cfg!(target_os = "macos") {
        "open"
    } else if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    };
    let status = Command::new(opener)
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?;
    Ok(status.success())
}

pub fn launch(tab: &Tab, folder: bool) -> io::Result<Job<()>> {
    let path = system_path(tab, folder)?;
    Ok(Job::spawn(move |_| {
        if open_with_system(path.as_os_str())? {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Impossible d’ouvrir {} avec le système",
                path.display()
            )))
        }
    }))
}

#[test]
fn display_names_do_not_change_io_paths() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let file = temp.path().join("notes avec espaces.bin");
    std::fs::write(&file, b"test")?;
    let mut tab = Tab::default();
    assert!(system_path(&tab, true).is_err());
    tab.doc = Document::open(&file)?;
    tab.alias = "Une autre source".into();
    assert_eq!(tab.title(), "Une autre source");
    assert_eq!(tab.source_name(), "notes avec espaces.bin");
    assert_eq!(system_path(&tab, false)?, file.canonicalize()?);
    assert_eq!(system_path(&tab, true)?, temp.path().canonicalize()?);
    assert!(!tab.doc.dirty());
    Ok(())
}
