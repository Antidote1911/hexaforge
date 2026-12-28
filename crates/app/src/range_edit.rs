use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, theme::*};
use eframe::egui::*;
use hexaforge_core::{
    Snapshot,
    scratch::{Cache, Input},
};
use hexaforge_editor::{number, parse_bytes};
use serde::{Deserialize, Serialize};
use std::{io, ops::Range, path::PathBuf, sync::OnceLock};

fn physical_memory() -> Option<u64> {
    static TOTAL: OnceLock<Option<u64>> = OnceLock::new();
    *TOTAL.get_or_init(|| {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
        line.split_whitespace()
            .nth(1)?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    })
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    percent: bool,
    mib: u64,
    share: u64,
    #[serde(with = "crate::config::portable")]
    pub directory: Option<PathBuf>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            percent: false,
            mib: 64,
            share: 2,
            directory: None,
        }
    }
}
impl Settings {
    pub fn limit(&self) -> u64 {
        if self.percent
            && let Some(ram) = physical_memory()
        {
            return ram / 100 * self.share.clamp(1, 90);
        }
        self.mib.saturating_mul(1 << 20)
    }
    pub fn validate(&self) -> io::Result<()> {
        if self.directory.as_ref().is_some_and(|p| !p.is_dir()) {
            return Err(io::Error::other(tr(
                "Le dossier temporaire du cache n’existe pas",
            )));
        }
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui) {
        ui.strong(tr("Blocs de données temporaires"));
        ui.label(small(tr("Ce budget est partagé entre les onglets pour les insertions de fichiers et les octets aléatoires. L’historique conserve les blocs encore utilisés.")));
        ui.add_space(6.);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.percent, false, tr("Taille fixe"));
            if physical_memory().is_some() {
                ui.selectable_value(&mut self.percent, true, tr("Part de la RAM"));
            }
        });
        ui.horizontal(|ui| {
            if self.percent && physical_memory().is_some() {
                ui.add(DragValue::new(&mut self.share).range(1..=90).suffix(" %"));
                ui.label(small(say!("{} Mio" => "{} MiB", self.limit() >> 20)));
            } else {
                ui.add(
                    DragValue::new(&mut self.mib)
                        .range(0..=1_048_576)
                        .suffix(tr(" Mio")),
                );
                ui.label(small(tr("0 pour utiliser uniquement le disque")));
            }
        });
        ui.separator();
        ui.label(tr("Au-delà du budget, utiliser un fichier temporaire"));
        ui.horizontal(|ui| {
            if ui.button(tr("Choisir un dossier…")).clicked()
                && let Some(path) = crate::locations::Cache.dialog().pick_folder()
            {
                self.directory = Some(path);
            }
            if ui.button(tr("Dossier système")).clicked() {
                self.directory = None;
            }
        });
        let path = self.directory.clone().unwrap_or_else(std::env::temp_dir);
        ui.add(Label::new(mono(path.display().to_string(), colors().accent)).wrap());
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Operation {
    Overwrite,
    Insert,
    Resize,
    Selection,
}
/// Starting point of the dialog when it is opened for one precise task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    Fill,
    Insert,
    Resize,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Content {
    Pattern,
    Random,
    File,
}

pub struct Form {
    op: Operation,
    content: Content,
    start: String,
    size: String,
    by_end: bool,
    pattern: String,
    file: Option<(PathBuf, u64)>,
    cache: Cache,
    settings: Settings,
    selection: Option<Range<u64>>,
}

