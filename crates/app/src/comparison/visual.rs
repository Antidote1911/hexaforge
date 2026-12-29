use super::{
    Comparison, Kind, Report, Row, Tab,
    panel::{bounds, description},
};
use crate::interface::say;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use hexaforge_models::{Field, Model};
use std::{ops::Range, sync::Arc};

fn span(row: &Row, k: usize) -> &Range<u64> {
    if k == 0 { &row.a } else { &row.b }
}
fn extent(report: &Report, k: usize) -> Range<u64> {
    match (report.rows.first(), report.rows.last()) {
        (Some(a), Some(b)) => span(a, k).start..span(b, k).end,
        _ => 0..0,
    }
}
fn index_at(report: &Report, k: usize, at: u64) -> Option<usize> {
    let i = report.rows.partition_point(|r| span(r, k).end <= at);
    report
        .rows
        .get(i)
        .filter(|r| span(r, k).contains(&at))
        .map(|_| i)
}
fn translate(report: &Report, k: usize, at: u64) -> u64 {
    let Some(i) = index_at(report, k, at) else {
        return extent(report, 1 - k).end;
    };
    let row = &report.rows[i];
    let other = span(row, 1 - k);
    other.start + (at - span(row, k).start).min((other.end - other.start).saturating_sub(1))
}
fn bin(range: &Range<u64>, at: usize, width: usize) -> u64 {
    range.start + ((range.end - range.start) as u128 * at as u128 / width as u128) as u64
}
fn difference(report: &Report, k: usize, r: &Range<u64>) -> Option<usize> {
    let i = report.differences.partition_point(|&i| {
        let s = span(&report.rows[i], k);
        if s.is_empty() {
            s.start < r.start
        } else {
            s.end <= r.start
        }
    });
    report
        .differences
        .get(i)
        .copied()
        .filter(|&j| span(&report.rows[j], k).start < r.end)
}
fn stripe(report: &Report, k: usize, range: &Range<u64>, x: usize, width: usize) -> Option<usize> {
    let a = bin(range, x, width);
    let b = bin(range, x + 1, width);
    let end = b.max(a.saturating_add(1));
    let highlight = difference(report, k, &(a..end));
    if x + 1 == width && highlight.is_none() {
        return report
            .differences
            .last()
            .copied()
            .filter(|&j| span(&report.rows[j], k).start == range.end);
    }
    highlight
}
fn focus(row: &Row, k: usize, t: &Tab) -> u64 {
    let r = span(row, k);
    t.cursor
        .selection(t.doc.len())
        .map(|s| s.start)
        .filter(|at| r.contains(at))
        .unwrap_or(r.start)
}
fn graph(ui: &mut Ui, report: &Report, current: Option<usize>, k: usize) -> Option<Jump> {
    let r = extent(report, k);
    let (area, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 25.), Sense::click_and_drag());
    let p = ui.painter_at(area);
    p.rect_filled(area, 2., colors().surface);
    let width = (area.width() as usize).clamp(1, 2048);
    let dx = area.width() / width as f32;
    let x = |i: usize| area.left() + (i as f32 + 0.5) * dx;
    let mut previous = None;
    let mut from = 0;
    for i in 0..=width {
        let kind = if i < width {
            stripe(report, k, &r, i, width).map(|j| report.rows[j].kind)
        } else {
            None
        };
        if kind != previous {
            if let Some(old) = previous {
                let c = description(old).1;
                p.rect_filled(
                    Rect::from_min_max(
                        pos2(x(from) - dx * 0.5, area.top() + 3.),
                        pos2(x(i) - dx * 0.5, area.bottom() - 3.),
                    ),
                    0.,
                    c,
                );
            }
            from = i;
            previous = kind;
        }
    }
    if let Some(row) = current.and_then(|i| report.rows.get(i)) {
        let s = span(row, k);
        let point = |at: u64| {
            area.left()
                + area.width() * ((at - r.start) as f64 / (r.end - r.start).max(1) as f64) as f32
        };
        let marker = Rect::from_min_max(
            pos2(point(s.start) - 1.5, area.top()),
            pos2(point(s.end) + 1.5, area.bottom()),
        )
        .intersect(area);
        p.rect_stroke(marker, 0., (1., Color32::WHITE), StrokeKind::Inside);
    }
    let pos = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos())?;
    let i = (((pos.x - area.left()) / dx) as usize).min(width - 1);
    let at = bin(&r, i, width);
    let j = stripe(report, k, &r, i, width).or_else(|| index_at(report, k, at))?;
    let row = &report.rows[j];
    let clicked = response.clicked() || response.dragged();
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{}\nA  {}\nB  {}",
            description(row.kind).0,
            bounds(&row.a),
            bounds(&row.b)
        ));
    clicked.then(|| {
        if row.kind == Kind::Equal {
            let other = translate(report, k, at);
            Jump::Locate(k, at, other)
        } else {
            Jump::Block(k, j)
        }
    })
}

