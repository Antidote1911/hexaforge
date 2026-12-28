use crate::interface::tr;
use crate::{tab::Tab, theme::*};
use eframe::egui::*;
use std::io;

fn row_height() -> f32 {
    15. * grid_scale() + 4. + grid_spacing()
}
const HEAD: f32 = 32.;
fn decoded_step() -> f32 {
    11. * grid_width()
}
const SCROLL: f32 = 14.;

mod cells;
mod input;
mod options;
pub use cells::CellEdit;
pub use input::Insertions;
mod pages;
mod ruler;
pub use options::{Format, LayoutOptions};
#[derive(Default, Clone)]
pub struct Grid {
    aligned: Option<u64>,
    pub pages: pages::Pages,
    page_start: u64,
    cell_anchor: Option<std::ops::Range<u64>>,
    pub right: bool,
    pub format: Format,
    top: u64,
    pub cols: u64,
    pub rows: u64,
    pub(crate) scroll: Vertical,
    wide: bool,
    /// Byte width while the line before the right column is dragged.
    splitting: Option<u16>,
}
mod scroll;
pub use scroll::{Scrolling, Vertical};
impl Grid {
    pub fn align_to(&mut self, at: u64) {
        self.aligned = Some(at);
    }
    pub fn visible(&self, cursor: u64, len: u64) -> std::ops::Range<u64> {
        let page = self.pages.window(cursor, len);
        let start = page
            .start
            .saturating_add(self.top.saturating_mul(self.cols))
            .min(page.end);
        start..start.saturating_add(self.rows * self.cols).min(page.end)
    }
    pub fn center(&mut self, cursor: u64, len: u64) {
        let page = self.pages.window(cursor, len);
        self.page_start = page.start;
        self.top = ((cursor - page.start) / self.cols.max(1)).saturating_sub(self.rows / 2);
    }
    fn resize(&mut self, cols: u64, rows: u64) {
        if self.cols != cols {
            self.top = self.top.saturating_mul(self.cols) / cols;
            self.cols = cols;
        }
        self.rows = rows;
    }
    fn reveal(&mut self, offset: u64) {
        let row = offset / self.cols;
        if row < self.top || row - self.top >= self.rows {
            self.top = if row.abs_diff(self.top) < self.rows + 2 {
                if row < self.top {
                    row
                } else {
                    row + 1 - self.rows
                }
            } else {
                row.saturating_sub(self.rows / 2)
            };
        }
    }
}

