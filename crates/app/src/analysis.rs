mod maps;
mod options;
mod summary;
use crate::interface::{say, tr};
use crate::table::{Column, Data, Format, Table, Value};
use crate::{Tab, addressing::Base, job::Job, theme::*};
use eframe::egui::*;
use hexaforge_core::statistics::{Statistics, histogram::Settings, profile::Category};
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
    settings: Settings,
    draft: options::Draft,
    maps: maps::Maps,
    summary: bool,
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
            settings: Settings::default(),
            draft: Default::default(),
            maps: Default::default(),
            summary: false,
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
    #[serde(default)]
    settings: Settings,
    #[serde(default)]
    summary: bool,
    #[serde(default)]
    maps: maps::Options,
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
            settings: self.settings.clone(),
            summary: self.summary,
            maps: self.maps.options,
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
        self.summary = s.summary;
        self.maps.restore(s.maps);
        self.settings = s.settings.clone();
        self.table = Table::default();
        self.compact_table = s.compact_table;
        self.log = s.log;
    }
}
impl Tab {
    pub fn analyze(&mut self, selection: bool) -> io::Result<()> {
        let r = if selection {
            self.cursor
                .selection(self.doc.len())
                .ok_or_else(|| io::Error::other(tr("Sélectionnez une plage à analyser")))?
        } else {
            0..self.doc.len()
        };
        if r.is_empty() {
            return Err(io::Error::other(tr("Document vide")));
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
        a.maps.clear();
        a.table.invalidate();
        a.value = None;
        a.cursor = None;
        a.scroll = false;
        let source = self.doc.snapshot().clone();
        let size = a.block;
        let max = a.max_blocks;
        let settings = a.settings.clone();
        a.job = Some(Job::named(
            tr("Statistiques et fréquences"),
            move |progress| Statistics::read_with(&source, r, size, max, settings, progress),
        ));
    }
    pub fn invalidate_analysis(&mut self) {
        if self.doc.revision() != self.analysis.revision {
            self.analysis.restore_pending = false;
            self.analysis.job = None;
            self.analysis.result = None;
            self.analysis.maps.clear();
            self.analysis.scope = None;
        }
    }
    pub fn poll_analysis(&mut self) -> io::Result<()> {
        if !self.analysis.visible {
            self.analysis.maps.job = None;
        }
        if let Some(result) = Job::poll(&mut self.analysis.job) {
            self.analysis.result = Some(result?);
        }
        Ok(())
    }
}
fn class(k: usize) -> (&'static str, Color32) {
    summary::category(Category::of(k as u8))
}
fn representation(k: usize) -> char {
    if (33..=126).contains(&k) {
        k as u8 as char
    } else {
        '·'
    }
}
fn percentage(n: u64, total: u64) -> f64 {
    n as f64 / total.max(1) as f64 * 100.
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
    let counts = s
        .histogram
        .as_ref()
        .map_or(s.counts.as_slice(), |h| h.counts.as_slice());
    let bins = counts.len();
    let hovered = response
        .hover_pos()
        .map(|pos| (((pos.x - r.left()) / r.width() * bins as f32) as usize).min(bins - 1));
    let scale = |v: u64| if log { (v as f64).ln_1p() } else { v as f64 };
    let max = scale(*counts.iter().max().unwrap());
    for (i, &n) in counts.iter().enumerate() {
        let x = r.left() + r.width() * i as f32 / bins as f32;
        let w = (r.width() / bins as f32 - 0.5).max(1.);
        let focus = hovered.or(*selected) == Some(i);
        if focus {
            p.vline(x, r.y_range(), (1., colors().text));
        }
        if n > 0 {
            let height = (r.height() * (scale(n) / max) as f32).max(1.);
            let color = if focus {
                colors().text
            } else if s.histogram.is_some() {
                colors().accent
            } else {
                class(i).1
            };
            p.rect_filled(
                Rect::from_min_size(pos2(x, r.bottom() - height), vec2(w, height)),
                0.,
                color,
            );
        }
    }
    if let Some(i) = hovered {
        if response.clicked() || response.dragged() {
            *selected = Some(i);
            *scroll = true;
        }
        let (label, total) = if let Some(h) = &s.histogram {
            (
                say!("Classe {}    {}" => "Bin {}    {}", i + 1, h.labels[i]),
                h.accepted,
            )
        } else {
            (
                format!("0x{i:02X}    {}    {}", representation(i), class(i).0),
                s.total,
            )
        };
        response.on_hover_text(format!(
            "{label}\n{} occurrences   ·   {:.3} %",
            counts[i],
            percentage(counts[i], total)
        ));
    }
}

pub(crate) fn curve(
    ui: &mut Ui,
    s: &Statistics,
    h: f32,
    base: Base,
    current: &mut Option<usize>,
    annotate: bool,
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
    if annotate {
        summary::markers(&p, r, s);
    }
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
            response.on_hover_text(say!("Bloc {}    0x{:08X} – 0x{:08X}\n{:.4} bits/octet    ·    {count} octets\nZéros {:.1} %    ·    ASCII {:.1} %" => "Block {}    0x{:08X} – 0x{:08X}\n{:.4} bits/byte    ·    {count} bytes\nZeros {:.1} %    ·    ASCII {:.1} %",i+1,base.display(section.range.start),base.display(section.range.end-1),section.entropy,percentage(section.zeroes,count),percentage(section.printable,count)));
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
        if self.0.histogram.is_some() {
            const BINS: [Column; 4] = [
                Column::new("N°", 40., Format::Decimal),
                Column::new("Intervalle", 132., Format::Text),
                Column::new("Nombre", 76., Format::Decimal),
                Column::new("Part", 70., Format::Percent),
            ];
            return &BINS;
        }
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
        self.0.histogram.as_ref().map_or(256, |h| h.counts.len())
    }
    fn get(&self, row: usize, column: usize) -> Value<'_> {
        if let Some(h) = &self.0.histogram {
            return match column {
                0 => Value::Integer(row as u64 + 1),
                1 => Value::Text(&h.labels[row]),
                2 => Value::Integer(h.counts[row]),
                _ => Value::Percent(percentage(h.counts[row], h.accepted)),
            };
        }
        match column {
            0 => Value::Integer(row as u64),
            1 => Value::Char(representation(row)),
            2 => Value::Text(class(row).0),
            3 => Value::Integer(self.0.counts[row]),
            _ => Value::Percent(percentage(self.0.counts[row], self.0.total)),
        }
    }
    fn tint(&self, row: usize, column: usize) -> Color32 {
        if self.0.histogram.is_some() {
            return match column {
                0 => colors().accent,
                3 => colors().muted,
                _ => colors().text,
            };
        }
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
    let index = if s.histogram.is_some() { 2 } else { 3 };
    if table.sort().is_none() {
        table.set_sort(if *by_count { index } else { 0 }, *by_count);
    }
    if std::mem::take(scroll)
        && let Some(i) = *selected
    {
        table.reveal(i);
    }
    let target = table.show(ui, &Frequency(s), tr("Fréquences"));
    *by_count = table.sort().is_some_and(|(col, _)| col >= index);
    if let Some(i) = target {
        *selected = Some(i);
        return s
            .histogram
            .as_ref()
            .map_or_else(|| s.first[i], |h| h.first[i]);
    }
    None
}
fn caption(ui: &mut Ui, s: &Statistics, log: &mut bool) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Histogramme"));
        if let Some(hist) = &s.histogram {
            let cfg = &hist.settings;
            let order = if cfg.kind.width() == 1 { "" } else if cfg.big { " BE" } else { " LE" };
            let name = options::type_name(cfg.kind);
            let label = say!(
                "{name}{order}   ·   {} classes   ·   {} valeurs" => "{name}{order}   ·   {} bins   ·   {} values",
                cfg.bins, hist.accepted
            );
            let skipped = hist.outside + hist.non_finite;
            let hint = say!(
                "Bornes incluses   {} … {}\n{} hors bornes   ·   {} non finies\n{} octets incomplets" => "Bounds included   {} … {}\n{} out of bounds   ·   {} not finite\n{} incomplete bytes",
                cfg.low, cfg.high, hist.outside, hist.non_finite, hist.trailing_bytes
            );
            ui.label(small(label)).on_hover_text(&hint);
            if skipped > 0 || hist.trailing_bytes > 0 {
                let note = say!("Écartés   {skipped} val. + {} o" => "Skipped   {skipped} val. + {} B", hist.trailing_bytes);
                ui.label(small(note).color(colors().warning)).on_hover_text(hint);
            }
        } else {
            let values = s.counts.iter().filter(|n| **n != 0).count();
            ui.label(small(say!("{values} valeurs" => "{values} values")));
        }
        ui.checkbox(log, tr("Échelle log"));
    });
}

