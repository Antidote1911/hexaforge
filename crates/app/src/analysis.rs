use crate::table::{Column, Data, Format, Table, Value};
use crate::{Tab, addressing::Base, job::Job, theme::*};
use eframe::egui::*;
use hexaforge_core::statistics::Statistics;
use std::{io, ops::Range};

pub struct Analysis {
    pub visible: bool,
    restore_pending: bool,
    pub job: Option<Job<Statistics>>,
    revision: u64,
    result: Option<Statistics>,
    scope: Option<Range<u64>>,
    block: u64,
    max_blocks: u64,
    value: Option<usize>,
    scroll: bool,
    by_count: bool,
    table: Table,
    compact_table: bool,
    log: bool,
    cursor: Option<usize>,
}
impl Default for Analysis {
    fn default() -> Self {
        Self {
            visible: false,
            restore_pending: false,
            job: None,
            revision: 0,
            result: None,
            scope: None,
            block: 0,
            max_blocks: 32768,
            value: None,
            scroll: false,
            by_count: true,
            table: Default::default(),
            compact_table: false,
            log: true,
            cursor: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedAnalysis {
    scope: Option<Range<u64>>,
    block: u64,
    max_blocks: u64,
    by_count: bool,
    compact_table: bool,
    log: bool,
}
impl Analysis {
    pub fn state(&self) -> Option<SavedAnalysis> {
        self.visible.then(|| SavedAnalysis {
            scope: self.scope.clone(),
            block: self.block,
            max_blocks: self.max_blocks,
            by_count: self.by_count,
            compact_table: self.compact_table,
            log: self.log,
        })
    }
    pub fn restore(&mut self, s: &SavedAnalysis, doc: &hexaforge_core::Document) {
        if doc.is_empty() {
            return;
        }
        self.visible = true;
        self.restore_pending = true;
        self.scope = s
            .scope
            .clone()
            .filter(|r| !r.is_empty() && r.end <= doc.len());
        self.revision = doc.revision();
        self.block = s.block.min(doc.len());
        self.max_blocks = s.max_blocks.clamp(1, 262144);
        self.by_count = s.by_count;
        self.table
            .set_sort(if s.by_count { 3 } else { 0 }, s.by_count);
        self.compact_table = s.compact_table;
        self.log = s.log;
    }
}
impl Tab {
    pub fn analyze(&mut self, selection: bool) -> io::Result<()> {
        let r = if selection {
            self.cursor
                .selection(self.doc.len())
                .ok_or_else(|| io::Error::other("Sélectionnez une plage à analyser"))?
        } else {
            0..self.doc.len()
        };
        if r.is_empty() {
            return Err(io::Error::other("Document vide"));
        }
        let a = &mut self.analysis;
        a.scope = selection.then_some(r.clone());
        self.analyze_range(r);
        Ok(())
    }
    fn analyze_range(&mut self, r: Range<u64>) {
        let a = &mut self.analysis;
        a.restore_pending = false;
        a.revision = self.doc.revision();
        a.visible = true;
        a.result = None;
        a.table.invalidate();
        a.value = None;
        a.cursor = None;
        a.scroll = false;
        let source = self.doc.snapshot().clone();
        let size = a.block;
        let max = a.max_blocks;
        a.job = Some(Job::named("Statistiques et fréquences", move |progress| {
            Statistics::read(&source, r, size, max, progress)
        }));
    }
    pub fn invalidate_analysis(&mut self) {
        if self.doc.revision() != self.analysis.revision {
            self.analysis.restore_pending = false;
            self.analysis.job = None;
            self.analysis.result = None;
            self.analysis.scope = None;
        }
    }
    pub fn poll_analysis(&mut self) -> io::Result<()> {
        if let Some(result) = Job::poll(&mut self.analysis.job) {
            self.analysis.result = Some(result?);
        }
        Ok(())
    }
}
fn class(k: usize) -> (&'static str, Color32) {
    match k {
        0 => ("Nul", colors().muted),
        1..=31 | 127 => ("Contrôle", colors().warning),
        32 => ("Espace", colors().value),
        48..=57 => ("Chiffre", Color32::from_rgb(196, 156, 255)),
        65..=90 | 97..=122 => ("Lettre", colors().value),
        33..=126 => ("Symbole", Color32::from_rgb(241, 145, 143)),
        _ => ("Étendu", colors().accent),
    }
}
fn representation(k: usize) -> char {
    if (33..=126).contains(&k) {
        k as u8 as char
    } else {
        '·'
    }
}
fn percentage(n: u64, total: u64) -> f64 {
    n as f64 / total as f64 * 100.
}

fn chart(ui: &mut Ui, h: f32) -> (Rect, Response) {
    let (outer, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
    let p = ui.painter_at(outer);
    p.rect_filled(outer, 4., colors().background);
    let r = outer.shrink2(vec2(7., 6.));
    for f in [0., 0.25, 0.5, 0.75, 1.] {
        p.hline(r.x_range(), r.top() + r.height() * f, (1., colors().border));
    }
    (r, response)
}
fn histogram(
    ui: &mut Ui,
    s: &Statistics,
    h: f32,
    log: bool,
    selected: &mut Option<usize>,
    scroll: &mut bool,
) {
    let (r, response) = chart(ui, h);
    let p = ui.painter_at(r);
    let hovered = response
        .hover_pos()
        .map(|pos| (((pos.x - r.left()) / r.width() * 256.) as usize).min(255));
    let scale = |v: u64| if log { (v as f64).ln_1p() } else { v as f64 };
    let max = scale(*s.counts.iter().max().unwrap());
    for (i, &n) in s.counts.iter().enumerate() {
        let x = r.left() + r.width() * i as f32 / 256.;
        let w = (r.width() / 256. - 0.5).max(1.);
        let focus = hovered.or(*selected) == Some(i);
        if focus {
            p.vline(x, r.y_range(), (1., colors().text));
        }
        if n > 0 {
            let height = (r.height() * (scale(n) / max) as f32).max(1.);
            p.rect_filled(
                Rect::from_min_size(pos2(x, r.bottom() - height), vec2(w, height)),
                0.,
                if focus { colors().text } else { class(i).1 },
            );
        }
    }
    if let Some(i) = hovered {
        if response.clicked() || response.dragged() {
            *selected = Some(i);
            *scroll = true;
        }
        response.on_hover_text(format!(
            "0x{i:02X}    {}    {}\n{} occurrences   ·   {:.3} %",
            representation(i),
            class(i).0,
            s.counts[i],
            percentage(s.counts[i], s.total)
        ));
    }
}

fn curve(
    ui: &mut Ui,
    s: &Statistics,
    h: f32,
    base: Base,
    current: &mut Option<usize>,
) -> Option<Range<u64>> {
    let (r, response) = chart(ui, h);
    let p = ui.painter_at(r);
    let n = s.blocks.len();
    let x = |i: usize| r.left() + r.width() * (i as f32 / n as f32);
    let y = |v: f64| r.bottom() - v as f32 * r.height() / 8.;
    let bins = n.min(r.width().max(1.) as usize);
    let mut points = Vec::with_capacity(bins + 2);
    for j in 0..bins {
        let start = j * n / bins;
        let end = (j + 1) * n / bins;
        let section = &s.blocks[start..end];
        let avg = section.iter().map(|b| b.entropy).sum::<f64>() / section.len() as f64;
        let mid = (x(start) + x(end)) * 0.5;
        let top = y(avg);
        p.rect_filled(
            Rect::from_min_max(pos2(x(start), top), pos2(x(end), r.bottom())),
            0.,
            colors().value.gamma_multiply(0.18),
        );
        if start == 0 {
            points.push(pos2(x(0), top));
        }
        if section.len() > 1 {
            let (lo, hi) = section.iter().fold((8f64, 0f64), |(lo, hi), b| {
                (lo.min(b.entropy), hi.max(b.entropy))
            });
            p.vline(
                mid,
                y(hi)..=y(lo),
                (1., colors().value.gamma_multiply(0.65)),
            );
        }
        points.push(pos2(mid, top));
        if end == n {
            points.push(pos2(x(end), top));
        }
    }
    p.add(Shape::line(points, (1.6, colors().value)));
    let hovered = response
        .hover_pos()
        .map(|pos| (((pos.x - r.left()) / r.width() * n as f32) as usize).min(n - 1));
    if let Some(i) = hovered.or(*current).filter(|i| *i < n) {
        let section = &s.blocks[i];
        let width = (x(i + 1) - x(i)).max(1.5);
        p.rect_filled(
            Rect::from_min_size(pos2(x(i), r.top()), vec2(width, r.height())),
            0.,
            colors().accent.gamma_multiply(0.3),
        );
        p.vline(x(i), r.y_range(), (1., colors().accent));
        p.circle_filled(
            pos2(x(i) + width / 2., y(section.entropy)),
            3.,
            colors().text,
        );
        if hovered.is_some() {
            let count = section.range.end - section.range.start;
            let select = response.clicked() || response.dragged();
            response.on_hover_text(format!("Bloc {}    0x{:08X} – 0x{:08X}\n{:.4} bits/octet    ·    {count} octets\nZéros {:.1} %    ·    ASCII {:.1} %",i+1,base.display(section.range.start),base.display(section.range.end-1),section.entropy,percentage(section.zeroes,count),percentage(section.printable,count)));
            if select {
                *current = Some(i);
                return Some(section.range.clone());
            }
        }
    }
    None
}
struct Frequency<'a>(&'a Statistics);
impl Data for Frequency<'_> {
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: [Column; 5] = [
            Column::new("Octet", 55., Format::Byte),
            Column::new("Car.", 39., Format::Text),
            Column::new("Classe", 78., Format::Text),
            Column::new("Nombre", 82., Format::Decimal),
            Column::new("Part", 70., Format::Percent),
        ];
        &COLUMNS
    }
    fn len(&self) -> usize {
        256
    }
    fn get(&self, row: usize, column: usize) -> Value<'_> {
        match column {
            0 => Value::Integer(row as u64),
            1 => Value::Char(representation(row)),
            2 => Value::Text(class(row).0),
            3 => Value::Integer(self.0.counts[row]),
            _ => Value::Percent(percentage(self.0.counts[row], self.0.total)),
        }
    }
    fn tint(&self, row: usize, column: usize) -> Color32 {
        match column {
            0 | 1 => class(row).1,
            3 => colors().text,
            _ => colors().muted,
        }
    }
}
fn table(
    ui: &mut Ui,
    s: &Statistics,
    by_count: &mut bool,
    selected: &mut Option<usize>,
    scroll: &mut bool,
    table: &mut Table,
) -> Option<u64> {
    if table.sort().is_none() {
        table.set_sort(if *by_count { 3 } else { 0 }, *by_count);
    }
    if std::mem::take(scroll)
        && let Some(i) = *selected
    {
        table.reveal(i);
    }
    let target = table.show(ui, &Frequency(s), "Fréquences");
    *by_count = matches!(table.sort(), Some((3 | 4, _)));
    if let Some(i) = target {
        *selected = Some(i);
        return s.first[i];
    }
    None
}
pub fn show(ui: &mut Ui, t: &mut Tab, message: &mut String) {
    if t.analysis.restore_pending {
        let r = t.analysis.scope.clone().unwrap_or(0..t.doc.len());
        t.analyze_range(r);
    }
    ui.set_min_height(ui.available_height());
    let compact = ui.available_width() < 650.;
    let mut run = None;
    let selection = t.cursor.selection(t.doc.len()).is_some();
    let a = &mut t.analysis;
    ui.horizontal_wrapped(|ui|{
        if ui.button("×").on_hover_text("Fermer").clicked(){a.visible=false;a.job=None;}
        ui.strong("Analyse");
        if compact{ui.toggle_value(&mut a.compact_table,"Liste");}
        if ui.selectable_label(a.scope.is_none(),"Document").clicked(){run=Some(false);}
        if ui.add_enabled(selection,Button::selectable(a.scope.is_some(),"Sélection")).clicked(){run=Some(true);}
        let b=ui.button("Blocs…");
        Popup::menu(&b).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui|{
            ui.horizontal(|ui|{
                ui.label("Taille");
                ui.add(DragValue::new(&mut a.block).range(0..=u64::MAX).suffix(" o"));
                if ui.button("Auto").clicked(){a.block=0;}
            });
            ui.horizontal(|ui|{ui.label("Maximum");ui.add(DragValue::new(&mut a.max_blocks).range(16..=262144).suffix(" blocs"));});
            ui.label(small("Zéro active la taille automatique. La limite peut augmenter la taille effective."));
            if ui.button("Recalculer").clicked(){run=Some(a.scope.is_some() && selection);ui.close();}
        });
        if let Some(s)=&a.result{
            ui.separator();
            ui.label(mono(format!("{} o",s.total),colors().text)).on_hover_text(format!("0x{:08X} – 0x{:08X}",t.base.display(s.range.start),t.base.display(s.range.end-1)));
            ui.label(mono(format!("H = {:.4} bits/octet",s.entropy),colors().value)).on_hover_text("Entropie globale de Shannon");
            ui.label(small(format!("{} blocs de {} o",s.blocks.len(),s.block_size)));
        }else if a.job.is_none(){ui.label(small("Cliquez sur Document ou Sélection pour analyser la version courante."));}
    });
    if let Some(job) = &a.job {
        ui.horizontal(|ui| crate::widgets::progress(ui, "Analyse", job));
    }
    if let Some(s) = &a.result {
        let mut target = None;
        let mut byte = None;
        let width = ui.available_width();
        let h = ui.available_height().max(100.);
        ui.horizontal_top(|ui| {
            if compact && a.compact_table {
                byte = table(
                    ui,
                    s,
                    &mut a.by_count,
                    &mut a.value,
                    &mut a.scroll,
                    &mut a.table,
                );
                return;
            }
            let side = if compact {
                0.
            } else {
                (width * 0.36).clamp(245., 415.)
            };
            ui.allocate_ui_with_layout(
                vec2((width - side - 20.).max(60.), h),
                Layout::top_down(Align::Min),
                |ui| {
                    let each = ((h - 67.) / 2.).max(26.);
                    ui.horizontal(|ui| {
                        ui.strong("Histogramme");
                        ui.label(small(format!(
                            "{} valeurs",
                            s.counts.iter().filter(|n| **n != 0).count()
                        )));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.checkbox(&mut a.log, "Échelle log");
                        });
                    });
                    histogram(ui, s, each, a.log, &mut a.value, &mut a.scroll);
                    ui.horizontal(|ui| {
                        ui.strong("Entropie locale");
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(small("0 à 8 bits/octet"));
                        });
                    });
                    target = curve(ui, s, each, t.base, &mut a.cursor);
                },
            );
            if compact {
                return;
            }
            ui.separator();
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), h),
                Layout::top_down(Align::Min),
                |ui| {
                    byte = table(
                        ui,
                        s,
                        &mut a.by_count,
                        &mut a.value,
                        &mut a.scroll,
                        &mut a.table,
                    );
                },
            );
        });
        if let Some(r) = target {
            t.cursor.select(r);
            t.reason = Some("Entropie locale");
        }
        if let Some(pos) = byte {
            t.cursor.go(pos, false, t.doc.len());
            t.reason = Some("Fréquence");
        }
    }
    if let Some(selection) = run
        && let Err(e) = t.analyze(selection)
    {
        *message = e.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selection_is_frozen_until_refresh_and_revision_invalidates_results() -> io::Result<()> {
        let mut t = Tab::default();
        t.doc.replace(0..0, (0..=255).collect(), "Données")?;
        t.cursor.select(64..192);
        t.analyze(true)?;
        t.cursor.go(0, false, 256);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while t.analysis.job.is_some() {
            assert!(std::time::Instant::now() < deadline);
            t.poll()?;
        }
        let s = t.analysis.result.as_ref().unwrap();
        assert_eq!(s.range, 64..192);
        assert_eq!(s.entropy, 7.);
        assert_eq!(s.first[65], Some(65));
        t.doc.replace(63..200, vec![], "Supprimer")?;
        t.invalidate();
        assert!(t.analysis.result.is_none());
        assert!(t.analysis.visible);
        Ok(())
    }
}