struct Metrics {
    cols: usize,
    group: usize,
    addr: f32,
    step: f32,
    ascii: f32,
    width: f32,
    digits: usize,
    head: f32,
    right_step: f32,
    decoded: f32,
    decode_step: f32,
    cells_x: f32,
    layout: LayoutOptions,
    reverse: bool,
}
impl Metrics {
    fn new(width: f32, len: u64, options: &LayoutOptions) -> Self {
        let ruler = options.ruler;
        let digits = ruler.digits(len);
        let width_digits = ruler
            .address(crate::addressing::Base(0), 0, 1, digits, false)
            .len();
        let addr =
            (width_digits as f32 * 9.5).max(ruler.title().len() as f32 * 7.5) * grid_width() + 34.;
        let gap = if options.group == 1 {
            0.
        } else {
            options.gap as f32
        };
        let gaps = |n: usize| ((n - 1) / options.group) as f32 * gap;
        let left = options.left.width(options.controls) * grid_width();
        let right_step = if options.two {
            options.right.width(options.controls) * grid_width()
        } else {
            0.
        };
        let extra = if options.utf8 { decoded_step() } else { 0. };
        let per_byte = options
            .cells
            .map_or(0., |cell| cell.width() / cell.size as f32);
        let space = width
            - if options.cells.is_some() { 28. } else { 0. }
            - addr
            - 20.
            - if options.two { 28. } else { 0. }
            - if options.utf8 { 28. } else { 0. };
        let cols = if options.columns == 0 {
            [64, 48, 32, 24, 16, 8, 4]
                .into_iter()
                .find(|&n| (n as f32 * (left + right_step + extra + per_byte) + gaps(n)) <= space)
                .unwrap_or(4)
        } else {
            options.columns
        };
        let cols = cols.max(options.cells.map_or(1, |c| c.size));
        let group = options.group.min(cols);
        // Room of one byte in the two main columns.
        let room = (space - gaps(cols)) / cols as f32 - extra - per_byte;
        let (step, right_step) = if options.hex_step == 0 || !options.two {
            ((room - right_step).clamp(left, left + 12.), right_step)
        } else {
            let tight = right_step * 0.88;
            let least = left * 0.8;
            let step = (f32::from(options.hex_step) / 100.).clamp(least, (room - tight).max(left));
            (step, (room - step).clamp(tight, right_step * 1.5))
        };
        let ascii = addr + step * cols as f32 + gaps(cols) + 28.;
        let decoded = ascii
            + if options.two {
                cols as f32 * right_step + 28.
            } else {
                0.
            };
        let end = if options.utf8 {
            decoded + cols as f32 * extra
        } else if options.two {
            ascii + cols as f32 * right_step
        } else {
            ascii - 28.
        };
        let cells_x = end + 28.;
        let end = if options.cells.is_some() {
            cells_x + cols as f32 * per_byte
        } else {
            end
        };
        Self {
            cells_x,
            cols,
            group,
            addr,
            step,
            ascii,
            width: (end + 16.).max(width),
            digits,
            head: if ruler.visible { HEAD } else { 0. },
            right_step,
            decoded,
            decode_step: decoded_step(),
            layout: *options,
            reverse: options.reverse,
        }
    }
    /// Byte width that puts the line before the right column at `x`.
    fn step_at(&self, x: f32) -> u16 {
        let line = self.ascii - 15.;
        let step = self.step + (x - line) / self.cols as f32;
        (step * 100.).round().clamp(1., f32::from(u16::MAX)) as u16
    }
    fn fit_decoded(&mut self) {
        let step = 20. * grid_width();
        let growth = self.cols as f32 * (step - self.decode_step);
        self.decode_step = step;
        self.cells_x += growth;
        let end = if let Some(cell) = self.layout.cells {
            self.cells_x + cell.width() * (self.cols / cell.size) as f32
        } else {
            self.cells_x - 28.
        };
        self.width = self.width.max(end + 16.);
    }
    fn visual(&self, col: usize) -> usize {
        if self.reverse {
            col / self.group * self.group + self.group - 1 - col % self.group
        } else {
            col
        }
    }
    fn left_x(&self, col: usize) -> f32 {
        self.addr
            + (col as f32 + 0.5) * self.step
            + if self.group == 1 {
                0.
            } else {
                (col / self.group) as f32 * self.layout.gap as f32
            }
    }
    fn hex_x(&self, col: usize) -> f32 {
        self.left_x(self.visual(col))
    }
    fn ascii_x(&self, col: usize) -> f32 {
        self.ascii + (col as f32 + 0.5) * self.right_step
    }
    fn decoded_x(&self, col: usize) -> f32 {
        self.decoded + (col as f32 + 0.5) * self.decode_step
    }
    fn hit(&self, pos: Vec2, top: u64, len: u64) -> Option<(u64, bool)> {
        if pos.x < self.addr || pos.y < self.head {
            return None;
        }
        let cells = self.layout.cells.filter(|_| pos.x >= self.cells_x);
        let decoded = self.layout.utf8 && pos.x >= self.decoded - 10.;
        let ascii = self.layout.two && pos.x >= self.ascii - 10.;
        let col = if let Some(cell) = cells {
            ((pos.x - self.cells_x) / cell.width()).floor() as usize * cell.size
        } else if decoded {
            ((pos.x - self.decoded) / self.decode_step).floor() as usize
        } else if ascii {
            ((pos.x - self.ascii) / self.right_step).floor() as usize
        } else {
            self.visual((0..self.cols).find(|&c| pos.x <= self.left_x(c) + self.step / 2. + 2.)?)
        };
        if col >= self.cols {
            return None;
        }
        let row = top.checked_add(((pos.y - self.head) / row_height()).floor() as u64)?;
        let offset = row.checked_mul(self.cols as u64)?.checked_add(col as u64)?;
        if cells.is_some() && offset >= len {
            return None;
        }
        (row <= len / self.cols as u64).then_some((offset.min(len), ascii && cells.is_none()))
    }
}
pub fn show(
    ui: &mut Ui,
    tab: &mut Tab,
    options: &LayoutOptions,
    prompt: &mut Option<crate::dialog::Prompt>,
    surface: &mut crate::editing::Surface,
) -> io::Result<()> {
    let len = tab.doc.len();
    options.sync(tab);
    tab.graph_banner(ui);
    let mut effective = *options;
    if let Some(sheet) = &tab.charset {
        effective.controls = sheet.size > 16
            || sheet.font().family == FontFamily::Proportional
            || sheet
                .symbols
                .iter()
                .any(|&c| unicode_width::UnicodeWidthChar::width(c).is_some_and(|n| n > 1));
    }
    if let Some(step) = tab.grid.splitting {
        effective.hex_step = step;
    }
    effective.ruler.sector = tab.nav.sector_size().unwrap_or(options.ruler.sector);
    let mut m = Metrics::new(ui.available_width() - SCROLL, tab.base.max(len), &effective);
    m.reverse &= !tab.big;
    if options.utf8 && options.wide_chars && tab.grid.wide {
        m.fit_decoded();
    }
    let rect = ui.available_rect_before_wrap();
    let line = (rect.left() + m.ascii - 15.).min(rect.right());
    crate::learning::mark(
        ui.ctx(),
        crate::learning::Spot::Bytes,
        Rect::from_min_max(rect.min, pos2(line, rect.bottom())),
    );
    crate::learning::mark(
        ui.ctx(),
        crate::learning::Spot::Characters,
        Rect::from_min_max(
            pos2(line, rect.top()),
            pos2(
                (line + 30. + m.cols as f32 * m.right_step).min(rect.right()),
                rect.bottom(),
            ),
        ),
    );
    let bar = Rect::from_min_max(
        pos2(rect.right() - SCROLL, rect.top() + m.head),
        rect.right_bottom(),
    );
    let height = (rect.height()
        - if m.width > rect.width() - SCROLL {
            14.
        } else {
            0.
        })
    .max(1.);
    let grid = &mut tab.grid;
    let page = grid.pages.window(tab.cursor.pos, len);
    let rel = tab.cursor.pos.saturating_sub(page.start);
    let span = page.end - page.start;
    let page_changed = grid.page_start != page.start;
    grid.page_start = page.start;
    if page_changed {
        grid.top = 0;
    }
    let rows = (((height - m.head) / row_height()).floor() as u64).max(1);
    let resized = grid.cols != m.cols as u64 || grid.rows != rows;
    let was_visible =
        grid.cols != 0 && (grid.top..grid.top + grid.rows).contains(&(rel / grid.cols));
    let first = grid.cols == 0;
    if grid.cols != m.cols as u64 {
        tab.columns.block = None;
    }
    grid.resize(m.cols as u64, rows);
    if first && tab.mapping.is_some() {
        grid.top = rel / grid.cols;
    }
    let last = if page.end == len {
        span
    } else {
        span.saturating_sub(1)
    } / grid.cols;
    let limit = (last + 1).saturating_sub(grid.rows);
    let reveal = std::mem::take(&mut tab.cursor.reveal);
    if reveal || page_changed || (resized && was_visible) {
        grid.reveal(rel);
    }
    if let Some(at) = grid.aligned.take() {
        grid.top = at.saturating_sub(page.start) / grid.cols;
    }
    let motion = grid.scroll.vertical(
        ui,
        options.scrolling,
        bar,
        (rows, row_height()),
        limit,
        &mut grid.top,
    );
    let body = Rect::from_min_max(rect.min, pos2(bar.left(), rect.bottom()));
    ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
        motion
            .area(options.scrolling)
            .show(ui, |ui| {
                motion.apply(ui);
                let mut split = false;
                let (r, _) = ui.allocate_exact_size(vec2(m.width, height), Sense::hover());
                let response = ui.interact(
                    r,
                    ui.scope_id().with("grid-editor-body"),
                    Sense::click_and_drag(),
                );
                surface.response = Some(response.clone());
                if m.layout.two {
                    let x = r.left() + m.ascii - 15.;
                    let line = Rect::from_x_y_ranges(x - 3.0..=x + 3.0, r.y_range());
                    let edge = ui
                        .interact(
                            line,
                            ui.scope_id().with("grid-column-edge"),
                            Sense::click_and_drag(),
                        )
                        .on_hover_cursor(CursorIcon::ResizeHorizontal);
                    if edge.double_clicked() {
                        tab.grid.splitting = None;
                        surface.hex_step = Some(0);
                    } else if edge.dragged()
                        && let Some(at) = edge.interact_pointer_pos()
                    {
                        tab.grid.splitting = Some(m.step_at(at.x - r.left()));
                        ui.ctx().request_repaint();
                    } else if let Some(step) = tab.grid.splitting.take() {
                        surface.hex_step = Some(step);
                        ui.ctx().request_repaint();
                    }
                    split = edge.hovered() || edge.dragged();
                }
                if response.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Text);
                }
                let pointer = ui.input(|i| i.pointer.interact_pos());
                let pressed = response.is_pointer_button_down_on()
                    && ui.input(|i| i.pointer.primary_pressed());
                if pressed {
                    tab.grid.cell_anchor = None;
                }
                if let Some(pos) = pointer
                    && (pressed
                        || response.dragged_by(PointerButton::Primary)
                        || response.clicked())
                {
                    let delta = pos - r.min;
                    if response.dragged() && (delta.y < m.head || delta.y > height) {
                        tab.grid.top = tab
                            .grid
                            .top
                            .saturating_add_signed(if delta.y < m.head { -1 } else { 1 })
                            .min(limit);
                        ui.ctx().request_repaint();
                    }
                    if let Some((at, ascii)) = m.hit(
                        vec2(delta.x, delta.y.clamp(m.head, height.max(m.head))),
                        tab.grid.top,
                        span,
                    ) && (delta.y >= m.head || response.dragged())
                    {
                        let at = page.start
                            + if page.end < len {
                                at.min(span.saturating_sub(1))
                            } else {
                                at
                            };
                        tab.grid.right = ascii;
                        options.sync(tab);
                        if tab.columns.active() || ui.input(|i| i.modifiers.alt) {
                            let point = crate::columns::grid_point(at, &page, tab.grid.cols)?;
                            let anchor = tab
                                .columns
                                .anchor(point, pressed && !ui.input(|i| i.modifiers.shift));
                            let block = hexaforge_editor::columns::Block::grid(
                                page.clone(),
                                tab.grid.cols,
                                anchor,
                                point,
                            )?;
                            tab.columns.set(
                                &tab.doc,
                                &mut tab.cursor,
                                block,
                                Some((tab.grid.cols, page.start)),
                            );
                        } else if let Some(cell) = options.cells.filter(|_| delta.x >= m.cells_x) {
                            let end = at.saturating_add(cell.size as u64).min(page.end);
                            if response.dragged()
                                && let Some(anchor) = &tab.grid.cell_anchor
                            {
                                if at >= anchor.start {
                                    tab.cursor.go(anchor.start, false, len);
                                    tab.cursor.go(end - 1, true, len);
                                } else {
                                    tab.cursor.go(anchor.end - 1, false, len);
                                    tab.cursor.go(at, true, len);
                                }
                            } else if ui.input(|i| i.modifiers.shift) {
                                let anchor = tab.cursor.anchor.unwrap_or(tab.cursor.pos);
                                tab.cursor
                                    .go(if at >= anchor { end - 1 } else { at }, true, len);
                            } else {
                                tab.grid.cell_anchor = Some(at..end);
                                tab.cursor.select(at..end);
                            }
                            if response.double_clicked()
                                && tab.save.is_none()
                                && tab.doc.capabilities().overwrite
                            {
                                if end - at != cell.size as u64 {
                                    return Err(io::Error::other(tr(
                                        "Cellule incomplète en fin de plage",
                                    )));
                                }
                                *prompt = Some(
                                    crate::dialog::Dialog::Cell(CellEdit::new(tab, at, cell)?)
                                        .into(),
                                );
                            }
                        } else {
                            tab.cursor.go(
                                at,
                                ui.input(|i| i.modifiers.shift) || response.dragged(),
                                len,
                            );
                        }
                        tab.cursor.reveal = false;
                    }
                }
                #[cfg(target_os = "linux")]
                if response.drag_stopped_by(PointerButton::Primary) || response.clicked() {
                    tab.primary = Some(crate::clipboard::PrimaryEvent::Publish);
                } else if response.clicked_by(PointerButton::Middle)
                    && let Some(pos) = pointer
                    && pos.y >= r.min.y + m.head
                    && let Some((at, right)) = m.hit(pos - r.min, tab.grid.top, span)
                    && (at < span || page.end == len)
                {
                    tab.primary = Some(crate::clipboard::PrimaryEvent::Paste {
                        at: page.start + at,
                        right,
                    });
                }
                if reveal && m.width > body.width() {
                    let col = (rel % tab.grid.cols) as usize;
                    let x = if tab.grid.right {
                        m.ascii_x(col)
                    } else {
                        m.hex_x(col)
                    };
                    ui.scroll_to_rect(
                        Rect::from_center_size(r.min + vec2(x, m.head), vec2(m.step, row_height())),
                        None,
                    );
                }
                if let Some(pos) = response.hover_pos()
                    && !response.dragged()
                    && let Some((at, _)) = m.hit(pos - r.min, tab.grid.top, span)
                    && at < span
                {
                    let at = at + page.start;
                    let mut text = tab.book.tooltip(at, tab.cursor.pos);
                    if let Some(Some(preview)) = tab.graph_preview(at..at + 1).first() {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        let source = tab.doc.snapshot().inspect(at..at + 1)?[0]
                            .byte()
                            .map(|b| format!("{b:02X}"))
                            .unwrap_or_else(|| "??".into());
                        text.push_str(&format!(
                            "{}  {source} → {preview:02X}",
                            crate::interface::tr("Surcouche du graphe")
                        ));
                    }
                    if let Some(reason) = tab
                        .doc
                        .snapshot()
                        .inspect(at..at + 1)?
                        .first()
                        .and_then(|v| v.missing())
                    {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        text.push_str(reason.label());
                    }
                    if let Some(cell) = options.cells.filter(|_| pos.x - r.left() >= m.cells_x) {
                        if !text.is_empty() {
                            text.push('\n');
                        }
                        let data = tab
                            .doc
                            .snapshot()
                            .preview(at, (page.end - at).min(cell.size as u64))?;
                        let value = cell
                            .value(&data, tab.big, options.lower)
                            .unwrap_or_else(|| tr("Cellule incomplète").into());
                        text.push_str(&format!("{}   ·   {value}", cell.title(tab.big)));
                        if tab.doc.capabilities().overwrite && data.len() == cell.size {
                            text.push_str(tr("\nDouble-clic pour modifier"));
                        }
                    }
                    if let Some(field) = tab.structure.hover(at, tab.base) {
                        if !text.is_empty() {
                            text.push_str("\n\n");
                        }
                        text.push_str(&field);
                    }
                    if !text.is_empty() {
                        response.on_hover_text_at_pointer(text);
                    }
                }
                let wide = draw(ui.painter_at(r), r, &m, tab, page, surface)?;
                if split {
                    let x = r.left() + m.ascii - 15.;
                    ui.painter_at(r)
                        .vline(x, r.y_range(), (2., colors().accent));
                }
                motion.marker(ui, body);
                if tab.grid.wide != wide {
                    tab.grid.wide = wide;
                    ui.ctx().request_repaint();
                }
                Ok(())
            })
            .inner
    })
    .inner
}

