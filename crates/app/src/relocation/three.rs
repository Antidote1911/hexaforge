//! Trois versions côte à côte, aux mêmes adresses.
use super::panel::{arrows, line};
use super::view::tint;
use super::*;
use crate::{comparison::Scroll, theme::*, widgets};
use eframe::egui::*;
use hexaforge_core::comparison::three::{self, PAIRS, Report, Run};

const ROW: f32 = 21.;
const CELL: f32 = 22.;
const GLYPH: f32 = 8.;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum View {
    #[default]
    Bytes,
    Runs,
    Common,
}

pub(super) struct Three {
    pub minimum: u64,
    sources: Option<[Snapshot; 3]>,
    pub(super) report: Option<Arc<Report>>,
    job: Option<Job<Report>>,
    pending: Option<Instant>,
    paused: bool,
    notice: String,
    view: View,
    run: usize,
    block: usize,
    /// Plage à montrer dans les trois onglets à la prochaine image.
    show: Option<Range<u64>>,
    reveal: Option<u64>,
    scroll: bool,
    rows: Scroll,
}
impl Default for Three {
    fn default() -> Self {
        Self::with_minimum(8)
    }
}

fn label(outliers: [bool; 3]) -> &'static str {
    match outliers {
        [true, false, false] => tr("A diffère"),
        [false, true, false] => tr("B diffère"),
        [false, false, true] => tr("C diffère"),
        [true, true, true] => tr("Les trois diffèrent"),
        _ => tr("Écarts multiples"),
    }
}
fn size(r: &Range<u64>) -> u64 {
    r.end - r.start
}

impl Three {
    pub fn with_minimum(minimum: u64) -> Self {
        Self {
            minimum,
            sources: None,
            report: None,
            job: None,
            pending: None,
            paused: false,
            notice: String::new(),
            view: View::Bytes,
            run: 0,
            block: 0,
            show: None,
            reveal: None,
            scroll: false,
            rows: Scroll::default(),
        }
    }
    #[cfg(test)]
    pub fn waiting(&self) -> bool {
        self.job.is_some() || self.pending.is_some() || self.show.is_some() || !self.started()
    }
    #[cfg(test)]
    pub fn hurry(&mut self) {
        self.pending = self.pending.map(|_| Instant::now());
    }
    #[cfg(test)]
    pub fn cycle_view(&mut self) {
        self.view = match self.view {
            View::Bytes => View::Runs,
            View::Runs => View::Common,
            View::Common => View::Bytes,
        };
    }
    pub fn started(&self) -> bool {
        self.sources.is_some()
    }
    pub fn settings(&mut self, ui: &mut Ui) {
        ui.label(small(tr("Blocs communs dès")));
        if ui
            .add(
                DragValue::new(&mut self.minimum)
                    .range(1..=1 << 20)
                    .suffix(tr(" octets")),
            )
            .on_hover_text(tr(
                "Longueur minimale d’une plage identique dans les trois documents",
            ))
            .changed()
            && self.started()
        {
            self.job = None;
            self.paused = false;
            self.pending = Some(Instant::now() + DELAY);
        }
    }

