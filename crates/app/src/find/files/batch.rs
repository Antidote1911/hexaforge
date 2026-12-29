use super::scan::{Report, Row, Source};
use crate::interface::say;
use crate::interface::tr;
use crate::{
    App, Tab, opening::Opening, range_edit::Settings, tab::hex_string, theme::*, timeline::TabId,
};
use eframe::egui::*;
use hexaforge_core::{Document, Snapshot, scratch::Cache};
use hexaforge_search::Substitutions;
use std::{io, sync::Arc};

const LABEL: &str = "Remplacement multifichier";
const MAX_DOCUMENTS: usize = 128;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

pub(super) struct Preview {
    files: Vec<Item>,
    replacement: String,
}
struct Item {
    path: String,
    checked: bool,
    change: io::Result<Change>,
}
struct Change {
    source: Source,
    closed: Option<Document>,
    plan: Arc<Substitutions>,
    block: Snapshot,
    sample: String,
}
struct Checkpoint {
    id: TabId,
    index: usize,
    revision: u64,
    after: Snapshot,
}
struct Outcome {
    path: String,
    status: String,
    checkpoint: Option<Checkpoint>,
}
pub(super) struct Log(Vec<Outcome>);

fn stale() -> io::Error {
    io::Error::other(tr("Document modifié ou fermé. Relancez la recherche."))
}
fn check(progress: Progress<'_>, n: u64, total: u64) -> io::Result<()> {
    if progress(n, total) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Préparation annulée"),
        ))
    }
}