fn missing_cell(reason: Option<hexaforge_core::Unavailable>, single: bool) -> &'static str {
    use hexaforge_core::Unavailable::*;
    match (reason, single) {
        (Some(Denied), true) => "×",
        (Some(Denied), false) => "XX",
        (Some(ReadError), true) => "!",
        (Some(ReadError), false) => "!!",
        (_, true) => "–",
        (_, false) => "--",
    }
}

fn draw(
    p: Painter,
    r: Rect,
    m: &Metrics,
    tab: &Tab,
    page: std::ops::Range<u64>,
    surface: &mut crate::editing::Surface,
) -> io::Result<bool> {
    let mut wide = false;
    let grid = &tab.grid;
    let len = tab.doc.len();
    let start = page.start + grid.top * grid.cols;
    let end = start
        .saturating_add((grid.rows + 1) * grid.cols)
        .min(page.end);
    let extended = if m.layout.utf8 {
        end.saturating_add(3).min(len)
    } else {
        end
    };
    let states = tab.doc.snapshot().inspect(start..extended)?;
    let bytes: Vec<_> = states.iter().map(|state| state.byte()).collect();
    let saved = if m.layout.changes && tab.doc.dirty() && start < tab.doc.saved().len() {
        tab.doc
            .saved()
            .inspect(start..end.min(tab.doc.saved().len()))?
            .into_iter()
            .map(|cell| cell.byte())
            .collect()
    } else {
        vec![]
    };
    let sel = tab.cursor.selection(len);
    let is_selected = |pos: u64| {
        (page.start..page.end).contains(&pos)
            && (tab.columns.contains(pos) || sel.as_ref().is_some_and(|s| s.contains(&pos)))
    };
    let mut frame = Vec::new();
    let preview = tab.graph_preview(start..end);
    let marks = tab.book.highlight(tab.cursor.pos, start..end);
    let fields = tab.structure.highlights(start..end);
    let addr = r.left() + m.addr - 14.;
    let sep = r.left() + m.ascii - 15.;
    let text = |x: f32, y: f32, s: String, size: f32, color: Color32| {
        p.text(
            r.min + vec2(x, y),
            Align2::CENTER_CENTER,
            s,
            grid_font(size),
            color,
        );
    };
    let ruler = m.layout.ruler;
    if ruler.visible {
        p.rect_filled(
            Rect::from_min_size(r.min, vec2(r.width(), m.head)),
            0.,
            colors().panel,
        );
        p.hline(r.x_range(), r.top() + m.head, (1., colors().border));
        text(
            (m.addr - 14.) / 2.,
            m.head / 2.,
            ruler.title().into(),
            12.,
            colors().muted,
        );
        for c in 0..m.cols {
            let Some(tick) = ruler.column(c, m.layout.lower) else {
                continue;
            };
            text(
                m.hex_x(c),
                m.head / 2.,
                tick,
                13.,
                if c as u64 == tab.cursor.pos.saturating_sub(page.start) % grid.cols {
                    colors().accent
                } else {
                    colors().muted
                },
            );
        }
        if m.layout.two {
            text(
                m.ascii + 20.,
                m.head / 2.,
                tab.charset
                    .as_ref()
                    .filter(|_| m.layout.right == Format::Chars)
                    .map_or_else(
                        || m.layout.right.label().into(),
                        |s| s.indicator.chars().take(6).collect(),
                    ),
                12.,
                colors().muted,
            );
        }
        if m.layout.utf8 {
            text(
                m.decoded + 20.,
                m.head / 2.,
                "UTF-8".into(),
                12.,
                colors().muted,
            );
        }

        if let Some(cell) = m.layout.cells {
            p.vline(
                r.left() + m.cells_x - 14.,
                r.y_range(),
                (1., colors().border),
            );
            p.text(
                r.min + vec2(m.cells_x + 1., m.head / 2.),
                Align2::LEFT_CENTER,
                cell.title(tab.big),
                grid_font(12.),
                colors().muted,
            );
        }
    }
    for i in 0..=grid.rows {
        let row = grid.top + i;
        if row > (page.end - page.start) / grid.cols {
            break;
        }
        let offset = page.start + row * grid.cols;
        if offset == page.end && page.end < len {
            break;
        }
        let y = m.head + (i as f32 + 0.5) * row_height();
        let active = tab.cursor.pos.saturating_sub(page.start) / grid.cols == row;
        if active && m.layout.line {
            p.rect_filled(
                Rect::from_min_size(
                    r.min + vec2(0., y - row_height() / 2.),
                    vec2(r.width(), row_height()),
                ),
                0.,
                colors().row,
            );
        }
        text(
            (m.addr - 14.) / 2.,
            y,
            ruler.address(tab.base, offset, grid.cols, m.digits, m.layout.lower),
            14.,
            if active {
                colors().accent
            } else {
                colors().muted
            },
        );
        if let Some(cell) = m.layout.cells {
            let from = (offset - start) as usize;
            let to = from + (page.end - offset).min(grid.cols) as usize;
            cells::draw_row(
                &p,
                r.min + vec2(m.cells_x, y),
                cell,
                &bytes[from..to],
                offset,
                tab,
                (m.layout.lower, surface.shows_position()),
            );
        }
        for col in 0..m.cols {
            if col as u64 > page.end - offset || (page.end < len && col as u64 == page.end - offset)
            {
                break;
            }
            let pos = offset + col as u64;
            let index = (pos - start) as usize;
            let value = bytes.get(index).and_then(Option::as_ref);
            let reason = states.get(index).and_then(|v| v.missing());
            let changed = m.layout.changes
                && tab.doc.dirty()
                && value != saved.get(index).and_then(Option::as_ref);
            let caret = tab.cursor.pos == pos || tab.columns.caret(pos);
            let selected = is_selected(pos);
            let hit = if tab.expressions.active {
                tab.expressions.highlight(pos)
            } else {
                tab.search.highlight(pos)
            };
            let group = tab
                .rules
                .highlight(pos..pos + 1)
                .or_else(|| tab.detection.classification.highlight(pos..pos + 1))
                .or_else(|| tab.search.groups.highlight(pos));
            let tint = value.and_then(|v| tab.colors.color(pos..pos + 1, Some(*v)));
            let bookmark = marks.get(index).copied().flatten();
            for zone in 0..=2 {
                let ascii = zone == 1;
                let decoded = zone == 2;
                if (ascii && !m.layout.two) || (decoded && !m.layout.utf8) {
                    continue;
                }
                let format = if ascii { m.layout.right } else { m.layout.left };
                let active_cell = caret && !decoded && tab.grid.right == ascii;
                let x = if decoded {
                    m.decoded_x(col)
                } else if ascii {
                    m.ascii_x(col)
                } else {
                    m.hex_x(col)
                };
                let w = if decoded {
                    m.decode_step
                } else if ascii {
                    m.right_step
                } else {
                    m.step
                };
                let cell = Rect::from_center_size(r.min + vec2(x, y), vec2(w, row_height()));
                if let Some(Some(bg)) = fields.get(index) {
                    p.rect_filled(cell, 0., *bg);
                }
                if let Some((range, color)) = &tab.structure.parent
                    && range.contains(&pos)
                {
                    p.rect_filled(cell, 0., color.gamma_multiply(0.14));
                    p.hline(cell.x_range(), cell.top() + 0.5, (1., *color));
                }
                if let Some((bg, _)) = bookmark {
                    p.rect_filled(cell, 0., bg);
                }
                if let Some((range, color)) = &tab.structure.focus
                    && range.contains(&pos)
                {
                    p.rect_filled(cell, 0., color.gamma_multiply(0.28));
                    p.hline(cell.x_range(), cell.bottom() - 1., (1., *color));
                }
                let mirror = caret && !active_cell && m.layout.cursor && surface.shows_position();
                if selected || hit || group.is_some() || mirror {
                    p.rect_filled(
                        cell,
                        0.,
                        if selected || mirror {
                            colors().selection
                        } else if let Some(color) = group {
                            color.gamma_multiply(0.26)
                        } else {
                            colors().mark()
                        },
                    );
                }
                if selected {
                    // Displayed neighbours: byte groups may be reversed.
                    let place = |c| if zone == 0 { m.visual(c) } else { c };
                    let shown = place(col);
                    let near = |c: Option<usize>| {
                        c.map(place)
                            .filter(|&c| c < m.cols)
                            .map(|c| offset + c as u64)
                    };
                    let edges = Edges::new(
                        is_selected,
                        pos,
                        near(shown.checked_sub(1)),
                        near(Some(shown + 1)),
                        grid.cols,
                    );
                    let gap = if zone == 0 {
                        m.left_x(shown + 1) - m.left_x(shown) - m.step
                    } else {
                        0.
                    };
                    if gap > 0. && !edges.right {
                        p.rect_filled(
                            Rect::from_min_size(cell.right_top(), vec2(gap, cell.height())),
                            0.,
                            colors().selection,
                        );
                    }
                    edges.lines(cell, gap, &mut frame);
                }
                let overlay = if zone == 0 {
                    preview.get(index).copied().flatten()
                } else {
                    None
                };
                if overlay.is_some() {
                    p.rect_filled(cell, 0., colors().value.gamma_multiply(0.25));
                    p.hline(cell.x_range(), cell.top() + 1., (1.7, colors().value));
                }
                let inverted = active_cell && surface.paint(&p, cell, pos == tab.cursor.pos);
                if mirror {
                    p.rect_stroke(
                        cell.shrink(0.5),
                        1.,
                        (1., colors().accent),
                        StrokeKind::Inside,
                    );
                }
                if changed || hit || group.is_some() {
                    let inset = if active_cell && surface.underlined() {
                        4.
                    } else {
                        1.5
                    };
                    p.hline(
                        cell.shrink(2.).x_range(),
                        cell.bottom() - inset,
                        (
                            1.5,
                            if changed {
                                colors().warning
                            } else {
                                group.unwrap_or(colors().value)
                            },
                        ),
                    );
                }
                let pins = tab.doc.pins();
                if pins[0] == Some(pos) {
                    p.vline(cell.left() + 1., cell.y_range(), (2., colors().value));
                }
                if pins[1] == Some(pos) {
                    p.vline(cell.right() - 1., cell.y_range(), (2., colors().warning));
                }
                let s = if active_cell
                    && let Some(partial) = options::partial(&tab.cursor, format, m.layout.lower)
                {
                    partial
                } else if let Some(v) = overlay.or(value.copied()) {
                    if decoded {
                        let glyph = decode_utf8(&bytes[index..]);
                        if m.layout.wide_chars && !wide && !glyph.is_ascii() {
                            wide = unicode_width::UnicodeWidthStr::width(glyph.as_str()) > 1;
                        }
                        glyph
                    } else if format == Format::Chars
                        && let Some(sheet) = &tab.charset
                    {
                        sheet.glyph(v).to_string()
                    } else {
                        format.display(v, m.layout.lower, m.layout.controls)
                    }
                } else if pos < len {
                    missing_cell(reason, decoded || format == Format::Chars).into()
                } else if caret && surface.shows_position() {
                    "_".into()
                } else {
                    String::new()
                };
                let color = if inverted {
                    colors().background
                } else if overlay.is_some() {
                    colors().value
                } else if selected {
                    colors().selected()
                } else if changed
                    || hit
                    || reason.is_some_and(|s| s != hexaforge_core::Unavailable::Gap)
                {
                    colors().warning
                } else if let Some(tint) = tint {
                    tint
                } else if let Some((_, fg)) = bookmark {
                    fg
                } else if value.is_none() || (m.layout.zeros && value == Some(&0)) || s == "·" {
                    colors().zero
                } else if decoded || format == Format::Chars {
                    colors().value
                } else {
                    colors().text
                };
                if !decoded
                    && format == Format::Chars
                    && let Some(sheet) = &tab.charset
                {
                    p.with_clip_rect(cell.intersect(p.clip_rect())).text(
                        r.min + vec2(x, y),
                        Align2::CENTER_CENTER,
                        s,
                        sheet.font(),
                        color,
                    );
                } else {
                    text(x, y, s, 15., color);
                }
                if col != 0 && ruler.boundaries && pos.is_multiple_of(ruler.sector) {
                    p.hline(cell.x_range(), cell.top() + 1., (2., colors().accent));
                }
            }
        }
        if let Some(stroke) = ruler.rule(offset, grid.cols) {
            p.hline(r.x_range(), r.top() + y - row_height() / 2., stroke);
        }
    }
    for line in frame {
        p.line_segment(line, (1., colors().accent));
    }
    if !ruler.visible && m.layout.cells.is_some() {
        p.vline(
            r.left() + m.cells_x - 14.,
            r.y_range(),
            (1., colors().border),
        );
    }
    p.vline(addr, r.y_range(), (1., colors().border));
    if m.layout.two {
        p.vline(sep, r.y_range(), (1., colors().border));
    }
    if m.layout.utf8 {
        p.vline(
            r.left() + m.decoded - 15.,
            r.y_range(),
            (1., colors().border),
        );
    }
    if m.layout.separators {
        for col in (m.group..m.cols).step_by(m.group) {
            let x = (m.left_x(col - 1) + m.left_x(col)) * 0.5;
            p.vline(r.left() + x, r.y_range(), (1., colors().border));
        }
    }
    Ok(wide)
}