    fn start(&mut self, tabs: &[Tab], trio: [usize; 3]) {
        let sources = trio.map(|i| tabs[i].doc.snapshot().clone());
        self.sources = Some(sources.clone());
        self.pending = None;
        self.notice.clear();
        let minimum = self.minimum;
        self.job = Some(Job::named(tr("Comparaison à trois"), move |progress| {
            three::compare(sources.each_ref(), minimum, progress)
        }));
    }
    pub(super) fn refresh(&mut self, tabs: &mut [Tab], trio: [usize; 3]) {
        if let Some(old) = &self.sources {
            let current = trio.map(|i| tabs[i].doc.snapshot());
            if (0..3).any(|k| !old[k].same_root(current[k])) {
                self.sources = Some(current.map(Clone::clone));
                self.job = None;
                self.paused = false;
                self.pending = Some(Instant::now() + DELAY);
            }
        } else if !self.paused {
            self.start(tabs, trio);
        }
        if self.pending.is_some_and(|at| Instant::now() >= at) {
            self.start(tabs, trio);
        }
        match Job::poll(&mut self.job) {
            Some(Ok(report)) => {
                // Après une modification, rester au même endroit du fichier.
                if let Some(old) = &self.report {
                    let run = old.runs.get(self.run).map_or(0, |r| r.range.start);
                    let block = old.common.get(self.block).map_or(0, |r| r.start);
                    self.run = report.runs.partition_point(|r| r.range.end <= run);
                    self.block = report.common.partition_point(|r| r.end <= block);
                } else if let Some(first) = report.runs.first() {
                    self.show = Some(first.range.clone());
                }
                self.run = self.run.min(report.runs.len().saturating_sub(1));
                self.block = self.block.min(report.common.len().saturating_sub(1));
                self.scroll = true;
                self.report = Some(Arc::new(report));
            }
            Some(Err(e)) => {
                self.paused = true;
                self.notice = e.to_string();
            }
            None => {}
        }
        if let Some(range) = self.show.take() {
            for i in trio {
                let tab = &mut tabs[i];
                let len = tab.doc.len();
                tab.clear_columns();
                tab.cursor.select(range.start.min(len)..range.end.min(len));
                tab.reason = Some(tr("Comparaison à trois"));
            }
            self.reveal = Some(range.start);
        }
    }
    /// Le rapport décrit-il encore les documents affichés ?
    fn fresh(&self, tabs: &[Tab], trio: [usize; 3]) -> bool {
        self.job.is_none()
            && self.pending.is_none()
            && self.sources.as_ref().is_some_and(|s| {
                s.iter()
                    .zip(trio)
                    .all(|(s, i)| s.same_root(tabs[i].doc.snapshot()))
            })
    }

    fn choose(&mut self, kind: View, index: usize) {
        let Some(report) = &self.report else {
            return;
        };
        let range = if kind == View::Common {
            report.common.get(index).cloned()
        } else {
            report.runs.get(index).map(|r| r.range.clone())
        };
        if range.is_some() {
            if kind == View::Common {
                self.block = index;
            } else {
                self.run = index;
            }
            self.show = range;
            self.scroll = true;
        }
    }
    pub fn next(&mut self, kind: View, back: bool) {
        let Some(report) = &self.report else {
            return;
        };
        let (n, i) = if kind == View::Common {
            (report.common.len(), self.block)
        } else {
            (report.runs.len(), self.run)
        };
        if n > 0 {
            self.choose(kind, (i + if back { n - 1 } else { 1 }) % n);
        }
    }

    fn check(
        &self,
        tabs: &[Tab],
        trio: [usize; 3],
        from: usize,
        to: usize,
    ) -> io::Result<Range<u64>> {
        if !self.fresh(tabs, trio) {
            return Err(io::Error::other(tr("Analyse à actualiser")));
        }
        let range = self
            .report
            .as_ref()
            .and_then(|r| r.runs.get(self.run))
            .map(|r| r.range.clone())
            .ok_or_else(|| io::Error::other(tr("Choisissez un écart")))?;
        let (source, target) = (&tabs[trio[from]], &tabs[trio[to]]);
        if range.end > source.doc.len().min(target.doc.len()) {
            return Err(io::Error::other(tr(
                "Un des documents s’arrête avant la fin de cet écart",
            )));
        }
        if target.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        target
            .doc
            .capabilities()
            .check_edit(size(&range), size(&range))?;
        if source.doc.snapshot().subrange(range.clone())?.has_gaps() {
            return Err(io::Error::other(tr(
                "La plage source contient des adresses non mappées",
            )));
        }
        Ok(range)
    }
    pub(super) fn copy(
        &mut self,
        tabs: &mut [Tab],
        trio: [usize; 3],
        from: usize,
        to: usize,
    ) -> io::Result<Range<u64>> {
        let range = self.check(tabs, trio, from, to)?;
        let block = tabs[trio[from]].doc.snapshot().subrange(range.clone())?;
        let target = &mut tabs[trio[to]];
        target
            .doc
            .replace_snapshot(range.clone(), block, "Copie entre versions")?;
        target.clear_columns();
        target.cursor.select(range.clone());
        target.reason = Some(tr("Comparaison à trois"));
        target.invalidate();
        self.start(tabs, trio);
        Ok(range)
    }