pub fn show(ui: &mut Ui, t: &mut Tab, message: &mut String) {
    if t.analysis.restore_pending {
        let r = t.analysis.scope.clone().unwrap_or(0..t.doc.len());
        t.analyze_range(r);
    }
    ui.set_min_height(ui.available_height());
    let compact = ui.available_width() < 650.;
    let mut run = None;
    let mut refresh = false;
    let selection = t.cursor.selection(t.doc.len()).is_some();
    let a = &mut t.analysis;
    ui.horizontal_wrapped(|ui| {
        if ui.button("×").on_hover_text(tr("Fermer")).clicked() {
            a.visible = false;
            a.job = None;
        }
        if !compact {
            ui.strong(tr("Analyse"));
        }
        if ui.selectable_label(a.scope.is_none(), "Document").clicked() {
            run = Some(false);
        }
        if ui
            .add_enabled(
                selection,
                Button::selectable(a.scope.is_some(), tr("Sélection")),
            )
            .clicked()
        {
            run = Some(true);
        }
        refresh = a.options(ui, t.big);
        ui.separator();
        let active = a.maps.options.active;
        if ui
            .selectable_label(!active && !a.summary, tr("Fréquences"))
            .clicked()
        {
            a.summary = false;
            a.maps.options.active = false;
        }
        if ui
            .selectable_label(!active && a.summary, tr("Synthèse"))
            .on_hover_text(tr("Types d’octets, pics et creux d’entropie"))
            .clicked()
        {
            a.summary = true;
            a.maps.options.active = false;
        }
        if ui
            .selectable_label(active, tr("Cartes"))
            .on_hover_text(tr("Paires d’octets et distribution superposée"))
            .clicked()
        {
            a.maps.options.active = true;
        }
        if !a.maps.options.active {
            a.maps.job = None;
        }
        if compact && !a.maps.options.active {
            ui.toggle_value(&mut a.compact_table, tr("Liste"));
        }
        if let Some(s) = &a.result {
            ui.separator();
            let from = t.base.display(s.range.start);
            let to = t.base.display(s.range.end - 1);
            ui.label(mono(say!("{} o" => "{} B", s.total), colors().text))
                .on_hover_text(format!("0x{from:08X} – 0x{to:08X}"));
            ui.label(mono(
                say!("H = {:.4} bits/octet" => "H = {:.4} bits/byte", s.entropy),
                colors().value,
            ))
            .on_hover_text(tr("Entropie globale de Shannon"));
            ui.label(small(say!(
                "{} blocs de {} o" => "{} blocks of {} B",
                s.blocks.len(),
                s.block_size
            )));
        } else if a.job.is_none() {
            ui.label(small(tr(
                "Cliquez sur Document ou Sélection pour analyser la version courante.",
            )));
        }
    });
    if let Some(job) = &a.job {
        ui.horizontal(|ui| crate::widgets::progress(ui, tr("Analyse"), job));
    }
    if a.maps.options.active {
        if let Some(s) = &a.result
            && let Some(r) = a.maps.show(ui, t.doc.snapshot(), s.range.clone(), t.base)
        {
            t.cursor.select(r);
            t.reason = Some("Cartes des octets");
        }
    } else if let Some(s) = &a.result {
        let mut target = None;
        let mut byte = None;
        let width = ui.available_width();
        let h = ui.available_height().max(100.);
        let list_only = compact && a.compact_table;
        ui.horizontal_top(|ui| {
            if !list_only {
                let side = if compact {
                    0.
                } else {
                    (width * 0.36).clamp(245., 415.) + 20.
                };
                ui.allocate_ui_with_layout(
                    vec2((width - side).max(60.), h),
                    Layout::top_down(Align::Min),
                    |ui| {
                        if a.summary {
                            summary::distribution(ui, s);
                        } else {
                            caption(ui, s, &mut a.log);
                            let each = ((ui.available_height() - 34.) / 2.).max(26.);
                            histogram(ui, s, each, a.log, &mut a.value, &mut a.scroll);
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.strong(tr("Entropie locale"));
                            let min = s.blocks[s.profile.min].entropy;
                            let max = s.blocks[s.profile.max].entropy;
                            ui.label(small(say!(
                                "Min. {min:.3}   ·   Max. {max:.3}   ·   0 à 8 bits/octet" => "Min. {min:.3}   ·   Max. {max:.3}   ·   0 to 8 bits/byte"
                            )));
                        });
                        let remaining = (ui.available_height() - 4.).max(26.);
                        target = curve(ui, s, remaining, t.base, &mut a.cursor, a.summary);
                    },
                );
                if compact {
                    return;
                }
                ui.separator();
            }
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), h),
                Layout::top_down(Align::Min),
                |ui| {
                    if a.summary {
                        if let Some(selection) = summary::turns(ui, s, t.base, &mut a.cursor) {
                            target = Some(selection);
                        }
                    } else {
                        byte = table(
                            ui,
                            s,
                            &mut a.by_count,
                            &mut a.value,
                            &mut a.scroll,
                            &mut a.table,
                        );
                    }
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
    if refresh {
        t.analyze_range(t.analysis.scope.clone().unwrap_or(0..t.doc.len()));
    } else if let Some(selection) = run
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
    #[test]
    fn project_restores_typed_frequencies_and_accepts_older_views() -> io::Result<()> {
        use hexaforge_core::statistics::histogram::Kind;
        let mut tab = Tab::default();
        tab.doc
            .replace(0..0, vec![8, 0, 1, 0, 2, 0, 3, 7], "Données")?;
        tab.analysis.settings = Settings {
            bins: 3,
            low: "1".into(),
            high: "3".into(),
            ..Settings::new(Kind::U16, true)
        };
        tab.analysis.summary = true;
        tab.cursor.select(1..7);
        tab.analyze(true)?;
        let saved = tab.analysis.state().unwrap();
        let data = serde_json::to_string(&saved)?;
        let mut view = Analysis::default();
        view.restore(&serde_json::from_str(&data)?, &tab.doc);
        assert_eq!(view.state(), Some(saved));
        tab.analysis = view;
        tab.cursor.go(0, false, 8);
        tab.analyze_range(tab.analysis.scope.clone().unwrap());
        let stats = tab.analysis.job.take().unwrap().join()?;
        let hist = stats.histogram.as_ref().unwrap();
        assert_eq!(hist.counts, [1, 1, 1]);
        assert_eq!(hist.first, [Some(1), Some(3), Some(5)]);
        assert_eq!(Frequency(&stats).len(), 3);
        let mut json: serde_json::Value = serde_json::from_str(&data)?;
        let map = json.as_object_mut().unwrap();
        map.remove("settings");
        map.remove("summary");
        map.remove("maps");
        let old: SavedAnalysis = serde_json::from_value(json)?;
        assert_eq!(old.settings, Settings::default());
        assert!(!old.summary);
        Ok(())
    }
}