pub(super) struct Options {
    pub cache: Cache,
    pub settings: Settings,
    pub opening: Opening,
    pub replacement: String,
}
impl Options {
    pub fn prepare(self, report: &Report, progress: Progress<'_>) -> io::Result<Preview> {
        if report.imported || report.total == 0 || u128::from(report.listed) != report.total {
            return Err(io::Error::other(tr(
                "Relancez la recherche avec une liste complète d’adresses",
            )));
        }
        if report.found > MAX_DOCUMENTS {
            return Err(io::Error::other(tr(
                "Plus de 128 fichiers avec résultats. Affinez le périmètre du lot.",
            )));
        }
        self.settings.validate()?;
        let spec = &report.spec;
        let settings = spec.settings.resolve(&spec.input, spec.big).0;
        if settings.approximate() {
            return Err(io::Error::other(tr(
                "Le remplacement en lot exige une similitude de 100 %",
            )));
        }
        let value = settings.replacement(&self.replacement, spec.big)?;
        let mut files = Vec::new();
        for row in &report.rows {
            if row.hits.is_empty() {
                continue;
            }
            let i = files.len() as u64;
            check(progress, i, report.found as u64)?;
            let change = self.prepare_one(row, report.width, &value, &mut |n, total| {
                progress(
                    i * 1000 + (u128::from(n) * 1000 / u128::from(total.max(1))) as u64,
                    report.found as u64 * 1000,
                )
            });
            if change
                .as_ref()
                .is_err_and(|e| e.kind() == io::ErrorKind::Interrupted)
            {
                return Err(change.err().unwrap());
            }
            files.push(Item {
                path: row.source.label(),
                checked: change.is_ok(),
                change,
            });
        }
        check(progress, 1, 1)?;
        Ok(Preview {
            files,
            replacement: if value.is_empty() {
                tr("Supprimer").into()
            } else {
                sample(&value)
            },
        })
    }
    fn prepare_one(
        &self,
        row: &Row,
        width: u64,
        value: &[u8],
        progress: Progress<'_>,
    ) -> io::Result<Change> {
        let source = row.source.clone();
        let mut closed = None;
        let data = if let Some(live) = &source.live {
            if !live.editable || source.mapped.is_some() {
                return Err(io::Error::other(tr("Onglet en lecture seule ou mappé")));
            }
            live.data.clone()
        } else {
            if source.mapped.is_some() {
                return Err(io::Error::other(tr(
                    "Image mappée exclue du remplacement en lot",
                )));
            }
            source.check_disk()?;
            let path = source.path.as_deref().ok_or_else(stale)?;
            let doc = Document::open(path)?;
            if self.opening.locked_for(path)? || !doc.capabilities().editable() {
                return Err(io::Error::other(tr("Fichier en lecture seule")));
            }
            let data = doc.snapshot().clone();
            closed = Some(doc);
            data
        };
        let plan = Substitutions::plan(
            &row.hits,
            width,
            value.len() as u64,
            data.len(),
            false,
            |n, total| progress(n, total.max(1) * 2),
        )?;
        let first = plan.offsets(0).unwrap().0;
        let example = data.slice(first..first + width.min(16))?;
        let sample = format!(
            "0x{first:X}   {}{}",
            hex_string(&example),
            if width > 16 { "…" } else { "" }
        );
        let block = plan.prepare(
            &data,
            value.to_vec(),
            &self.cache,
            self.settings.limit(),
            self.settings.directory.as_deref(),
            |n, total| progress(total + n, total.max(1) * 2),
        )?;
        source.check_disk()?;
        Ok(Change {
            source,
            closed,
            plan: Arc::new(plan),
            block,
            sample,
        })
    }
}
fn sample(bytes: &[u8]) -> String {
    let mut result = hex_string(&bytes[..bytes.len().min(16)]);
    if bytes.len() > 16 {
        result.push('…');
    }
    result
}
impl Change {
    fn apply(self, app: &mut App) -> io::Result<(u64, Option<Checkpoint>)> {
        self.source.check_disk()?;
        let mut created = None;
        let t = if let Some(live) = self.source.live {
            app.tabs
                .iter_mut()
                .find(|t| {
                    t.id == live.id
                        && t.doc.revision() == live.revision
                        && t.doc.snapshot().same_root(&live.data)
                })
                .ok_or_else(stale)?
        } else {
            let path = self.source.path.as_deref().ok_or_else(stale)?;
            if let Some(i) = app.tabs.iter().position(|t| t.doc.path() == Some(path)) {
                if app.tabs[i].doc.dirty() {
                    return Err(stale());
                }
                &mut app.tabs[i]
            } else {
                let opening = app.files.options().opening;
                if opening.locked_for(path)? {
                    return Err(io::Error::other(tr("Fichier en lecture seule")));
                }
                created.insert(Tab {
                    doc: self.closed.ok_or_else(stale)?,
                    opening,
                    ..Default::default()
                })
            }
        };
        if t.save.is_some()
            || t.doc.changed_on_disk()
            || t.doc.locked()
            || t.cursor.high.is_some()
            || !t.cursor.digits.is_empty()
        {
            return Err(io::Error::other(tr(
                "Onglet occupé, verrouillé ou modifié sur disque",
            )));
        }
        let revision = t.doc.revision();
        t.doc.replace_mapped(
            self.plan.range(),
            self.block,
            LABEL,
            Some(self.plan.clone()),
        )?;
        if t.doc.revision() == revision {
            return Ok((0, None));
        }
        let at = self.plan.offsets(0).unwrap().1;
        t.clear_columns();
        t.cursor.select(at..at + self.plan.after);
        t.reason = Some(LABEL);
        t.invalidate();
        let checkpoint = Checkpoint {
            id: t.id,
            index: t.doc.history_index(),
            revision: t.doc.revision(),
            after: t.doc.snapshot().clone(),
        };
        if let Some(tab) = created {
            app.add_tab(tab);
        }
        Ok((self.plan.count(), Some(checkpoint)))
    }
}
impl Preview {
    pub fn show(&mut self, ui: &mut Ui) -> (bool, bool) {
        let n = self.files.iter().filter(|f| f.checked).count();
        let mut apply = false;
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Aperçu par fichier"));
            ui.label(mono(format!("→ {}", self.replacement), colors().value));
            if ui.button(tr("Tous")).clicked() {
                for f in &mut self.files {
                    f.checked = f.change.is_ok();
                }
            }
            if ui.button(tr("Aucun")).clicked() {
                for f in &mut self.files {
                    f.checked = false;
                }
            }
        });
        ui.label(tr(
            "Une opération annulable par onglet. Aucun fichier ne sera enregistré automatiquement.",
        ));
        ui.label(small(tr("Nombre de remplacements sans chevauchement, première adresse et octets avant modification.")));
        ScrollArea::vertical()
            .id_salt("batch-preview")
            .max_height(280.)
            .show(ui, |ui| {
                for file in &mut self.files {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.add_enabled(
                            file.change.is_ok(),
                            Checkbox::without_text(&mut file.checked),
                        );
                        ui.add(Label::new(&file.path).truncate())
                            .on_hover_text(&file.path);
                    });
                    match &file.change {
                        Ok(change) => {
                            let delta = (i128::from(change.plan.after)
                                - i128::from(change.plan.before))
                                * i128::from(change.plan.count());
                            ui.label(mono(
                                say!(
                                    "     {} remplacement{}   {delta:+} o    {}" => "     {} replacement{}   {delta:+} B    {}",
                                    change.plan.count(),
                                    if change.plan.count() > 1 { "s" } else { "" },
                                    change.sample
                                ),
                                colors().accent,
                            ));
                        }
                        Err(e) => {
                            ui.colored_label(colors().warning, e.to_string());
                        }
                    }
                }
            });
        ui.horizontal(|ui| {
            apply = ui
                .add_enabled(
                    n > 0,
                    Button::new(say!(
                        "Appliquer dans {n} onglet{}" => "Apply to {n} tab{}",
                        if n > 1 { "s" } else { "" }
                    ))
                    .fill(colors().selection),
                )
                .clicked();
            back = ui.button(tr("Retour aux résultats")).clicked();
        });
        (apply, back)
    }
    pub fn apply(self, app: &mut App) -> Log {
        Log(self
            .files
            .into_iter()
            .map(|item| {
                let (status, checkpoint) = match item.change {
                    Err(e) => (e.to_string(), None),
                    Ok(_) if !item.checked => (tr("Exclu").into(), None),
                    Ok(c) => match c.apply(app) {
                        Ok((0, _)) => (tr("Octets inchangés").into(), None),
                        Ok((n, point)) => (
                            say!(
                                "{n} remplacement{} en mémoire" => "{n} replacement{} in memory",
                                if n > 1 { "s" } else { "" }
                            ),
                            point,
                        ),
                        Err(e) => (e.to_string(), None),
                    },
                };
                Outcome {
                    path: item.path,
                    status,
                    checkpoint,
                }
            })
            .collect())
    }
}
impl Log {
    pub fn restore(&mut self, tabs: &mut [Tab]) {
        for outcome in &mut self.0 {
            let Some(point) = &outcome.checkpoint else {
                continue;
            };
            let Some(t) = tabs.iter_mut().find(|t| t.id == point.id) else {
                outcome.status = tr("Onglet fermé, restauration indisponible").into();
                continue;
            };
            if t.save.is_some()
                || t.doc.locked()
                || t.cursor.high.is_some()
                || !t.cursor.digits.is_empty()
            {
                outcome.status = tr("Onglet occupé ou verrouillé").into();
                continue;
            }
            if t.doc.revision() != point.revision
                || t.doc.history_index() != point.index
                || !t.doc.snapshot().same_root(&point.after)
                || t.doc.undo_edit().is_none_or(|edit| edit.label != LABEL)
            {
                outcome.status = tr("La version active a changé. Restauration ignorée.").into();
                continue;
            }
            t.clear_columns();
            t.history(false);
            t.invalidate();
            outcome.status = tr("Restauré en mémoire").into();
            outcome.checkpoint = None;
        }
    }
    pub fn show(&mut self, ui: &mut Ui, tabs: &mut [Tab]) -> bool {
        let mut close = false;
        let pending = self.0.iter().filter(|r| r.checkpoint.is_some()).count();
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Bilan du lot"));
            if ui
                .add_enabled(
                    pending > 0,
                    Button::new(
                        say!("Restaurer le lot ({pending})" => "Restore batch ({pending})"),
                    ),
                )
                .clicked()
            {
                self.restore(tabs);
            }
            close = ui
                .button(tr("Fermer le bilan"))
                .on_hover_text(tr(
                    "La restauration groupée sera fermée. Chaque onglet garde son historique.",
                ))
                .clicked();
        });
        ui.label(small(tr(
            "Les fichiers sur disque restent inchangés jusqu’à l’enregistrement de chaque onglet.",
        )));
        ScrollArea::vertical()
            .id_salt("batch-report")
            .max_height(300.)
            .show(ui, |ui| {
                for r in &self.0 {
                    ui.separator();
                    ui.add(Label::new(&r.path).truncate())
                        .on_hover_text(&r.path);
                    ui.label(small(&r.status));
                }
            });
        close
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::files::scan::{self, Scope, Spec};
    use std::{fs, path::Path};
    fn options() -> Options {
        Options {
            cache: Cache::default(),
            settings: Settings::default(),
            opening: Opening::default(),
            replacement: "42".into(),
        }
    }
    fn report(app: &App, dir: &Path) -> io::Result<Report> {
        scan::run(
            Spec {
                scope: Scope::Directory,
                directory: dir.to_owned(),
                masks: "*.bin".into(),
                input: "41 41".into(),
                ..Spec::default()
            },
            app.tabs.iter().map(Source::from_tab).collect(),
            None,
            &mut |_, _| true,
        )
    }
    fn content(t: &Tab) -> Vec<u8> {
        t.doc.snapshot().slice(0..t.doc.len()).unwrap()
    }

    #[test]
    fn preview_open_and_closed_sources_then_rollback_crossing_a_save() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let a = dir.path().join("a.bin");
        let b = dir.path().join("b.bin");
        fs::write(&a, b"AAAA")?;
        fs::write(&b, b"zzzAAA")?;
        let mut app = App::new(&Context::default());
        app.tabs[0].doc = Document::open(&a)?;
        app.tabs[0].doc.replace(0..0, b"!".to_vec(), "Préfixe")?;
        let r = report(&app, dir.path())?;
        let preview = options().prepare(&r, &mut |_, _| true)?;
        assert_eq!(preview.files.len(), 2);
        assert_eq!(preview.files[0].change.as_ref().unwrap().plan.count(), 2);
        assert_eq!(content(&app.tabs[0]), b"!AAAA");
        let mut log = preview.apply(&mut app);
        assert!(log.0.iter().all(|r| r.checkpoint.is_some()));
        assert_eq!(content(&app.tabs[0]), b"!BB");
        assert_eq!(content(&app.tabs[1]), b"zzzBA");
        assert_eq!(fs::read(&a)?, b"AAAA");
        assert_eq!(fs::read(&b)?, b"zzzAAA");
        let saved = app.tabs[1].doc.save_plan(&b)?.run(|_, _| true)?;
        app.tabs[1].doc.finish_save(saved);
        log.restore(&mut app.tabs);
        assert!(log.0.iter().all(|r| r.checkpoint.is_none()));
        assert_eq!(content(&app.tabs[0]), b"!AAAA");
        assert_eq!(content(&app.tabs[1]), b"zzzAAA");
        assert!(app.tabs.iter().all(|t| t.doc.dirty()));
        assert_eq!(fs::read(&b)?, b"zzzBA");
        Ok(())
    }

    #[test]
    fn changing_an_open_or_closed_file_after_preview_never_overwrites_it() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let a = dir.path().join("a.bin");
        let b = dir.path().join("b.bin");
        fs::write(&a, b"AA")?;
        fs::write(&b, b"AA")?;
        let mut app = App::new(&Context::default());
        app.tabs[0].doc = Document::open(&a)?;
        let r = report(&app, dir.path())?;
        let preview = options().prepare(&r, &mut |_, _| true)?;
        app.tabs[0]
            .doc
            .replace(0..2, b"edit".to_vec(), "Modification")?;
        fs::write(&b, b"external")?;
        let log = preview.apply(&mut app);
        assert!(log.0.iter().all(|r| r.checkpoint.is_none()));
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(content(&app.tabs[0]), b"edit");
        assert_eq!(fs::read(&b)?, b"external");
        Ok(())
    }

    #[test]
    fn restore_skips_newer_edits_and_unchecked_files_are_untouched() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        for file in ["a.bin", "b.bin"] {
            fs::write(dir.path().join(file), b"AA")?;
        }
        let mut app = App::new(&Context::default());
        let mut r = report(&app, dir.path())?;
        let mut preview = options().prepare(&r, &mut |_, _| true)?;
        preview.files[0].checked = false;
        let mut log = preview.apply(&mut app);
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(content(&app.tabs[0]), b"B");
        app.tabs[0]
            .doc
            .replace(0..1, b"edit".to_vec(), "Modification")?;
        log.restore(&mut app.tabs);
        assert_eq!(content(&app.tabs[0]), b"edit");
        assert!(log.0[1].checkpoint.is_some());
        app.tabs[0].doc.undo();
        log.restore(&mut app.tabs);
        assert_eq!(content(&app.tabs[0]), b"AA");
        r.imported = true;
        assert!(options().prepare(&r, &mut |_, _| true).is_err());
        Ok(())
    }
}
