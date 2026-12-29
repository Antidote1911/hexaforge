use crate::interface::say;
use crate::interface::tr;
use crate::{
    addressing::Base,
    query::{Mode, Settings},
    tab::{Search, SearchOptions, Tab},
    theme::*,
};
use eframe::egui::*;
use hexaforge_search::{Matches, Selection};
use std::{ops::Range, sync::Arc};

const HISTORY: usize = 32;
const HISTORY_BYTES: usize = 8 << 20;
const COLORS: [[u8; 3]; 8] = [
    [255, 181, 78],
    [61, 211, 207],
    [206, 154, 255],
    [136, 206, 94],
    [255, 129, 158],
    [108, 173, 255],
    [234, 212, 110],
    [241, 134, 97],
];

#[derive(Clone, PartialEq)]
struct Request {
    query: String,
    settings: Settings,
    options: SearchOptions,
    within: bool,
    scope: Option<Range<u64>>,
    big: bool,
    replacement: Option<(String, bool)>,
}
impl Request {
    fn new(s: &Search) -> Self {
        Self {
            query: s.query.clone(),
            settings: s.settings,
            options: s.options,
            within: s.within,
            scope: s.scope.clone(),
            big: s.big,
            replacement: s.replace.then(|| (s.replacement.clone(), s.pad)),
        }
    }
    fn bytes(&self) -> usize {
        self.query.len() + self.replacement.as_ref().map_or(0, |(text, _)| text.len())
    }
    fn restore(&self, t: &mut Tab) {
        let s = &mut t.search;
        s.clear();
        s.settings = self.settings;
        s.options = self.options;
        s.query.clone_from(&self.query);
        s.within = self.within;
        s.scope.clone_from(&self.scope);
        s.big = self.big;
        t.big = self.big;
        s.replace = self.replacement.is_some();
        if let Some((replacement, pad)) = &self.replacement {
            s.replacement.clone_from(replacement);
            s.pad = *pad;
        }
    }
    fn label(&self) -> String {
        let mode = match self.settings.mode {
            Mode::Hex => "Hex",
            Mode::Text => self.settings.encoding.label(),
            Mode::Number => tr("Nombre"),
        };
        let mut label = format!("{mode} · {}", preview(&self.query));
        if self.settings.approximate() {
            label.push_str(&format!(" · ≥ {} %", self.settings.similarity));
        }
        if let Some((replacement, _)) = &self.replacement {
            label.push_str(" → ");
            label.push_str(if replacement.is_empty() { "∅" } else { "" });
            label.push_str(&preview(replacement));
        }
        label
    }
    fn details(&self, base: Base) -> String {
        let scope = match &self.scope {
            Some(r) => format!(
                "0x{:X} → 0x{:X}",
                base.display(r.start),
                base.display(r.end - 1)
            ),
            None if self.within => tr("Sélection actuelle").into(),
            None => tr("Tout le document").into(),
        };
        let order = if self.big { "BE" } else { "LE" };
        say!(
            "{scope} · {order} · alignement {} o" => "{scope} · {order} · alignment {} B",
            self.settings.alignment
        )
    }
}
fn preview(s: &str) -> String {
    let mut chars = s.chars();
    let mut result = chars
        .by_ref()
        .take(56)
        .collect::<String>()
        .replace(['\r', '\n'], " ");
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

struct Group {
    id: u64,
    request: Request,
    hits: Arc<Matches>,
    width: u64,
    included: Selection,
    index: u64,
    color: [u8; 3],
    visible: bool,
}
impl Group {
    fn color(&self) -> Color32 {
        let [r, g, b] = self.color;
        Color32::from_rgb(r, g, b)
    }
}

#[derive(Default)]
pub(crate) struct Groups {
    history: Vec<Request>,
    kept: Vec<Group>,
    serial: u64,
    open: bool,
}
impl Groups {
    pub fn invalidate(&mut self) {
        self.kept.clear();
        for r in &mut self.history {
            r.scope = None;
        }
    }
    pub fn highlight(&self, pos: u64) -> Option<Color32> {
        self.kept
            .iter()
            .rev()
            .find(|g| {
                g.visible
                    && g.hits
                        .predecessor(pos)
                        .is_some_and(|(_, at)| pos - at < g.width)
            })
            .map(Group::color)
    }
    pub fn current(&mut self, hits: &Arc<Matches>, index: u64) {
        if let Some(g) = self.kept.iter_mut().find(|g| Arc::ptr_eq(hits, &g.hits)) {
            g.index = index;
        }
    }
    pub fn stash(&mut self, hits: &Arc<Matches>, included: &mut Selection) {
        if let Some(g) = self.kept.iter_mut().find(|g| Arc::ptr_eq(hits, &g.hits)) {
            g.included = std::mem::take(included);
        }
    }
}

impl Search {
    pub fn remember(&mut self) {
        let request = Request::new(self);
        let history = &mut self.groups.history;
        history.retain(|r| *r != request);
        let mut size = request.bytes();
        if size > HISTORY_BYTES {
            return;
        }
        history.insert(0, request);
        history.truncate(HISTORY);
        for i in 1..history.len() {
            size += history[i].bytes();
            if size > HISTORY_BYTES {
                history.truncate(i);
                break;
            }
        }
    }

    fn keep(&mut self) {
        let n = self.groups.kept.len();
        if self.hits.is_empty()
            || n == COLORS.len()
            || self
                .groups
                .kept
                .iter()
                .any(|g| Arc::ptr_eq(&g.hits, &self.hits))
        {
            return;
        }
        let color = COLORS
            .iter()
            .find(|&&c| !self.groups.kept.iter().any(|g| c == g.color))
            .copied()
            .unwrap_or(COLORS[n]);
        self.groups.serial += 1;
        self.groups.kept.push(Group {
            id: self.groups.serial,
            request: Request::new(self),
            hits: self.hits.clone(),
            width: self.width,
            included: Selection::default(),
            index: self.index.unwrap_or(0),
            color,
            visible: true,
        });
        self.groups.open = true;
    }

    pub fn keep_button(&mut self, ui: &mut Ui) {
        let kept = self
            .groups
            .kept
            .iter()
            .any(|g| Arc::ptr_eq(&g.hits, &self.hits));
        let full = self.groups.kept.len() == COLORS.len();
        if ui
            .add_enabled(
                kept || !full,
                Button::new(if kept {
                    tr("Conservé")
                } else {
                    tr("Conserver")
                }),
            )
            .on_hover_text(tr(
                "Conserver les résultats dans un groupe pour ce document",
            ))
            .on_disabled_hover_text(tr(
                "Huit groupes conservés. Retirez un groupe pour en ajouter un autre.",
            ))
            .clicked()
        {
            if kept {
                self.groups.open = true;
            } else {
                self.keep();
            }
        }
    }

    pub(super) fn group_buttons(&mut self, ui: &mut Ui, base: Base) -> Option<usize> {
        let groups = &mut self.groups;
        let mut recall = None;
        ui.menu_button(tr("Historique"), |ui| {
            if groups.history.is_empty() {
                ui.label(small(tr("Aucune recherche dans cet onglet")));
                return;
            }
            ui.set_width(385.);
            let mut remove = None;
            ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                for (i, request) in groups.history.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui
                            .small_button("×")
                            .on_hover_text(tr("Oublier cette recherche"))
                            .clicked()
                        {
                            remove = Some(i);
                        }
                        if ui
                            .add(Button::new(request.label()).truncate().frame(false))
                            .on_hover_text(say!(
                                "Relancer la recherche\n{}" => "Run the search again\n{}",
                                request.details(base)
                            ))
                            .clicked()
                        {
                            recall = Some(i);
                            ui.close();
                        }
                    });
                }
            });
            if let Some(i) = remove {
                groups.history.remove(i);
            }
            ui.separator();
            if ui.button(tr("Effacer l’historique")).clicked() {
                groups.history.clear();
                ui.close();
            }
        });
        let n = groups.kept.len();
        ui.toggle_value(&mut groups.open, format!("{} ({n})", tr("Groupes")));
        recall
    }
}

