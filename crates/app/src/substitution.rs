use crate::interface::say;
use crate::interface::tr;
use crate::{
    Tab,
    documents::Completion,
    job::Job,
    range_edit::Settings,
    tab::{Search, hex_string},
    theme::*,
};
use eframe::egui::*;
use hexaforge_core::{Snapshot, scratch::Cache};
use hexaforge_search::Substitutions;
use std::{io, sync::Arc};

pub struct Prepared {
    revision: u64,
    plan: Arc<Substitutions>,
    block: Snapshot,
}
pub struct Report {
    plan: Arc<Substitutions>,
    original: Snapshot,
    current: u64,
    page: u64,
    scroll: bool,
}
impl Search {
    pub fn replacement_bytes(&self, big: bool) -> io::Result<Vec<u8>> {
        let mut bytes = self
            .settings
            .resolve(&self.query, big)
            .0
            .replacement(&self.replacement, big)?;
        if self.pad {
            if bytes.len() as u64 > self.width {
                return Err(io::Error::other(tr(
                    "Le remplacement dépasse la taille du motif",
                )));
            }
            bytes.resize(self.width as usize, 0);
        }
        Ok(bytes)
    }
}
impl Tab {
    pub fn replace_all(&mut self, cache: Cache, settings: Settings) -> io::Result<()> {
        self.invalidate();
        if self.save.is_some() || !self.doc.capabilities().editable() {
            return Err(io::Error::other(tr("Modification indisponible")));
        }
        let s = &self.search;
        if s.hits.is_empty() || s.hits.len() != s.hits.total() {
            return Err(io::Error::other(tr(
                "Relancez la recherche sans limite de résultats",
            )));
        }
        let value = s.replacement_bytes(self.big)?;
        let width = s.width;
        let backwards = s.options.upwards;
        let hits = s.hits.clone();
        let choice = s.included.clone();
        let source = self.doc.snapshot().clone();
        let revision = self.doc.revision();
        settings.validate()?;
        self.save = Some(Job::blocking(
            tr("Remplacement des octets"),
            move |progress| {
                let part = |n: u64, total: u64| ((n as u128 * 50) / total.max(1) as u128) as u64;
                let plan = Substitutions::selected(
                    &hits,
                    width,
                    value.len() as u64,
                    source.len(),
                    backwards,
                    &choice,
                    |n, total| progress(part(n, total), 100),
                )?;
                let block = plan.prepare(
                    &source,
                    value,
                    &cache,
                    settings.limit(),
                    settings.directory.as_deref(),
                    |n, total| progress(50 + part(n, total), 100),
                )?;
                if !progress(100, 100) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Remplacement annulé"),
                    ));
                }
                Ok(Completion::Substituted(Prepared {
                    revision,
                    plan: Arc::new(plan),
                    block,
                }))
            },
        ));
        Ok(())
    }

    pub fn replace_and_move(&mut self, backwards: bool) -> io::Result<()> {
        let s = &self.search;
        let mut scope = s.scope.clone();
        let before = s.width;
        self.replace_match()?;
        let pos = self.cursor.pos;
        let after = self
            .cursor
            .selection(self.doc.len())
            .map_or(0, |r| r.end - r.start);
        if let Some(span) = scope.as_mut() {
            span.end = span.end - before + after;
        }
        self.search.scope = scope;
        self.start_search()?;
        self.search.resume = Some((pos, after, backwards));
        Ok(())
    }
}
impl Prepared {
    pub fn commit(self, t: &mut Tab) -> io::Result<()> {
        if self.revision != t.doc.revision() {
            return Err(io::Error::other(tr(
                "Document modifié pendant le remplacement",
            )));
        }
        let original = t.doc.snapshot().clone();
        let plan = self.plan;
        t.doc.replace_mapped(
            plan.range(),
            self.block,
            tr("Tout remplacer"),
            Some(plan.clone()),
        )?;
        t.invalidate();
        t.search.clear();
        let current = if plan.backwards { plan.count() - 1 } else { 0 };
        let pos = plan.offsets(current).unwrap().1;
        t.cursor.select(pos..pos + plan.after);
        t.search.report = Some(Report {
            plan,
            original,
            current,
            page: current / Search::ROWS_PER_PAGE,
            scroll: true,
        });
        Ok(())
    }
}
pub fn show(ui: &mut Ui, t: &mut Tab) {
    let Some(report) = &mut t.search.report else {
        return;
    };
    let plan = &report.plan;
    let mut close = false;
    const PAGE: u64 = Search::ROWS_PER_PAGE;
    let pages = plan.count().div_ceil(PAGE);
    ui.horizontal_wrapped(|ui| {
        ui.strong("Substitutions");
        ui.label(mono(format!("{}", plan.count()), colors().value));
        ui.label(small(say!(
            "{} à {} octets par occurrence" => "{} → {} bytes per match",
            plan.before, plan.after
        )));
        if pages > 1 {
            let mut page = report.page + 1;
            ui.label(tr("Page"));
            ui.add(
                DragValue::new(&mut page)
                    .range(1..=pages)
                    .update_while_editing(false),
            );
            ui.label(small(format!("/ {pages}")));
            report.page = page - 1;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            close = ui.button(tr("Fermer")).clicked();
        });
    });
    let base = report.page * PAGE;
    let rows = (plan.count() - base).min(PAGE) as usize;
    let mut list = ScrollArea::vertical().id_salt(("substitutions", report.page));
    let height = ui.spacing().interact_size.y;
    if std::mem::take(&mut report.scroll) {
        list = list.vertical_scroll_offset(
            (report.current % PAGE) as f32 * (height + ui.spacing().item_spacing.y),
        );
    }
    let bytes = |source: &Snapshot, offset, width: u64| {
        if width == 0 {
            return tr("Supprimé").to_string();
        }
        source
            .slice(offset..offset + width.min(8))
            .map(|data| format!("{}{}", hex_string(&data), if width > 8 { "…" } else { "" }))
            .unwrap_or_else(|_| tr("Indisponible").into())
    };
    list.show_rows(ui, height, rows, |ui, visible| {
        for row in visible {
            let rank = base + row as u64;
            let (old, new) = plan.offsets(rank).unwrap();
            let text = format!(
                "{:>5}   0x{:08X}   {:<24}  →   0x{:08X}   {}",
                rank + 1,
                t.base.display(old),
                bytes(&report.original, old, plan.before),
                t.base.display(new),
                bytes(t.doc.snapshot(), new, plan.after)
            );
            if ui
                .add(
                    Button::selectable(
                        rank == report.current,
                        mono(
                            text,
                            if rank == report.current {
                                colors().accent
                            } else {
                                colors().text
                            },
                        ),
                    )
                    .truncate(),
                )
                .clicked()
            {
                report.current = rank;
                t.cursor.select(new..new + plan.after);
                t.reason = Some("Substitution");
            }
        }
    });
    if close {
        t.search.report = None;
    }
}
pub fn pick_all(ui: &mut Ui, picks: &mut hexaforge_search::Selection, total: u64) {
    ui.label(mono(
        format!("{} / {total}", picks.count(total)),
        colors().value,
    ))
    .on_hover_text(tr(
        "Occurrences retenues avant résolution des chevauchements",
    ));
    if ui.button(tr("Tout cocher")).clicked() {
        picks.all(true);
    }
    if ui.button(tr("Décocher")).clicked() {
        picks.all(false);
    }
    if ui.button(tr("Inverser")).clicked() {
        picks.invert();
    }
}
pub fn pick(ui: &mut Ui, picks: &mut hexaforge_search::Selection, rank: u64) {
    let mut selected = picks.contains(rank);
    if ui
        .checkbox(&mut selected, "")
        .on_hover_text(tr("Inclure cette occurrence dans le remplacement"))
        .changed()
    {
        picks.toggle(rank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use std::time::{Duration, Instant};
    fn wait(t: &mut Tab) -> io::Result<()> {
        let start = Instant::now();
        while t.search.job.is_some() || t.save.is_some() {
            assert!(start.elapsed() < Duration::from_secs(3));
            t.poll()?;
            if let Some(result) = Job::poll(&mut t.save) {
                let Completion::Substituted(sub) = result? else {
                    panic!()
                };
                sub.commit(t)?;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
    #[test]
    fn padding_navigation_scope_and_one_step_undo() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(b"AB AB AB AB".to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.search.query = "AB".into();
        t.search.settings.mode = crate::query::Mode::Text;
        t.search.within = true;
        t.cursor.select(3..11);
        t.start_search()?;
        wait(&mut t)?;
        t.search.pad = true;
        t.search.replacement = "ABC".into();
        assert!(t.replace_match().is_err());
        t.search.replacement = "Z".into();
        t.replace_and_move(false)?;
        wait(&mut t)?;
        assert_eq!(t.cursor.pos, 6);
        assert_eq!(t.doc.snapshot().slice(3..5)?, b"Z\0");
        t.search.pad = false;
        t.search.replacement = "CDE".into();
        t.replace_all(Cache::default(), Settings::default())?;
        wait(&mut t)?;
        assert_eq!(t.search.report.as_ref().unwrap().plan.count(), 2);
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, b"AB Z\0 CDE CDE");
        t.history(false);
        t.invalidate();
        assert!(t.search.report.is_none());
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, b"AB Z\0 AB AB");
        Ok(())
    }

    #[test]
    fn choosing_non_adjacent_rows_precedes_overlap_resolution() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(b"aaaaaaa".to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.search.query = "aa".into();
        t.search.settings.mode = crate::query::Mode::Text;
        t.search.replacement = "Q".into();
        t.start_search()?;
        wait(&mut t)?;
        t.search.included.all(false);
        t.search.included.toggle(1);
        t.search.included.toggle(4);
        t.search.jump(&mut t.cursor, 0);
        assert!(t.replace_match().is_err());
        t.replace_all(Cache::default(), Settings::default())?;
        wait(&mut t)?;
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, b"aQaQa");
        assert_eq!(t.search.report.as_ref().unwrap().plan.count(), 2);
        t.history(false);
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, b"aaaaaaa");
        Ok(())
    }
}