/// Sides of a selected cell that belong to the outline of the selection.
/// `above` and `below` also cover the gap before the next cell of the row.
#[derive(Debug, PartialEq)]
struct Edges {
    left: bool,
    right: bool,
    above: [bool; 2],
    below: [bool; 2],
}
impl Edges {
    fn new(
        selected: impl Fn(u64) -> bool,
        pos: u64,
        left: Option<u64>,
        right: Option<u64>,
        cols: u64,
    ) -> Self {
        let on = |pos: Option<u64>| pos.is_some_and(&selected);
        let joined = on(right);
        let side = |shift: fn(u64, u64) -> Option<u64>| {
            let same = on(shift(pos, cols));
            let next = on(right.and_then(|p| shift(p, cols)));
            [!same, joined && !(same && next)]
        };
        Self {
            left: !on(left),
            right: !joined,
            above: side(u64::checked_sub),
            below: side(u64::checked_add),
        }
    }
    fn lines(&self, cell: Rect, gap: f32, out: &mut Vec<[Pos2; 2]>) {
        if self.left {
            out.push([cell.left_top(), cell.left_bottom()]);
        }
        if self.right {
            out.push([cell.right_top(), cell.right_bottom()]);
        }
        for ([same, next], y) in [(self.above, cell.top()), (self.below, cell.bottom())] {
            if same {
                out.push([pos2(cell.left(), y), pos2(cell.right(), y)]);
            }
            if next && gap > 0. {
                out.push([pos2(cell.right(), y), pos2(cell.right() + gap, y)]);
            }
        }
    }
}