pub(super) fn recall(t: &mut Tab, i: usize) -> std::io::Result<()> {
    let request = t.search.groups.history[i].clone();
    request.restore(t);
    t.start_search()
}

fn activate(t: &mut Tab, group: usize, rank: u64) {
    let g = &t.search.groups.kept[group];
    if !Arc::ptr_eq(&g.hits, &t.search.hits) {
        g.request.clone().restore(t);
        let s = &mut t.search;
        let g = &mut s.groups.kept[group];
        s.hits = g.hits.clone();
        s.width = g.width;
        s.included = std::mem::take(&mut g.included);
    }
    t.clear_columns();
    t.search.jump(&mut t.cursor, rank);
    t.reason = Some(tr("Groupe de recherche"));
}

// Count ranks at the boundaries so dense result sets cost the same as sparse ones.
fn histogram(hits: &Matches, len: u64, bins: usize) -> Vec<u64> {
    let mut prev = 0;
    (1..=bins)
        .map(|i| {
            let end = (i as u128 * u128::from(len)).div_ceil(bins as u128) as u64;
            let rank = end
                .checked_sub(1)
                .and_then(|at| hits.predecessor(at))
                .map_or(0, |(i, _)| i + 1);
            let count = rank - prev;
            prev = rank;
            count
        })
        .collect()
}
fn nearest(hits: &Matches, at: u64) -> u64 {
    let Some((i, before)) = hits.predecessor(at) else {
        return 0;
    };
    if hits
        .get(i + 1)
        .is_some_and(|after| after - at < at - before)
    {
        i + 1
    } else {
        i
    }
}

