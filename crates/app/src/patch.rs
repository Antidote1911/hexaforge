use crate::interface::say;
use crate::interface::tr;
use crate::{
    App, Dialog, Tab, documents::Completion, job::Job, tab::hex_string, theme::*, timeline::TabId,
};
use eframe::egui::*;
use hexaforge_core::{
    Output, Snapshot,
    patch::{self, Format, Plan},
    scratch::Input,
};
use std::{io, ops::Range, path::PathBuf, time::Duration};

pub struct Form {
    raw: bool,
    target: TabId,
    file: PathBuf,
    job: Option<Job<Plan>>,
    plan: Option<Plan>,
    error: String,
}

impl App {
    pub fn import_patch(&mut self, raw: bool) -> io::Result<()> {
        let picker = if raw {
            crate::locations::Modified
                .dialog()
                .set_title(tr("Choisir un fichier modifié de même taille"))
        } else {
            crate::locations::Patch
                .dialog()
                .set_title(tr("Ouvrir un correctif binaire"))
                .add_filter(tr("Correctifs IPS ou IPS32"), &["ips", "ips32"])
                .add_filter(tr("Tous les fichiers"), &["*"])
        };
        if let Some(path) = picker.pick_file() {
            self.prepare_patch(path, raw)?;
        }
        Ok(())
    }
    fn prepare_patch(&mut self, path: PathBuf, raw: bool) -> io::Result<()> {
        let t = &self.tabs[self.active];
        if t.save.is_some() || !t.doc.capabilities().editable() {
            return Err(io::Error::other(tr(
                "Document indisponible pour la modification",
            )));
        }
        let source = t.doc.snapshot().clone();
        let cache = self.cache.clone();
        let settings = self.files.options().cache.clone();
        settings.validate()?;
        let file = path.clone();
        let job = Job::named(tr("Lecture d’un correctif"), move |progress| {
            if raw && std::fs::metadata(&path)?.len() != source.len() {
                return Err(io::Error::other(tr(
                    "Le fichier modifié doit avoir la même taille que le document actif",
                )));
            }
            let scale = |n: u64, total: u64| ((n as u128 * 5000) / total.max(1) as u128) as u64;
            let block = cache.stage(
                Input::File(&path),
                settings.limit(),
                settings.directory.as_deref(),
                |n, total| progress(scale(n, total), 10000),
            )?;
            let mut work = |n, total| progress(5000 + scale(n, total), 10000);
            if raw {
                Plan::modified(&source, &block, &mut work)
            } else {
                Plan::decode(&source, &block, &mut work)
            }
        });
        self.prompt = Some(
            Dialog::Patch(Box::new(Form {
                raw,
                target: t.id,
                file,
                job: Some(job),
                plan: None,
                error: String::new(),
            }))
            .into(),
        );
        Ok(())
    }
    pub fn export_patch(&mut self, fmt: Format) -> io::Result<()> {
        let ext = fmt.name().to_ascii_lowercase();
        let name = self.tabs[self.active].title();
        if let Some(dest) = crate::locations::ExportPatch
            .dialog()
            .set_file_name(format!("{name}.{ext}"))
            .add_filter(fmt.name(), &[&ext])
            .save_file()
        {
            self.write_patch(dest, fmt)?;
        }
        Ok(())
    }
    fn write_patch(&mut self, path: PathBuf, fmt: Format) -> io::Result<()> {
        let t = &self.tabs[self.active];
        if t.save.is_some() || !t.doc.capabilities().save_as {
            return Err(io::Error::other(tr("Export indisponible sur cette source")));
        }
        if let Ok(p) = path.canonicalize()
            && self.tabs.iter().any(|t| t.source_path() == Some(&p))
        {
            return Err(io::Error::other(tr(
                "Choisissez une destination qui n’est pas déjà ouverte",
            )));
        }
        let output = Output::new(&path)?;
        let source = t.doc.saved().clone();
        let target = t.doc.snapshot().clone();
        let backup = self.files.options().backup();
        let preserve = self.files.options().preserve_time;
        self.tabs[self.active].save = Some(Job::blocking(
            tr("Export d’un correctif"),
            move |progress| {
                let backup =
                    output.write(backup.as_ref(), preserve, progress, |out, progress| {
                        patch::encode(fmt, &source, &target, out, progress)
                    })?;
                Ok(Completion::Exported { path, backup })
            },
        ));
        Ok(())
    }
}
fn preview(s: &Snapshot, r: &Range<u64>) -> String {
    let end = r.end.min(s.len());
    if end <= r.start {
        return "—".into();
    }
    let stop = end.min(r.start.saturating_add(8));
    let Ok(data) = s.slice(r.start..stop) else {
        return tr("Lecture impossible").into();
    };
    let mut text = hex_string(&data);
    if end > stop {
        text.push_str(" …");
    }
    text
}
impl Form {
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 72.).clamp(390., 820.));
        ui.heading(if self.raw {
            "Importer les différences"
        } else {
            tr("Appliquer un correctif")
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Source")));
            ui.label(self.file.file_name().unwrap_or_default().to_string_lossy())
                .on_hover_text(self.file.display().to_string());
            ui.separator();
            ui.label(small("Destination"));
            ui.label(RichText::new(t.title()).color(colors().accent));
        });
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(plan) => self.plan = Some(plan),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(job) = self.job.as_ref() {
            ui.label(tr("Préparation de l’aperçu…"));
            ui.add(ProgressBar::new(job.percent() as f32 / 100.).show_percentage());
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            return false;
        }
        let Some(plan) = &self.plan else {
            ui.colored_label(colors().warning, &self.error);
            return false;
        };
        let count = plan.ranges().len();
        let before = plan.original().len();
        let after = plan.result().len();
        let delta = after as i128 - before as i128;
        ui.add_space(5.);
        Frame::new()
            .fill(colors().surface)
            .inner_margin(9.)
            .corner_radius(4.)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(plan.format().map_or(tr("Binaire"), Format::name))
                            .color(colors().value)
                            .strong(),
                    );
                    ui.separator();
                    ui.label(say!("{count} plage{}" => "{count} range{}", if count > 1 { "s" } else { "" }));
                    if plan.format().is_some() {
                        ui.label(small(say!("{} enreg." => "{} rec.", plan.records())));
                    }
                    ui.separator();
                    ui.label(mono(format!("{before} o  →  {after} o"), colors().text));
                    ui.label(mono(
                        format!("({delta:+} o)"),
                        if delta == 0 {
                            colors().muted
                        } else {
                            colors().warning
                        },
                    ));
                });
            });
        if count == 0 {
            ui.label(tr("Aucune plage à appliquer."));
            return false;
        }
        ui.add_space(5.);
        let height = (ui.ctx().content_rect().height() * 0.43).clamp(105., 365.);
        ScrollArea::horizontal().id_salt("patch-x").show(ui, |ui| {
            ui.set_min_width(775.);
            let header = |ui: &mut Ui| {
                ui.horizontal(|ui| {
                    for (n, title) in [
                        (165., tr("Début")),
                        (115., tr("Longueur")),
                        (238., tr("Avant")),
                        (225., tr("Après")),
                    ] {
                        ui.add_sized([n, 21.], Label::new(small(title)).halign(Align::Min));
                    }
                });
            };
            header(ui);
            ScrollArea::vertical()
                .id_salt("patch-y")
                .max_height(height)
                .show_rows(ui, 24., count, |ui, range| {
                    for i in range {
                        let r = &plan.ranges()[i];
                        ui.horizontal(|ui| {
                            for (n, text, color) in [
                                (165., format!("0x{:08X}", r.start), colors().accent),
                                (115., (r.end - r.start).to_string(), colors().muted),
                                (238., preview(plan.original(), r), colors().text),
                                (225., preview(plan.result(), r), colors().value),
                            ] {
                                ui.add_sized(
                                    [n, 24.],
                                    Label::new(mono(text, color)).halign(Align::Min).truncate(),
                                );
                            }
                        });
                    }
                });
        });
        ui.separator();
        if let Err(e) = plan.validate(&t.doc) {
            ui.colored_label(colors().warning, e.to_string());
            return false;
        }
        if !self.raw {
            ui.colored_label(colors().warning,tr("Le format ne vérifie pas l’identité du fichier d’origine. Vérifiez la destination."));
        }
        ui.label(small(tr(
            "La modification se fait dans l’onglet. Une seule annulation restaure tous les octets.",
        )));
        true
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        if t.id != self.target || t.save.is_some() {
            return Err(io::Error::other(tr(
                "Le document cible n’est plus disponible",
            )));
        }
        let plan = self
            .plan
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Aperçu indisponible")))?;
        plan.apply(&mut t.doc)?;
        if let Some(r) = plan.ranges().first() {
            let end = r.end.min(t.doc.len());
            t.cursor.select(r.start.min(end)..end);
            t.reason = Some(tr("Correctif"));
            t.invalidate();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use std::{fs, time::Instant};

    fn finish<T: Send + 'static>(mut job: Job<T>) -> io::Result<T> {
        let now = Instant::now();
        loop {
            if let Some(result) = job.finished() {
                return result;
            }
            assert!(now.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
    }

    #[test]
    fn staged_source_is_immutable_and_export_uses_saved_baseline() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("modifie.bin");
        let p = dir.path().join("sortie.ips32");
        fs::write(&path, b"aZcdeF")?;
        let mut app = App::new(&Context::default());
        app.tabs[0].doc = Document::from_bytes(b"abcdef".to_vec(), Access::Resizable);
        app.prepare_patch(path.clone(), true)?;
        let Dialog::Patch(mut form) = app.prompt.take().unwrap().dialog else {
            panic!()
        };
        form.plan = Some(finish(form.job.take().unwrap())?);
        fs::write(&path, b"xxxxxx")?;
        assert_eq!(app.tabs[0].doc.history_index(), 0);
        form.apply(&mut app.tabs[0])?;
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..6)?, b"aZcdeF");
        assert_eq!(app.tabs[0].cursor.selection(6), Some(1..2));
        app.write_patch(p.clone(), Format::Ips32)?;
        finish(app.tabs[0].save.take().unwrap())?;
        assert!(app.tabs[0].doc.dirty());
        app.tabs[0].history(false);
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..6)?, b"abcdef");
        app.prepare_patch(p, false)?;
        let Dialog::Patch(mut form) = app.prompt.take().unwrap().dialog else {
            panic!()
        };
        form.plan = Some(finish(form.job.take().unwrap())?);
        assert_eq!(form.plan.as_ref().unwrap().format(), Some(Format::Ips32));
        form.apply(&mut app.tabs[0])?;
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..6)?, b"aZcdeF");
        assert_eq!(app.tabs[0].doc.history_index(), 1);
        Ok(())
    }
}