fn decode_utf8(data: &[Option<u8>]) -> String {
    let Some(Some(first)) = data.first() else {
        return "–".into();
    };
    let len = match first {
        32..=126 => 1,
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        0x80..=0xbf => return "·".into(),
        0..=31 | 127 => return "·".into(),
        _ => return "�".into(),
    };
    let mut buf = [0; 4];
    for (i, b) in buf.iter_mut().enumerate().take(len) {
        let Some(Some(v)) = data.get(i) else {
            return "�".into();
        };
        *b = *v;
    }
    std::str::from_utf8(&buf[..len]).unwrap_or("�").into()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn outline_follows_a_selection_that_spans_rows() {
        // Columns 2 and 3 of the first row, then 0 to 2 of the second.
        let selected = |pos: u64| (2..7).contains(&pos);
        let edges = |pos: u64| {
            let col = pos % 4;
            Edges::new(
                selected,
                pos,
                (col > 0).then(|| pos - 1),
                (col < 3).then(|| pos + 1),
                4,
            )
        };
        let check = |pos, left, right, above, below| {
            let expected = Edges {
                left,
                right,
                above,
                below,
            };
            assert_eq!(edges(pos), expected, "{pos}");
        };
        check(2, true, false, [true, true], [false, true]);
        check(3, false, true, [true, false], [true, false]);
        check(4, true, false, [true, true], [true, true]);
        check(5, false, false, [true, true], [true, true]);
        check(6, false, true, [false, false], [true, false]);
        let mut lines = Vec::new();
        let cell = Rect::from_min_size(Pos2::ZERO, vec2(20., 24.));
        edges(2).lines(cell, 4., &mut lines);
        // Left, top, and both sides of the gap.
        assert_eq!(lines.len(), 4);
    }
    #[test]
    fn dragging_the_column_line_shares_the_room() {
        let mut options = LayoutOptions::default();
        let auto = Metrics::new(960., 4096, &options);
        let line = auto.ascii - 15.;
        for shift in [-40., -10., 0., 10.] {
            options.hex_step = auto.step_at(line + shift);
            let m = Metrics::new(960., 4096, &options);
            assert_eq!(m.cols, auto.cols);
            assert!((m.ascii - 15. - line - shift).abs() < 0.2, "{shift}");
            assert!(m.width <= 960.1);
            for c in 0..m.cols {
                for (x, right) in [(m.hex_x(c), false), (m.ascii_x(c), true)] {
                    assert_eq!(m.hit(vec2(x, HEAD + 2.), 0, 4096), Some((c as u64, right)));
                }
            }
        }
        // Neither column can be crushed, even in a narrow window.
        for (step, width) in [(1, 960.), (u16::MAX, 960.), (4000, 300.)] {
            options.hex_step = step;
            let m = Metrics::new(width, 4096, &options);
            assert!(m.step >= 20. * grid_width() && m.right_step >= 9. * grid_width());
        }
    }
    #[test]
    fn hit_test_above_four_gib_after_resize() {
        let mut g = Grid::default();
        for columns in [16, 8, 32, 0] {
            let m = Metrics::new(
                960.,
                5 << 30,
                &LayoutOptions {
                    columns,
                    group: 4,
                    ..Default::default()
                },
            );
            let target = (1u64 << 32) + 0x124;
            g.resize(m.cols as u64, 31);
            g.reveal(target);
            let c = (target % g.cols) as usize;
            let y = HEAD + ((target / g.cols - g.top) as f32 + 0.5) * row_height();
            assert_eq!(
                m.hit(vec2(m.hex_x(c), y), g.top, 5 << 30),
                Some((target, false))
            );
            assert_eq!(
                m.hit(vec2(m.ascii_x(c), y), g.top, 5 << 30),
                Some((target, true))
            );
        }
    }
}