fn map(ui: &mut Ui, g: &Group, len: u64, base: Base) -> Option<u64> {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 31.), Sense::click_and_drag());
    let painter = ui.painter();
    painter.rect_filled(rect, 3., colors().panel);
    let rect = rect.shrink(3.);
    let bins = ((rect.width() / 3.) as usize)
        .clamp(1, 256)
        .min(len as usize);
    let counts = histogram(&g.hits, len, bins);
    let max = counts.iter().max().copied().unwrap_or(1) as f32;
    let dx = rect.width() / bins as f32;
    for (i, count) in counts.into_iter().enumerate().filter(|(_, c)| *c != 0) {
        let x = rect.left() + dx * (i as f32 + 0.5);
        let h = 4. + (rect.height() - 4.) * (count as f32).ln_1p() / max.ln_1p();
        painter.vline(
            x,
            rect.bottom() - h..=rect.bottom(),
            ((dx - 1.).max(1.), g.color()),
        );
    }
    let x =
        rect.left() + rect.width() * (g.hits.get(g.index).unwrap_or(0) as f64 / len as f64) as f32;
    painter.vline(x, rect.y_range(), (1.5, colors().text));
    let p = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos())?;
    let f = ((p.x - rect.left()) / rect.width()).clamp(0., 1.);
    let index = nearest(&g.hits, (f as f64 * len as f64) as u64);
    let clicked = response.clicked() || response.dragged();
    response.on_hover_text(format!(
        "Occurrence {} · 0x{:X}",
        index + 1,
        base.display(g.hits.get(index)?)
    ));
    clicked.then_some(index)
}