#[derive(Default)]
pub(crate) struct Scroll {
    pub top: u64,
    wheel: f32,
}
impl Scroll {
    pub fn page(&mut self, ui: &mut Ui, area: Rect, count: u64, per_page: u64) -> bool {
        let old = self.top;
        let limit = count.saturating_sub(per_page);
        self.top = self.top.min(limit);
        if ui.rect_contains_pointer(area) && ui.is_enabled() {
            self.wheel -= ui.input(|i| i.smooth_scroll_delta.y) / 21.;
            let n = self.wheel.trunc() as i64;
            self.top = self.top.saturating_add_signed(n).min(limit);
            self.wheel -= n as f32;
        }
        if limit > 0 {
            let bar = Rect::from_min_max(pos2(area.right() - 11., area.top()), area.max);
            let response = ui.interact(bar, ui.make_persistent_id("bar"), Sense::click_and_drag());
            let h = (bar.height() * per_page as f32 / count as f32).clamp(9., bar.height().max(9.));
            if let Some(pt) = response.interact_pointer_pos() {
                let f = ((pt.y - bar.top() - h / 2.) / (bar.height() - h).max(1.)).clamp(0., 1.);
                self.top = ((f as f64 * limit as f64) as u64).min(limit);
            }
            let y = bar.top() + (bar.height() - h) * (self.top as f64 / limit as f64) as f32;
            ui.painter().rect_filled(bar, 2., colors().background);
            ui.painter().rect_filled(
                Rect::from_min_size(pos2(bar.left() + 2., y), vec2(7., h)),
                3.,
                colors().muted,
            );
        }
        old != self.top
    }
}
struct Entry {
    path: Arc<str>,
    range: Range<u64>,
    value: String,
}
struct Fields {
    report: Arc<hexaforge_models::Report>,
    entries: Vec<Entry>,
    paths: std::collections::HashMap<Arc<str>, usize>,
}
impl Fields {
    fn new(report: Arc<hexaforge_models::Report>) -> Self {
        fn visit(parent: &Field, out: &mut Vec<Entry>) {
            for child in &parent.children {
                out.push(Entry {
                    path: Arc::from(child.path.as_str()),
                    range: child.range.clone(),
                    value: child.value.chars().take(100).collect(),
                });
                visit(child, out);
            }
        }
        let mut entries = Vec::new();
        visit(&report.root, &mut entries);
        let paths = entries
            .iter()
            .enumerate()
            .map(|(i, f)| (f.path.clone(), i))
            .collect();
        Self {
            report,
            entries,
            paths,
        }
    }
}
pub(super) struct Views {
    pub open: bool,
    pub reveal: bool,
    stacked: bool,
    models: bool,
    link_files: bool,
    link_fields: bool,
    files: [Scroll; 2],
    fields: [Scroll; 2],
    cache: [Option<Fields>; 2],
}
impl Default for Views {
    fn default() -> Self {
        Self {
            open: false,
            reveal: false,
            stacked: false,
            models: false,
            link_files: true,
            link_fields: true,
            files: Default::default(),
            fields: Default::default(),
            cache: Default::default(),
        }
    }
}
enum Jump {
    Block(usize, usize),
    Locate(usize, u64, u64),
    Select(usize, Range<u64>, Option<Range<u64>>),
}
impl Views {
    pub fn toggled(&mut self) {
        self.reveal = self.open;
        if !self.open {
            self.cache = Default::default();
        }
    }
    fn collect(&mut self, k: usize, t: &mut Tab) {
        if !matches!(t.structure.current_model(), Model::Source(_)) {
            t.structure.refresh(&t.doc);
        }
        let Some(report) = t.structure.snapshot(t.doc.revision()) else {
            self.cache[k] = None;
            return;
        };
        if self.cache[k]
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(&old.report, &report))
        {
            self.cache[k] = Some(Fields::new(report));
            self.fields[k] = Scroll::default();
        }
    }
    fn matching(&self, k: usize, index: usize) -> Option<usize> {
        let row = self.cache[k].as_ref()?.entries.get(index)?;
        self.cache[1 - k].as_ref()?.paths.get(&row.path).copied()
    }
    fn model_pane(
        &mut self,
        ui: &mut Ui,
        report: &Report,
        k: usize,
        t: &Tab,
        current: Option<usize>,
    ) -> Option<Jump> {
        let Some(list) = &self.cache[k] else {
            ui.label(small(tr(
                "Aucun résultat de modèle. Utilisez Ctrl+T ou exécutez un modèle sur cet onglet.",
            )));
            return None;
        };
        let entries = &list.entries;
        let area = ui.available_rect_before_wrap();
        let n = ((area.height() / 23.) as usize).max(1);
        if self.reveal
            && let Some(row) = current.and_then(|i| report.rows.get(i))
        {
            let at = focus(row, k, t);
            if let Some((idx, _)) = entries.iter().enumerate().min_by_key(|(_, f)| {
                let d = if f.range.contains(&at) {
                    0
                } else {
                    at.abs_diff(f.range.start).saturating_add(1)
                };
                (d, f.range.end - f.range.start)
            }) {
                self.fields[k].top = idx.saturating_sub(n / 3) as u64;
            }
        }
        let changed = self.fields[k].page(ui, area, entries.len() as u64, n as u64);
        let start = self.fields[k].top as usize;
        if changed && self.link_fields {
            self.fields[1 - k].top = self.matching(k, start).unwrap_or(start) as u64;
            ui.ctx().request_repaint();
        }
        let mut jump = None;
        ui.set_max_width((area.width() - 15.).max(40.));
        for (i, f) in entries.iter().enumerate().skip(start).take(n) {
            let partner = self
                .link_fields
                .then(|| self.matching(k, i))
                .flatten()
                .and_then(|j| self.cache[1 - k].as_ref()?.entries.get(j));
            let hit = difference(report, k, &f.range);
            let color = hit.map_or(colors().text, |j| description(report.rows[j].kind).1);
            let line = format!(
                "0x{:08X}   {}    {}",
                t.base.display(f.range.start),
                f.path,
                f.value
            );
            let selected = t.cursor.selection(t.doc.len()).as_ref() == Some(&f.range);
            let y = area.top() + (i - start) as f32 * 23.;
            let rect = Rect::from_min_size(pos2(area.left(), y), vec2(ui.available_width(), 21.));
            let response = ui.interact(rect, ui.make_persistent_id(("field", i)), Sense::click());
            let p = ui.painter_at(rect);
            if selected || response.hovered() {
                p.rect_filled(rect, 2., colors().selection);
            }
            p.text(
                rect.left_center() + vec2(4., 0.),
                Align2::LEFT_CENTER,
                &line,
                FontId::monospace(13.),
                color,
            );
            if response
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&line)
                .clicked()
            {
                jump = Some(Jump::Select(
                    k,
                    f.range.clone(),
                    partner.map(|p| p.range.clone()),
                ));
            }
        }
        jump
    }
    fn data_pane(
        &mut self,
        ui: &mut Ui,
        report: &Report,
        k: usize,
        t: &Tab,
        current: Option<usize>,
    ) -> Option<Jump> {
        let range = extent(report, k);
        if range.is_empty() {
            ui.label(small(tr("Plage vide")));
            return None;
        }
        let area = ui.available_rect_before_wrap();
        let n = ((area.height() / 22.) as u64).max(1);
        let digits = format!("{:08X}", t.base.max(t.doc.len())).len();
        let columns = (((area.width() - digits as f32 * 8.6 - 38.) / 32.) as u64).clamp(1, 32);
        let count = (range.end - range.start).div_ceil(columns);
        if self.reveal
            && let Some(row) = current.and_then(|i| report.rows.get(i))
        {
            let pos = focus(row, k, t).saturating_sub(range.start);
            self.files[k].top = (pos / columns).saturating_sub(n / 3);
        }
        let changed = self.files[k].page(ui, area, count, n);
        let top = range.start + self.files[k].top * columns;
        if changed && self.link_files {
            let other = extent(report, 1 - k);
            let mapped = translate(report, k, top).saturating_sub(other.start);
            self.files[1 - k].top = mapped / columns;
            ui.ctx().request_repaint();
        }
        let end = top.saturating_add(n * columns).min(range.end);
        let Ok(bytes) = t.doc.snapshot().window(top..end) else {
            ui.label(tr("Lecture indisponible"));
            return None;
        };
        let selected = t.cursor.selection(t.doc.len());
        let clip = area.is_positive().then_some(area)?;
        let p = ui.painter_at(clip);
        let mut jump = None;
        for (i, line) in bytes.chunks(columns as usize).enumerate() {
            let at = top + i as u64 * columns;
            let y = area.top() + i as f32 * 22.;
            let mut x = area.left() + digits as f32 * 8.6 + 11.;
            p.text(
                pos2(area.left(), y + 10.),
                Align2::LEFT_CENTER,
                format!("{:0digits$X}", t.base.display(at)),
                FontId::monospace(13.),
                colors().muted,
            );
            for (j, b) in line.iter().enumerate() {
                let pos = at + j as u64;
                let kind =
                    index_at(report, k, pos).map_or(Kind::Equal, |idx| report.rows[idx].kind);
                let tint = if kind == Kind::Equal {
                    colors().text
                } else {
                    description(kind).1
                };
                let r = Rect::from_min_size(pos2(x, y), vec2(23., 20.));
                let response = ui.interact(r, ui.make_persistent_id(("byte", pos)), Sense::click());
                if selected.as_ref().is_some_and(|s| s.contains(&pos)) || response.hovered() {
                    p.rect_filled(r, 2., colors().selection);
                } else if kind != Kind::Equal {
                    p.rect_filled(r, 1., tint.gamma_multiply(0.14));
                }
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    b.map_or_else(|| "--".into(), |v| format!("{v:02X}")),
                    FontId::monospace(14.),
                    tint,
                );
                let ch = b.filter(|v| v.is_ascii_graphic()).map_or('·', char::from);
                let ax =
                    area.left() + digits as f32 * 8.6 + 16. + columns as f32 * 23. + j as f32 * 8.;
                p.text(
                    pos2(ax, y + 10.),
                    Align2::LEFT_CENTER,
                    ch,
                    FontId::monospace(13.),
                    tint,
                );
                if response.clicked() {
                    let at = translate(report, k, pos);
                    let other = self
                        .link_files
                        .then(|| at..at.saturating_add(1).min(extent(report, 1 - k).end));
                    jump = Some(Jump::Select(k, pos..pos + 1, other));
                }
                x += 23.;
            }
        }
        jump
    }
}