#[derive(Debug)]
pub struct Edit {
    range: Range<u64>,
    added: u64,
    label: &'static str,
    select: Range<u64>,
    pub conversion: Option<(
        hexaforge_editor::text::Encoding,
        hexaforge_editor::text::Encoding,
    )>,
}
impl Edit {
    pub fn replacement(range: Range<u64>, added: u64, label: &'static str) -> Self {
        Self {
            added,
            conversion: None,
            select: range.start..range.start + added,
            range,
            label,
        }
    }
    pub fn overwrite(range: Range<u64>, label: &'static str) -> Self {
        Self {
            added: range.end - range.start,
            conversion: None,
            select: range.clone(),
            range,
            label,
        }
    }
    pub fn commit(self, t: &mut Tab, data: Snapshot) -> io::Result<()> {
        if data.len() != self.added {
            return Err(io::Error::other(tr(
                "La taille du fichier à insérer a changé",
            )));
        }
        let before = t.doc.revision();
        t.doc.replace_snapshot(self.range, data, self.label)?;
        if let Some((from, to)) = self.conversion
            && before != t.doc.revision()
        {
            t.text.converted(before, t.doc.revision(), from, to);
        }
        t.cursor.select(self.select);
        t.invalidate();
        Ok(())
    }
}
impl Form {
    pub fn new(t: &Tab, cache: Cache, settings: Settings) -> Self {
        let selection = t.cursor.selection(t.doc.len());
        let start = selection.as_ref().map_or(t.cursor.pos, |r| r.start);
        let size = selection.as_ref().map_or(1, |r| r.end - r.start);
        let caps = t.doc.capabilities();
        let op =
            if caps.can_insert() && (start == t.doc.len() || t.cursor.insert || !caps.overwrite) {
                Operation::Insert
            } else {
                Operation::Overwrite
            };
        Self {
            op,
            content: Content::Pattern,
            start: format!("0x{:X}", t.base.display(start)),
            size: size.to_string(),
            by_end: false,
            pattern: "00".into(),
            file: None,
            cache,
            settings,
            selection,
        }
    }
    pub fn starting(mut self, action: crate::Action, t: &Tab) -> Self {
        if let crate::Action::RangeTask(task) = action {
            self.op = match task {
                Task::Fill => Operation::Overwrite,
                Task::Insert => Operation::Insert,
                Task::Resize => Operation::Resize,
            };
            if task == Task::Resize {
                self.size = t.doc.len().to_string();
            }
        }
        self
    }
    fn plan(&self, t: &Tab) -> io::Result<Edit> {
        let len = t.doc.len();
        let edit = match self.op {
            Operation::Resize | Operation::Selection => {
                let range = if self.op == Operation::Selection {
                    self.selection
                        .clone()
                        .ok_or_else(|| io::Error::other(tr("Sélection requise")))?
                } else {
                    0..len
                };
                let n = number(&self.size)?;
                let end = range
                    .start
                    .checked_add(n)
                    .ok_or_else(|| io::Error::other(tr("Taille hors limites")))?;
                if end == range.end {
                    return Err(io::Error::other(tr("La taille reste inchangée")));
                }
                let start = end.min(range.end);
                let select = if self.op == Operation::Selection {
                    range.start..end
                } else {
                    start..end
                };
                Edit {
                    conversion: None,
                    range: start..range.end,
                    added: end - start,
                    label: "Redimensionnement",
                    select,
                }
            }
            Operation::Insert | Operation::Overwrite => {
                let start = t.base.parse(&self.start, t.cursor.pos, len)?;
                let added = if self.content == Content::File {
                    self.file
                        .as_ref()
                        .ok_or_else(|| io::Error::other(tr("Sélectionnez un fichier")))?
                        .1
                } else if self.by_end {
                    let bound = if self.op == Operation::Insert {
                        u64::MAX
                    } else {
                        len
                    };
                    let end = t.base.parse(&self.size, start, bound)?;
                    end.checked_sub(start)
                        .and_then(|n| n.checked_add(1))
                        .ok_or_else(|| io::Error::other(tr("Fin de plage invalide")))?
                } else {
                    number(&self.size)?
                };
                if added == 0 {
                    return Err(io::Error::other(tr("La plage est vide")));
                }
                let end = start
                    .checked_add(added)
                    .ok_or_else(|| io::Error::other(tr("Adresse hors limites")))?;
                let insert = self.op == Operation::Insert;
                if !insert && end > len {
                    return Err(io::Error::other(tr("La plage dépasse la fin du document")));
                }
                let label = match (insert, self.content) {
                    (true, Content::File) => "Insertion de fichier",
                    (false, Content::File) => "Écrasement par fichier",
                    (true, _) => "Insertion",
                    _ => "Remplissage",
                };
                Edit {
                    conversion: None,
                    range: start..if insert { start } else { end },
                    added,
                    label,
                    select: start..end,
                }
            }
        };
        let removed = edit.range.end - edit.range.start;
        t.doc.capabilities().check_edit(removed, edit.added)?;
        (len - removed)
            .checked_add(edit.added)
            .filter(|n| *n <= i64::MAX as u64)
            .ok_or_else(|| io::Error::other(tr("Taille de fichier non prise en charge")))?;
        Ok(edit)
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        if t.save.is_some() {
            return Err(io::Error::other(tr("Une opération est déjà en cours")));
        }
        let edit = self.plan(t)?;
        let n = edit.added;
        if n == 0 {
            return edit.commit(t, Snapshot::default());
        }
        if self.content == Content::Pattern {
            let bytes = Snapshot::repeated(parse_bytes(&self.pattern)?, n)?;
            return edit.commit(t, bytes);
        }
        let cache = self.cache.clone();
        let path = if self.content == Content::File {
            self.file.as_ref().map(|(p, _)| p.clone())
        } else {
            None
        };
        let settings = self.settings.clone();
        t.save = Some(Job::blocking(
            tr("Édition d’une plage"),
            move |progress| {
                let input = path.as_deref().map_or(Input::Random(n), Input::File);
                let block = cache.stage(
                    input,
                    settings.limit(),
                    settings.directory.as_deref(),
                    progress,
                )?;
                Ok(Completion::Edit { edit, block })
            },
        ));
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) {
        let caps = t.doc.capabilities();
        let len = t.doc.len();
        ui.set_width(500.);
        ui.heading(tr("Modifier une plage"));
        ui.add_space(6.);
        let old = self.op;
        ui.horizontal(|ui| {
            for (op, label, enabled) in [
                (
                    Operation::Overwrite,
                    tr("Écraser"),
                    caps.overwrite && len > 0,
                ),
                (Operation::Insert, tr("Insérer"), caps.can_insert()),
                (Operation::Resize, tr("Taille du fichier"), caps.resize),
                (
                    Operation::Selection,
                    tr("Taille de la sélection"),
                    caps.resize && self.selection.is_some(),
                ),
            ] {
                ui.add_enabled_ui(enabled, |ui| {
                    ui.selectable_value(&mut self.op, op, label);
                });
            }
        });
        if old != self.op {
            self.by_end = false;
            self.size = if self.op == Operation::Resize {
                len
            } else {
                self.selection.as_ref().map_or(1, |r| r.end - r.start)
            }
            .to_string();
            if self.content == Content::File
                && !matches!(self.op, Operation::Insert | Operation::Overwrite)
            {
                self.content = Content::Pattern;
            }
        }
        let resize = matches!(self.op, Operation::Resize | Operation::Selection);
        ui.add_space(6.);
        if !resize {
            ui.horizontal(|ui| {
                ui.label(tr("Adresse de départ"));
                ui.add(
                    TextEdit::singleline(&mut self.start)
                        .font(TextStyle::Monospace)
                        .desired_width(168.),
                );
            });
        }
        if self.content != Content::File {
            ui.horizontal(|ui| {
                if resize {
                    ui.label(tr("Nouvelle taille en octets"));
                } else {
                    ui.selectable_value(&mut self.by_end, false, tr("Longueur"));
                    ui.selectable_value(&mut self.by_end, true, tr("Fin incluse"));
                }
                ui.add(
                    TextEdit::singleline(&mut self.size)
                        .font(TextStyle::Monospace)
                        .desired_width(168.),
                );
            });
        }
        ui.label(small(tr("Décimal ou hexadécimal avec le préfixe 0x")));
        ui.separator();
        let shrinking = resize && self.plan(t).is_ok_and(|edit| edit.added == 0);
        if !shrinking {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.content, Content::Pattern, tr("Motif répété"));
                ui.selectable_value(&mut self.content, Content::Random, tr("Octets aléatoires"));
                if !resize {
                    ui.selectable_value(&mut self.content, Content::File, tr("Depuis un fichier"));
                }
            });
            match self.content {
                Content::Pattern => {
                    ui.add(
                        TextEdit::singleline(&mut self.pattern)
                            .font(TextStyle::Monospace)
                            .desired_width(f32::INFINITY)
                            .hint_text("AA 55"),
                    );
                }
                Content::File => {
                    if ui.button(tr("Choisir un fichier…")).clicked()
                        && let Some(path) = crate::locations::Insert.dialog().pick_file()
                    {
                        self.file = path
                            .metadata()
                            .ok()
                            .filter(|m| m.is_file())
                            .map(|m| (path, m.len()));
                    }
                    if let Some((path, _)) = &self.file {
                        ui.add(Label::new(small(path.display().to_string())).truncate());
                    }
                }
                Content::Random => {
                    ui.label(small(tr("Les octets seront générés en arrière-plan.")));
                }
            }
        }
        ui.add_space(6.);
        match self.plan(t) {
            Ok(edit) => {
                let removed = edit.range.end - edit.range.start;
                let final_len = len - removed + edit.added;
                if shrinking {
                    ui.colored_label(
                        colors().warning,
                        say!("{removed} octets seront supprimés en fin de plage." => "{removed} bytes will be removed from the end of the range."),
                    );
                } else {
                    ui.label(mono(
                        format!(
                            "0x{:X} → 0x{:X}   ·   {} o",
                            t.base.display(edit.range.start),
                            t.base.display(edit.range.start + edit.added - 1),
                            edit.added
                        ),
                        colors().accent,
                    ));
                }
                ui.label(small(say!(
                    "Taille du document après modification — {final_len} o" => "Document size after the change — {final_len} B"
                )));
            }
            Err(e) => {
                ui.label(small(e.to_string()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    #[test]
    fn overwriting_inclusive_inserting_and_resizing_are_each_one_undo_step() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(vec![0; 8], Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(1..5);
        let mut form = Form::new(&t, Cache::default(), Settings::default());
        form.pattern = "FF 00".into();
        form.by_end = true;
        form.size = "0x4".into();
        form.apply(&mut t)?;
        assert_eq!(t.doc.snapshot().slice(0..8)?, [0, 255, 0, 255, 0, 0, 0, 0]);
        form.op = Operation::Insert;
        form.apply(&mut t)?;
        assert_eq!(t.doc.len(), 12);
        form.op = Operation::Selection;
        form.size = "2".into();
        form.apply(&mut t)?;
        assert_eq!(t.doc.len(), 10);
        assert_eq!(t.cursor.selection(10), Some(1..3));
        form.op = Operation::Resize;
        form.size = "0".into();
        form.apply(&mut t)?;
        assert!(t.doc.is_empty());
        form.size = "12".into();
        form.pattern = "AA".into();
        form.apply(&mut t)?;
        assert_eq!(t.doc.snapshot().slice(0..12)?, [0xaa; 12]);
        assert_eq!(t.doc.history_len(), 6);
        t.doc.restore(0)?;
        assert_eq!(t.doc.snapshot().slice(0..8)?, [0; 8]);
        Ok(())
    }
    #[test]
    fn staged_file_is_applied_only_after_reading_and_honors_overwrite_bounds() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("input.bin");
        std::fs::write(&path, b"123")?;
        let ctx = Context::default();
        let mut app = crate::App::new(&ctx);
        let t = &mut app.tabs[0];
        let mut form = Form::new(t, app.cache.clone(), Default::default());
        form.content = Content::File;
        form.file = Some((path.clone(), 3));
        form.apply(t)?;
        assert!(t.doc.is_empty());
        crate::tests::wait_for_writes(&mut app, &ctx);
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..3)?, b"123");
        form.op = Operation::Overwrite;
        form.start = "1".into();
        assert!(form.apply(&mut app.tabs[0]).is_err());
        form.start = "0".into();
        std::fs::write(path, b"ABC")?;
        form.apply(&mut app.tabs[0])?;
        crate::tests::wait_for_writes(&mut app, &ctx);
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..3)?, b"ABC");
        assert_eq!(app.cache.used(), 6);
        Ok(())
    }
}