pub(super) fn show(parent: &Ui, t: &mut Tab) {
    let mut open = t.search.groups.open;
    if !open {
        return;
    }
    let mut jump = None;
    let mut remove = None;
    let ctx = parent.ctx();
    crate::secondary::tool(
        ctx,
        Id::unique(("find-groups", t.id)),
        tr("Groupes de recherche"),
        &mut open,
        parent.is_enabled(),
        |window| {
            window
                .default_pos(ctx.content_rect().center() - vec2(265., 160.))
                .default_width(530.)
                .min_width(400.)
        },
        |ui| {
            ui.label(small(tr(
                "Cliquez sur la carte pour rejoindre le résultat le plus proche.",
            )));
            ui.label(small(tr(
                "Les groupes sont retirés à la modification du document.",
            )));
            ui.separator();
            if t.search.groups.kept.is_empty() {
                ui.label(tr(
                    "Choisissez « Conserver » dans le panneau des occurrences.",
                ));
            }
            ScrollArea::vertical().max_height(420.).show(ui, |ui| {
                for (i, g) in t.search.groups.kept.iter_mut().enumerate() {
                    let active = Arc::ptr_eq(&g.hits, &t.search.hits);
                    let count = g.hits.len();
                    let color = g.color();
                    let id = ui.make_persistent_id((t.id, g.id));
                    collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, true)
                        .show_header(ui, |ui| {
                            ui.color_edit_button_srgb(&mut g.color);
                            ui.checkbox(&mut g.visible, "")
                                .on_hover_text(tr("Surligner dans la grille"));
                            if ui
                                .small_button("×")
                                .on_hover_text(tr("Retirer le groupe"))
                                .clicked()
                            {
                                remove = Some(i);
                            }
                            ui.label(mono(format!("{} / {count}", g.index + 1), color));
                            if ui
                                .add(Button::selectable(active, g.request.label()).truncate())
                                .on_hover_text(tr("Activer la recherche et sa liste d’occurrences"))
                                .clicked()
                            {
                                jump = Some((i, g.index));
                            }
                        })
                        .body(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(small(g.request.details(t.base)));
                                if count < g.hits.total() {
                                    ui.colored_label(
                                        colors().warning,
                                        say!("Liste limitée sur {}" => "List limited, {} in total", g.hits.total()),
                                    );
                                }
                                if ui.small_button(tr("Préc.")).clicked() {
                                    jump = Some((i, g.index.checked_sub(1).unwrap_or(count - 1)));
                                }
                                if ui.small_button(tr("Suiv.")).clicked() {
                                    jump = Some((i, (g.index + 1) % count));
                                }
                            });
                            if let Some(rank) = map(ui, g, t.doc.len(), t.base) {
                                jump = Some((i, rank));
                            }
                        });
                    ui.separator();
                }
            });
        },
    );
    t.search.groups.open = open;
    if let Some(i) = remove {
        t.search.groups.kept.remove(i);
    } else if let Some((group, rank)) = jump {
        activate(t, group, rank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document, Snapshot};
    use std::{
        io,
        time::{Duration, Instant},
    };

    fn test_tab() -> Tab {
        Tab {
            doc: Document::from_bytes(b"abc abc abc".to_vec(), Access::Resizable),
            ..Tab::default()
        }
    }

    fn wait(t: &mut Tab) -> io::Result<()> {
        let until = Instant::now() + Duration::from_secs(5);
        while t.search.job.is_some() {
            assert!(Instant::now() < until);
            std::thread::sleep(Duration::from_millis(1));
            t.poll()?;
        }
        Ok(())
    }

    #[test]
    fn pinned_groups_keep_index_selection_scope_and_colors_until_an_edit() -> io::Result<()> {
        let mut t = test_tab();
        t.cursor.select(2..11);
        t.search.within = true;
        t.search.settings.mode = Mode::Text;
        t.search.query = "abc".into();
        t.search.replace = true;
        t.search.replacement = "xyz".into();
        t.start_search()?;
        wait(&mut t)?;
        t.search.keep();
        t.search.keep();
        assert_eq!(t.search.groups.kept.len(), 1);
        t.search.jump(&mut t.cursor, 1);
        t.search.included.toggle(0);
        t.search.within = false;
        t.search.settings.mode = Mode::Hex;
        t.search.query = "62".into();
        t.search.replace = false;
        t.start_search()?;
        wait(&mut t)?;
        t.search.keep();
        let groups = &t.search.groups;
        assert_eq!(groups.kept[0].index, 1);
        assert_ne!(groups.highlight(4), groups.highlight(5));
        assert_eq!(groups.highlight(0), None);
        t.search.groups.kept[1].visible = false;
        assert_eq!(t.search.groups.highlight(4), t.search.groups.highlight(5));
        activate(&mut t, 0, 1);
        assert_eq!(t.cursor.selection(11), Some(8..11));
        assert_eq!(t.search.scope, Some(2..11));
        assert_eq!(t.search.settings.mode, Mode::Text);
        assert!(t.search.replace && !t.search.included.contains(0));
        assert_eq!(t.search.groups.history.len(), 2);
        t.replace_match()?;
        assert!(t.search.groups.kept.is_empty());
        assert_eq!(t.search.groups.history.len(), 2);
        assert!(t.search.groups.history.iter().all(|r| r.scope.is_none()));
        Ok(())
    }

    #[test]
    fn history_recalls_the_settings_and_runs_without_applying_a_replacement() -> io::Result<()> {
        let mut t = test_tab();
        t.big = true;
        t.search.query = "61".into();
        t.search.replacement = "FF".into();
        t.search.pad = true;
        t.search.replace = true;
        t.search.settings.alignment = 8;
        t.start_search()?;
        wait(&mut t)?;
        t.search.query = "GG".into();
        assert!(t.start_search().is_err());
        t.big = false;
        t.search.replace = false;
        t.search.pad = false;
        t.search.settings.alignment = 1;
        recall(&mut t, 0)?;
        wait(&mut t)?;
        assert!(t.big && t.search.pad && t.search.replace && !t.doc.dirty());
        assert_eq!(t.search.hits.len(), 2);
        assert_eq!(t.search.groups.history.len(), 1);
        for n in 0..50 {
            t.search.query = format!("{n:02X}");
            t.search.remember();
        }
        assert_eq!(t.search.groups.history.len(), HISTORY);
        assert_eq!(t.search.groups.history[0].query, "31");
        Ok(())
    }

    #[test]
    fn histograms_count_starts_once_and_position_even_at_large_offsets() -> io::Result<()> {
        let doc = test_tab().doc;
        let hits = hexaforge_search::scan(doc.snapshot(), 0..11, b"b", |_, _| true)?;
        assert_eq!(histogram(&hits, 11, 3), vec![1, 1, 1]);
        assert_eq!(nearest(&hits, 0), 0);
        assert_eq!(nearest(&hits, 3), 0);
        assert_eq!(nearest(&hits, 4), 1);
        assert_eq!(nearest(&hits, 11), 2);
        let len = 5u64 << 30;
        let data = Snapshot::repeated(vec![0], len)?.concat(doc.snapshot())?;
        let hits = hexaforge_search::scan(&data, len..len + 11, b"b", |_, _| true)?;
        assert_eq!(histogram(&hits, len + 11, 4), vec![0, 0, 0, 3]);
        assert_eq!(nearest(&hits, len + 5), 1);
        assert_eq!(histogram(&hits, u64::MAX, 256).iter().sum::<u64>(), 3);
        Ok(())
    }
}