impl Comparison {
    pub(super) fn visual_panel(
        &mut self,
        parent: &Ui,
        tabs: &mut [Tab],
        pair: [usize; 2],
        active: &mut usize,
        report: &Report,
    ) {
        let mut open = self.visual.open;
        let mut jump = None;
        let mut navigate = None;
        let current = self.current;
        let v = &mut self.visual;
        let ctx = parent.ctx();
        crate::secondary::tool(
            ctx,
            Id::unique("visual-diff"),
            tr("Comparaison visuelle"),
            &mut open,
            parent.is_enabled(),
            |window| {
                window
                    .default_size(vec2(958., 530.))
                    .min_size(vec2(490., 360.))
                    .default_pos(ctx.content_rect().center() - vec2(479., 265.))
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .selectable_value(&mut v.stacked, false, tr("Côte à côte"))
                        .changed()
                    {
                        v.reveal = true;
                    }
                    if ui
                        .selectable_value(&mut v.stacked, true, tr("Superposés"))
                        .changed()
                    {
                        v.reveal = true;
                    }
                    ui.separator();
                    v.reveal |= ui
                        .selectable_value(&mut v.models, false, tr("Octets"))
                        .changed();
                    v.reveal |= ui
                        .selectable_value(&mut v.models, true, tr("Modèles"))
                        .changed();
                    ui.separator();
                    ui.label(small(tr("SYNCHRONISER")));
                    ui.checkbox(&mut v.link_files, tr("Fichiers"));
                    ui.checkbox(&mut v.link_fields, tr("Résultats de modèles"));
                });
                ui.horizontal_wrapped(|ui| {
                    for kind in [Kind::Removed, Kind::Changed, Kind::Added] {
                        let (name, color) = description(kind);
                        ui.colored_label(color, name);
                    }
                    ui.separator();
                    let n = report.differences.len();
                    ui.label(mono(
                        say!("{n} écarts" => "{n} differences"),
                        colors().accent,
                    ));
                    if ui
                        .add_enabled(n > 0, Button::new(tr("Précédent")))
                        .clicked()
                    {
                        navigate = Some(true);
                    }
                    if ui.add_enabled(n > 0, Button::new(tr("Suivant"))).clicked() {
                        navigate = Some(false);
                    }
                    if let Some(row) = current.and_then(|i| report.rows.get(i)) {
                        ui.label(small(format!(
                            "A  {}    B  {}",
                            bounds(&row.a),
                            bounds(&row.b)
                        )));
                    }
                });
                ui.separator();
                if v.models {
                    for (k, i) in pair.into_iter().enumerate() {
                        v.collect(k, &mut tabs[i]);
                    }
                }
                let area = ui.available_rect_before_wrap();
                let mut panes = [area, area];
                if v.stacked {
                    panes[0].max.y = area.center().y - 4.;
                    panes[1].min.y = area.center().y + 4.;
                } else {
                    panes[0].max.x = area.center().x - 6.;
                    panes[1].min.x = area.center().x + 6.;
                }
                ui.allocate_rect(area, Sense::hover());
                for k in 0..2 {
                    ui.scope_builder(
                        UiBuilder::new()
                            .id_salt(("diff-view", k))
                            .max_rect(panes[k]),
                        |ui| {
                            ui.set_clip_rect(ui.clip_rect().intersect(panes[k]));
                            ui.spacing_mut().item_spacing.y = 2.;
                            let t = &tabs[pair[k]];
                            let side = if k == 0 { "A" } else { "B" };
                            ui.add(
                                Label::new(
                                    RichText::new(format!("{side}   {}", t.title())).strong(),
                                )
                                .truncate(),
                            );
                            if let Some(target) = graph(ui, report, current, k) {
                                jump = Some(target);
                            }
                            let response = if v.models {
                                v.model_pane(ui, report, k, t, current)
                            } else {
                                v.data_pane(ui, report, k, t, current)
                            };
                            if let Some(j) = response {
                                jump = Some(j);
                            }
                        },
                    );
                }
                v.reveal = false;
            },
        );
        v.open = open;
        if !open {
            v.cache = Default::default();
        }
        if let Some(prev) = navigate {
            let _ = self.navigate(tabs, prev);
        }
        if let Some(jump) = jump {
            match jump {
                Jump::Locate(k, at, other) => {
                    let i = pair[k];
                    if pair[0] != pair[1] {
                        let tab = &mut tabs[pair[1 - k]];
                        tab.clear_columns();
                        tab.cursor.select(other..other + 1);
                    }
                    tabs[i].clear_columns();
                    tabs[i].cursor.select(at..at + 1);
                    tabs[i].reason = Some(tr("Comparaison visuelle"));
                    self.current = index_at(report, k, at);
                    self.visual.reveal = true;
                    self.scroll = true;
                    *active = i;
                }
                Jump::Block(k, i) => {
                    self.select(tabs, pair, i, k);
                    self.scroll = true;
                    *active = pair[k];
                }
                Jump::Select(k, range, other) => {
                    if let Some(r) = other
                        && pair[0] != pair[1]
                    {
                        tabs[pair[1 - k]].clear_columns();
                        tabs[pair[1 - k]].cursor.select(r);
                    }
                    self.current = index_at(report, k, range.start);
                    self.scroll = true;
                    tabs[pair[k]].clear_columns();
                    tabs[pair[k]].cursor.select(range);
                    tabs[pair[k]].reason = Some(tr("Comparaison visuelle"));
                    *active = pair[k];
                }
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report() -> Report {
        Report {
            rows: vec![
                Row {
                    a: 100..120,
                    b: 200..220,
                    kind: Kind::Equal,
                },
                Row {
                    a: 120..120,
                    b: 220..229,
                    kind: Kind::Added,
                },
                Row {
                    a: 120..132,
                    b: 229..241,
                    kind: Kind::Equal,
                },
                Row {
                    a: 132..136,
                    b: 241..241,
                    kind: Kind::Removed,
                },
            ],
            differences: vec![1, 3],
        }
    }
    #[test]
    fn synchronized_offsets_skip_additions_and_deletions() {
        let r = report();
        assert_eq!(translate(&r, 0, 110), 210);
        assert_eq!(translate(&r, 0, 120), 229);
        assert_eq!(translate(&r, 1, 227), 120);
        assert_eq!(translate(&r, 1, 230), 121);
        assert_eq!(translate(&r, 0, 133), 241);
        assert_eq!(index_at(&r, 1, 241), None);
    }
    #[test]
    fn graph_keeps_single_insertions_and_final_zero_width_ranges_visible() {
        let r = report();
        assert_eq!(stripe(&r, 0, &extent(&r, 0), 20, 36), Some(1));
        assert_eq!(stripe(&r, 1, &extent(&r, 1), 40, 41), Some(3));
        assert_eq!(stripe(&r, 1, &extent(&r, 1), 0, 41), None);
        assert_eq!(bin(&(1..u64::MAX), 2048, 2048), u64::MAX);
    }
}
