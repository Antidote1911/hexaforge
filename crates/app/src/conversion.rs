use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, range_edit, tab::hex_string, theme::*};
use eframe::egui::*;
use hexaforge_core::{Snapshot, scratch::Cache};
use hexaforge_editor::text::{Bom, Conversion, Encoding, Ending, Stats};
use std::{io, ops::Range, time::Duration};

pub struct Form {
    snapshot: Snapshot,
    selection: Option<Range<u64>>,
    selected: bool,
    values: Conversion,
    replace: bool,
    replacement: String,
    last: Option<(Conversion, Range<u64>)>,
    job: Option<Job<Stats>>,
    stats: Option<Stats>,
    error: String,
    cache: Cache,
    budget: range_edit::Settings,
}
fn chooser(ui: &mut Ui, name: &str, value: &mut Encoding) {
    ui.label(small(name));
    crate::encodings::select(ui, name, 152., value);
}
impl Form {
    pub fn new(t: &Tab, cache: Cache, budget: range_edit::Settings) -> io::Result<Self> {
        let selection = t.cursor.selection(t.doc.len());
        let mut f = Self {
            snapshot: t.doc.snapshot().clone(),
            selected: selection.is_some(),
            selection,
            values: Conversion::default(),
            replace: false,
            replacement: "?".into(),
            last: None,
            job: None,
            stats: None,
            error: String::new(),
            cache,
            budget,
        };
        f.values.from = f.detect()?.unwrap_or({
            if t.text.visible {
                t.text.encoding
            } else {
                Encoding::Utf8
            }
        });
        Ok(f)
    }
    fn scope(&self) -> Range<u64> {
        if self.selected
            && let Some(r) = &self.selection
        {
            return r.clone();
        }
        0..self.snapshot.len()
    }
    fn detect(&self) -> io::Result<Option<Encoding>> {
        let r = self.scope();
        let data = self
            .snapshot
            .slice(r.start..r.start.saturating_add(4).min(r.end))?;
        Ok(Encoding::detect(&data))
    }
    fn update(&mut self) -> io::Result<()> {
        self.values.replace = if self.replace {
            let Some(c) = self.replacement.chars().next() else {
                return Err(io::Error::other(tr(
                    "Saisissez un caractère de remplacement",
                )));
            };
            Some(c)
        } else {
            None
        };
        let r = self.scope();
        let key = (self.values, r.clone());
        if self.last.as_ref() != Some(&key) {
            self.last = Some(key);
            self.error.clear();
            self.stats = None;
            let source = self.snapshot.clone();
            let values = self.values;
            self.job = Some(Job::named(tr("Aperçu du transcodage"), move |progress| {
                values.run(&source, r, &mut io::sink(), progress)
            }));
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(stats) => self.stats = Some(stats),
                Err(e) => self.error = e.to_string(),
            }
        }
        Ok(())
    }
    fn check(&self, t: &Tab) -> io::Result<&Stats> {
        if t.save.is_some() || !self.snapshot.same_root(t.doc.snapshot()) {
            return Err(io::Error::other(tr("La source a changé")));
        }
        let r = self.scope();
        let info = self
            .stats
            .as_ref()
            .filter(|_| self.last.as_ref() == Some(&(self.values, r.clone())))
            .ok_or_else(|| io::Error::other(tr("Aperçu indisponible")))?;
        t.doc
            .capabilities()
            .check_edit(r.end - r.start, info.bytes)?;
        (t.doc.len() - (r.end - r.start))
            .checked_add(info.bytes)
            .ok_or_else(|| io::Error::other(tr("Taille finale hors limites")))?;
        Ok(info)
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        let n = self.check(t)?.bytes;
        let r = self.scope();
        let values = self.values;
        let cache = self.cache.clone();
        let budget = self.budget.clone();
        budget.validate()?;
        let source = self.snapshot.clone();
        t.save = Some(Job::blocking(tr("Conversion du texte"), move |progress| {
            let block = cache.generate(n, budget.limit(), budget.directory.as_deref(), |out| {
                values.run(&source, r.clone(), out, progress)?;
                Ok(())
            })?;
            let whole = r == (0..source.len());
            let mut edit = range_edit::Edit::replacement(r, n, "Conversion de texte");
            if whole {
                edit.conversion = Some((values.from, values.to));
            }
            Ok(Completion::Edit { edit, block })
        }));
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 72.).clamp(470., 730.));
        ui.heading(tr("Convertir le texte"));
        let was_selected = self.selected;
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Appliquer à")));
            ui.add_enabled_ui(self.selection.is_some(), |ui| {
                ui.selectable_value(&mut self.selected, true, tr("Sélection"));
            });
            ui.selectable_value(&mut self.selected, false, tr("Document entier"));
            let r = self.scope();
            ui.label(mono(
                say!(
                    "0x{:08X}   ·   {} octets" => "0x{:08X}   ·   {} bytes",
                    t.base.display(r.start),
                    r.end - r.start
                ),
                colors().muted,
            ));
        });
        let detected = self.detect().ok().flatten();
        if self.selected != was_selected {
            self.values.from = detected.unwrap_or(if t.text.visible {
                t.text.encoding
            } else {
                Encoding::Utf8
            });
        }
        ui.separator();
        let v = &mut self.values;
        ui.horizontal_wrapped(|ui| {
            chooser(ui, "Source", &mut v.from);
            ui.label(mono("→", colors().muted));
            chooser(ui, "Destination", &mut v.to);
            ui.label(small(detected.map_or_else(
                || tr("Aucun BOM détecté").into(),
                |e| say!("BOM {} détecté" => "{} BOM detected", tr(e.name())),
            )));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(small("BOM"));
            for (policy, label) in [
                (Bom::Keep, tr("Conserver")),
                (Bom::Add, tr("Ajouter")),
                (Bom::Remove, tr("Retirer")),
            ] {
                ui.add_enabled_ui(policy != Bom::Add || !v.to.bom().is_empty(), |ui| {
                    ui.selectable_value(&mut v.bom, policy, label);
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Fins de ligne")));
            for (policy, label) in [
                (Ending::Keep, tr("Conserver")),
                (Ending::Lf, "LF"),
                (Ending::CrLf, "CRLF"),
                (Ending::Cr, "CR"),
                (Ending::Nel, "NEL"),
            ] {
                ui.selectable_value(&mut v.ending, policy, label);
            }
        });
        if v.to.bom().is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(small(tr("Caractères non représentables")));
                ui.selectable_value(&mut self.replace, false, tr("Refuser"));
                ui.selectable_value(&mut self.replace, true, tr("Remplacer par"));
                ui.add_enabled(
                    self.replace,
                    TextEdit::singleline(&mut self.replacement)
                        .char_limit(1)
                        .desired_width(40.),
                );
            });
        } else {
            self.replace = false;
        }
        ui.separator();
        let height = (ui.ctx().content_rect().height() - 300.).clamp(130., 235.);
        let mut enabled = false;
        ScrollArea::vertical()
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_height(height - 5.);
                if let Err(e) = self.update() {
                    ui.colored_label(colors().warning, e.to_string());
                    return;
                }
                if let Some(job) = self.job.as_ref() {
                    ui.label(tr("Vérification de la plage…"));
                    ui.add(ProgressBar::new(job.percent() as f32 / 100.).show_percentage());
                    ui.ctx().request_repaint_after(Duration::from_millis(32));
                    return;
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                    return;
                }
                let stats = match self.check(t) {
                    Ok(s) => s,
                    Err(e) => {
                        ui.colored_label(colors().warning, e.to_string());
                        return;
                    }
                };
                let r = self.scope();
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Aperçu").color(colors().accent).strong());
                    ui.label(mono(
                        format!("{} o  →  {} o", r.end - r.start, stats.bytes),
                        colors().text,
                    ));
                    ui.separator();
                    ui.label(small(format!(
                        "CRLF  {}    LF  {}    CR  {}    NEL  {}",
                        stats.crlf, stats.lf, stats.cr, stats.nel
                    )));
                    if stats.replacements > 0 {
                        ui.colored_label(
                            colors().warning,
                            say!("{} remplacement(s)" => "Replacements: {}", stats.replacements),
                        );
                    }
                });
                for (label, text, color) in [
                    (tr("Avant"), &stats.before, colors().muted),
                    (tr("Après"), &stats.after, colors().value),
                ] {
                    ui.label(small(label));
                    Frame::new()
                        .fill(colors().background)
                        .inner_margin(6.)
                        .corner_radius(3.)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            ui.add(Label::new(mono(text, color)).truncate())
                                .on_hover_text(mono(text, color));
                        });
                }
                ui.label(small(if stats.output_bom {
                    tr("Début du résultat avec BOM")
                } else {
                    tr("Début du résultat sans BOM")
                }));
                for row in stats.sample.chunks(16) {
                    ui.label(mono(hex_string(row), colors().text));
                }
                enabled = true;
            });
        enabled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use std::time::Instant;

    #[test]
    fn converts_only_selection_and_rejects_changes_during_preview() -> io::Result<()> {
        let bytes = b"\xff\xfe\xff\x00A\x00\r\x00\n\xff";
        let mut t = Tab {
            doc: Document::from_bytes(bytes.to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(1..9);
        let mut f = Form::new(&t, Cache::default(), Default::default())?;
        assert_eq!(f.values.from, Encoding::Utf16Be);
        f.values.ending = Ending::Lf;
        f.values.bom = Bom::Remove;
        let start = Instant::now();
        loop {
            f.update()?;
            if f.job.is_none() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::yield_now();
        }
        assert_eq!(f.check(&t)?.bytes, 2);
        f.apply(&mut t)?;
        loop {
            if let Some(res) = Job::poll(&mut t.save) {
                let Completion::Edit { edit, block } = res? else {
                    panic!()
                };
                edit.commit(&mut t, block)?;
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(3));
            std::thread::yield_now();
        }
        assert_eq!(t.doc.snapshot().slice(0..4)?, b"\xffA\n\xff");
        assert_eq!(t.cursor.selection(4), Some(1..3));
        assert!(f.apply(&mut t).is_err());
        t.history(false);
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, bytes);
        Ok(())
    }

    #[test]
    fn whole_document_encoding_follows_undo_redo_even_without_a_signature() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(b"abc".to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.toggle_text()?;
        let mut edit = range_edit::Edit::replacement(0..3, 6, "Conversion de texte");
        edit.conversion = Some((Encoding::Utf8, Encoding::Utf16Le));
        edit.commit(&mut t, Snapshot::bytes(Encoding::Utf16Le.bytes("abc")?))?;
        assert_eq!(t.text.encoding, Encoding::Utf16Le);
        t.history(false);
        assert_eq!(t.text.encoding, Encoding::Utf8);
        t.history(true);
        assert_eq!(t.text.encoding, Encoding::Utf16Le);
        Ok(())
    }
}