#[cfg(test)]
mod alternate_layout {
    use super::*;
    #[test]
    fn reversed_groups_and_secondary_cells_hit_the_same_physical_addresses() {
        for left in [
            Format::Hex,
            Format::Chars,
            Format::Binary,
            Format::Octal,
            Format::Decimal,
            Format::HexII,
        ] {
            let options = LayoutOptions {
                columns: 16,
                group: 4,
                reverse: true,
                left,
                right: Format::Binary,
                utf8: true,
                ..Default::default()
            };
            let m = Metrics::new(970., 22, &options);
            assert!(m.hex_x(0) > m.hex_x(3));
            assert!(m.ascii_x(0) < m.ascii_x(3));
            for col in 0..16 {
                for (x, right) in [
                    (m.hex_x(col), false),
                    (m.ascii_x(col), true),
                    (m.decoded_x(col), true),
                ] {
                    assert_eq!(m.hit(vec2(x, HEAD + 2.), 0, 22), Some((col as u64, right)));
                }
            }
        }
    }
    #[test]
    fn hidden_header_and_wide_cells_keep_address_alignment() {
        let mut options = LayoutOptions {
            utf8: true,
            columns: 16,
            ..Default::default()
        };
        options.ruler.visible = false;
        let mut m = Metrics::new(840., 4096, &options);
        assert_eq!(m.head, 0.);
        let first = m.decoded;
        let width = m.width;
        m.fit_decoded();
        assert_eq!(m.decoded, first);
        assert!(m.width > width && m.decode_step > decoded_step());
        for c in 0..m.cols {
            let at = (c as u64 + 48, true);
            assert_eq!(m.hit(vec2(m.decoded_x(c), 2.), 3, 4096), Some(at));
        }
    }
    #[test]
    fn utf8_column_handles_invalid_input_and_gaps() {
        let bytes: Vec<_> = "é".bytes().map(Some).collect();
        assert_eq!(decode_utf8(&bytes), "é");
        assert_eq!(decode_utf8(&bytes[1..]), "·");
        assert_eq!(decode_utf8(&[Some(0xc3), None]), "�");
        assert_eq!(decode_utf8(&[Some(0xf0)]), "�");
        assert_eq!(decode_utf8(&[None]), "–");
    }
}