    /// Renvoie le message d’une opération ou son erreur.
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        tabs: &mut [Tab],
        trio: [usize; 3],
        active: &mut usize,
    ) -> Option<io::Result<String>> {
        self.refresh(tabs, trio);
        if self.job.is_some() || self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        let Some(report) = self.report.clone() else {
            ui.horizontal(|ui| match &self.job {
                Some(job) => widgets::progress(ui, tr("Comparaison à trois"), job),
                None => self.retry(ui),
            });
            return None;
        };
        let mut result = None;
        ui.horizontal_wrapped(|ui| {
            for (p, (a, b)) in PAIRS.into_iter().enumerate() {
                ui.label(mono(
                    format!(
                        "{}/{} {:.2} %",
                        LETTERS[a],
                        LETTERS[b],
                        // Une seule différence ne doit pas s’afficher comme 100 %.
                        (report.similarity(p) * 100.).floor() / 100.
                    ),
                    colors().text,
                ))
                .on_hover_text(tr(
                    "Octets identiques à la même adresse, rapportés au plus grand des deux documents",
                ));
            }
            ui.separator();
            if report.different == 0 {
                ui.colored_label(
                    colors().value,
                    tr("Aucune différence entre les trois documents"),
                );
            } else {
                ui.label(small(
                    say!("{} octets différents" => "{} different bytes", report.different),
                ));
            }
            if self.job.is_some() || self.pending.is_some() {
                ui.spinner();
            } else {
                self.retry(ui);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (view, text) in [
                (View::Bytes, tr("Octets")),
                (View::Runs, tr("Écarts")),
                (View::Common, tr("Blocs communs")),
            ] {
                if ui.selectable_value(&mut self.view, view, text).changed() {
                    self.scroll = true;
                }
            }
            for (kind, text, total, n, index, tips) in [
                (
                    View::Runs,
                    tr("Écart"),
                    report.run_total,
                    report.runs.len(),
                    self.run,
                    [tr("Écart précédent"), tr("Écart suivant")],
                ),
                (
                    View::Common,
                    tr("Bloc commun"),
                    report.common_total,
                    report.common.len(),
                    self.block,
                    [tr("Bloc commun précédent"), tr("Bloc commun suivant")],
                ),
            ] {
                ui.separator();
                ui.label(text);
                let rank = if n == 0 { 0 } else { index + 1 };
                let count = ui.label(mono(format!("{rank} / {total}"), colors().text));
                if (n as u64) < total {
                    count.on_hover_text(say!(
                        "Liste limitée aux {n} premières plages" => "List limited to the first {n} ranges"
                    ));
                }
                if let Some(back) = arrows(ui, n > 0, tips) {
                    self.next(kind, back);
                }
            }
            ui.separator();
            ui.add_enabled_ui(!report.runs.is_empty(), |ui| {
                ui.menu_button(tr("Recopier l’écart"), |ui| {
                    for (from, source) in LETTERS.into_iter().enumerate() {
                        for to in (0..3).filter(|&to| to != from) {
                            let check = self.check(tabs, trio, from, to);
                            let text = format!("{source} → {}", LETTERS[to]);
                            let response = ui.add_enabled(check.is_ok(), Button::new(text));
                            if let Err(e) = check {
                                response.on_disabled_hover_text(e.to_string());
                            } else if response.clicked() {
                                result = Some(self.copy(tabs, trio, from, to).map(|range| {
                                    *active = trio[to];
                                    say!(
                                        "{} octets recopiés dans {} à 0x{:X}" => "{} bytes copied to {} at 0x{:X}",
                                        size(&range),
                                        LETTERS[to],
                                        tabs[trio[to]].base.display(range.start)
                                    )
                                }));
                                ui.close();
                            }
                        }
                    }
                })
                .response
                .on_hover_text(tr(
                    "Remplacer la plage par celle d’une autre version, à la même adresse",
                ));
            });
        });
        ui.separator();
        match self.view {
            View::Bytes => self.bytes(ui, tabs, trio, active, &report),
            View::Runs => self.list(ui, View::Runs, report.runs.len(), |i| {
                let Run { range, outliers } = &report.runs[i];
                let marked = (0..3).filter(|&k| outliers[k]).collect::<Vec<_>>();
                let color = if let [k] = marked[..] {
                    tint(k)
                } else {
                    colors().warning
                };
                (range.clone(), label(*outliers), color)
            }),
            View::Common if report.common.is_empty() => {
                ui.colored_label(colors().muted, tr("Aucun bloc commun de cette longueur"));
            }
            View::Common => self.list(ui, View::Common, report.common.len(), |i| {
                (report.common[i].clone(), "", colors().value)
            }),
        }
        if self.show.is_some() {
            ui.ctx().request_repaint();
        }
        result
    }
    fn retry(&mut self, ui: &mut Ui) {
        if !self.paused {
            return;
        }
        ui.colored_label(colors().muted, &self.notice);
        if ui.button(tr("Relancer")).clicked() {
            self.paused = false;
            self.pending = Some(Instant::now());
        }
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        kind: View,
        count: usize,
        text: impl Fn(usize) -> (Range<u64>, &'static str, Color32),
    ) {
        let current = if kind == View::Common {
            self.block
        } else {
            self.run
        };
        let mut scroll = ScrollArea::vertical()
            .id_salt(("three-rows", kind == View::Common))
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll) {
            scroll = scroll.vertical_scroll_offset(
                current.saturating_sub(1) as f32 * (24. + ui.spacing().item_spacing.y),
            );
        }
        let mut clicked = None;
        scroll.show_rows(ui, 24., count, |ui, rows| {
            for i in rows {
                let (range, note, color) = text(i);
                let entry = format!(
                    "0x{:08X}…0x{:08X}   {:>10}{}   {note}",
                    range.start,
                    range.end - 1,
                    size(&range),
                    tr(" octets")
                );
                if line(ui, i == current, entry, color) {
                    clicked = Some(i);
                }
            }
        });
        if let Some(i) = clicked {
            self.choose(kind, i);
            self.scroll = false;
        }
    }

    fn bytes(
        &mut self,
        ui: &mut Ui,
        tabs: &mut [Tab],
        trio: [usize; 3],
        active: &mut usize,
        report: &Report,
    ) {
        let area = ui.available_rect_before_wrap();
        ui.allocate_rect(area, Sense::hover());
        let body = Rect::from_min_max(area.min + vec2(0., 24.), area.max);
        if !body.is_positive() {
            return;
        }
        let width = (area.width() - 14. - 16.) / 3.;
        let len = trio.iter().map(|&i| tabs[i].doc.len()).max().unwrap_or(0);
        let digits = format!("{len:08X}").len();
        let left = digits as f32 * 8. + 12.;
        let columns = [16_u64, 8, 4]
            .into_iter()
            .find(|&n| left + n as f32 * (CELL + GLYPH) + 8. <= width)
            .unwrap_or(4);
        let rows = ((body.height() / ROW) as u64).max(1);
        if let Some(at) = self.reveal.take() {
            self.rows.top = (at / columns).saturating_sub(rows / 3);
        }
        self.rows.page(ui, body, len.div_ceil(columns), rows);
        let top = self.rows.top * columns;
        let end = top.saturating_add(rows * columns);
        let windows = trio.map(|i| {
            let doc = &tabs[i].doc;
            let range = top.min(doc.len())..end.min(doc.len());
            doc.snapshot().window(range).unwrap_or_default()
        });
        let at = |slot: usize, i: usize| windows[slot].get(i).copied().flatten();
        let current = report.runs.get(self.run).map(|r| r.range.clone());
        let mut clicked = None;
        for (slot, &index) in trio.iter().enumerate() {
            let pane = Rect::from_min_size(
                area.min + vec2(slot as f32 * (width + 8.), 0.),
                vec2(width, area.height()),
            );
            let tab = &tabs[index];
            let p = ui.painter_at(pane);
            p.rect_filled(pane, 3., colors().surface);
            let head = Rect::from_min_size(pane.min, vec2(width, 22.));
            let response = ui
                .interact(
                    head,
                    ui.make_persistent_id(("three-head", slot)),
                    Sense::click(),
                )
                .on_hover_text(tr("Afficher cet onglet"));
            p.text(
                head.left_center() + vec2(6., 0.),
                Align2::LEFT_CENTER,
                format!("{}   {}", LETTERS[slot], tab.title()),
                FontId::proportional(13.),
                if *active == index || response.hovered() {
                    tint(slot)
                } else {
                    colors().text
                },
            );
            if response.clicked() {
                *active = index;
            }
            let selected = tab.cursor.selection(tab.doc.len());
            for row in 0..rows {
                let start = top + row * columns;
                if start >= len.max(1) {
                    break;
                }
                let y = body.top() + row as f32 * ROW;
                p.text(
                    pos2(pane.left() + 6., y + ROW / 2.),
                    Align2::LEFT_CENTER,
                    format!("{:0digits$X}", tab.base.display(start)),
                    FontId::monospace(13.),
                    colors().muted,
                );
                for col in 0..columns {
                    let pos = start + col;
                    let i = (row * columns + col) as usize;
                    if pos >= len {
                        break;
                    }
                    let value = at(slot, i);
                    let marked = three::outliers([at(0, i), at(1, i), at(2, i)])[slot];
                    let ink = match (marked, value) {
                        (true, _) => colors().warning,
                        (_, None) => colors().muted,
                        _ => colors().text,
                    };
                    let cell = Rect::from_min_size(
                        pos2(pane.left() + left + col as f32 * CELL, y),
                        vec2(CELL, ROW - 1.),
                    );
                    let response = ui.interact(
                        cell,
                        ui.make_persistent_id(("three-byte", slot, pos)),
                        Sense::click(),
                    );
                    if response.hovered() || selected.as_ref().is_some_and(|s| s.contains(&pos)) {
                        p.rect_filled(cell, 2., colors().selection);
                    } else if marked {
                        let strong = current.as_ref().is_some_and(|r| r.contains(&pos));
                        p.rect_filled(
                            cell,
                            2.,
                            colors()
                                .warning
                                .gamma_multiply(if strong { 0.32 } else { 0.16 }),
                        );
                    }
                    p.text(
                        cell.center(),
                        Align2::CENTER_CENTER,
                        value.map_or_else(|| "--".into(), |v| format!("{v:02X}")),
                        FontId::monospace(14.),
                        ink,
                    );
                    if let Some(v) = value {
                        p.text(
                            pos2(
                                pane.left()
                                    + left
                                    + columns as f32 * CELL
                                    + 6.
                                    + col as f32 * GLYPH,
                                y + ROW / 2.,
                            ),
                            Align2::LEFT_CENTER,
                            if v.is_ascii_graphic() {
                                char::from(v)
                            } else {
                                '·'
                            },
                            FontId::monospace(13.),
                            ink,
                        );
                    }
                    if response.clicked() {
                        clicked = Some(pos);
                    }
                }
            }
        }
        if let Some(pos) = clicked {
            for i in trio {
                let tab = &mut tabs[i];
                tab.clear_columns();
                if pos < tab.doc.len() {
                    tab.cursor.select(pos..pos + 1);
                }
            }
            let run = report.runs.partition_point(|r| r.range.end <= pos);
            if report.runs.get(run).is_some_and(|r| r.range.contains(&pos)) {
                self.run = run;
            }
        }
    }
}
