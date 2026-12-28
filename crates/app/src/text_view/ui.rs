use super::syntax::Syntax;
use super::*;
use crate::interface::say;
use crate::{interface::tr, theme::*, widgets};
use eframe::egui::*;

fn hit(row: &Row, col: f32) -> u64 {
    let col = col.max(0.);
    let i = row
        .cells
        .partition_point(|g| g.col as f32 + g.width as f32 / 2. <= col);
    row.cells.get(i).map_or(row.content_end, |g| g.begin)
}
fn debug_name(row: &Row, column: u64) -> Option<String> {
    let cells = &row.cells;
    let index = cells.partition_point(|g| g.col + g.width <= column);
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if !ident(cells.get(index)?.c) {
        return None;
    }
    let mut start = index;
    let mut end = index + 1;
    while start > 0 && (ident(cells[start - 1].c) || cells[start - 1].c == '.') {
        start -= 1;
    }
    while end < cells.len() && ident(cells[end].c) {
        end += 1;
    }
    if end - start > hexaforge_models::language::debug::MAX_EXPRESSION
        || cells[start].c.is_ascii_digit()
    {
        return None;
    }
    Some(cells[start..end].iter().map(|g| g.c).collect())
}
pub(super) fn word(row: &Row, offset: u64) -> Range<u64> {
    let i = row.cells.partition_point(|g| g.end <= offset);
    let Some(cell) = row.cells.get(i) else {
        return row.content_end..row.end;
    };
    let category = |c: char| {
        if c.is_alphanumeric() || c == '_' {
            1
        } else if c.is_whitespace() {
            2
        } else {
            3
        }
    };
    let class = category(cell.c);
    let (mut a, mut b) = (i, i);
    while a > 0 && category(row.cells[a - 1].c) == class {
        a -= 1;
    }
    while b + 1 < row.cells.len() && category(row.cells[b + 1].c) == class {
        b += 1;
    }
    row.cells[a].begin..row.cells[b].end
}
fn end_label(ending: Ending) -> &'static str {
    match ending {
        Ending::CrLf => "CRLF",
        Ending::Lf => "LF",
        Ending::Cr => "CR",
        Ending::Nel => "NEL",
        Ending::Keep => "",
    }
}
impl Tab {
    fn text_toolbar(
        &mut self,
        ui: &mut Ui,
        keys: &crate::shortcuts::Keys,
        runner: &crate::models::Runner,
        command: &mut Option<crate::Action>,
    ) -> io::Result<()> {
        crate::learning::mark(
            ui.ctx(),
            crate::learning::Spot::Text,
            ui.available_rect_before_wrap(),
        );
        let model = self.code_tools();
        let mut action = None;
        let v = &mut self.text;
        let old = v.layout();
        strip(colors().panel).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(tr("Texte")).color(colors().accent).strong());
                crate::encodings::select(ui, "text-encoding", 144., &mut v.encoding);
                ui.checkbox(&mut v.wrap, tr("Retour visuel"));
                ui.checkbox(&mut v.whitespace, tr("Espaces"));
                ui.menu_button(tr("Affichage"), |ui| {
                    ui.checkbox(&mut v.numbers, tr("Numéros de ligne"));
                    ui.checkbox(&mut v.ruler, tr("Règle"));
                    ui.separator();
                    ui.checkbox(
                        &mut v.highlight.enabled,
                        tr("Surligner les occurrences de la sélection"),
                    )
                    .on_hover_text(tr("Sélection continue sur une ligne, jusqu’à 1 024 octets"));
                    ui.add_enabled_ui(v.highlight.enabled, |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut v.highlight.case, tr("Respecter la casse"));
                            ui.checkbox(&mut v.highlight.word, tr("Mot entier"));
                        });
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(tr("Tabulation"));
                        ui.add(DragValue::new(&mut v.tab).range(1..=16).suffix(" col."));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr("Longueur maximale"));
                        ui.add(
                            DragValue::new(&mut v.maximum)
                                .range(8..=65536)
                                .suffix(" col."),
                        );
                    });
                });
                let tree = ui
                    .toggle_value(&mut v.tree.open, tr("Arbre"))
                    .on_hover_text(tr("Grammaires et arbre syntaxique"));
                crate::learning::mark(ui.ctx(), crate::learning::Spot::Tree, tree.rect.expand(3.));
                if model {
                    ui.menu_button("Code", |ui| {
                        for (_, label, _, a) in crate::toolbar::commands() {
                            if let crate::Action::CodeTool(cmd) = a
                                && ui
                                    .add_enabled(
                                        v.code.ready(),
                                        Button::new(tr(label)).shortcut_text(
                                            crate::interface::shortcut(&keys.label(a)),
                                        ),
                                    )
                                    .clicked()
                            {
                                action = Some(cmd);
                                ui.close();
                            }
                        }
                        ui.separator();
                        ui.label(small(tr(
                            "Maj + clic dans la marge agit sur les blocs imbriqués.",
                        )));
                        if !v.code.error.is_empty() {
                            ui.colored_label(colors().warning, &v.code.error);
                        }
                    });
                }
                if self.language.is_some() {
                    ui.separator();
                    for &tool in runner.tools(self.id) {
                        crate::models::debugger::button(ui, keys, tool, command);
                    }
                }
                if let Some(idx) = v.index.as_ref() {
                    ui.separator();
                    ui.label(small(format!("{} {}", idx.lines, tr("lignes"))));
                    let label = if idx.breaks.iter().filter(|&&n| n > 0).count() > 1 {
                        tr("Mixtes")
                    } else {
                        end_label(idx.preferred())
                    };
                    ui.label(mono(label, colors().muted)).on_hover_text(format!(
                        "CRLF  {}\nLF  {}\nCR  {}\nNEL  {}",
                        idx.breaks[0], idx.breaks[1], idx.breaks[2], idx.breaks[3]
                    ));
                    if idx.start > 0 {
                        ui.label(small("BOM"));
                    }
                    let input = ui.add(
                        TextEdit::singleline(&mut v.location)
                            .hint_text(tr("Ligne"))
                            .desired_width(68.)
                            .char_limit(20),
                    );
                    if input.lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter))
                        && let Ok(n) = v.location.parse()
                        && let Ok(row) = idx.line(n)
                    {
                        self.cursor.go(row.start, false, self.doc.len());
                        self.reason = Some("Ligne");
                        v.location.clear();
                    }
                }
            });
        });
        if v.layout() != old {
            self.cursor.reveal = true;
        }
        if let Some(cmd) = action {
            self.code_action(cmd)?;
        }
        Ok(())
    }
    pub fn show_text(
        &mut self,
        ui: &mut Ui,
        surface: &mut crate::editing::Surface,
        keys: &crate::shortcuts::Keys,
        scrolling: crate::grid::Scrolling,
        runner: &crate::models::Runner,
        command: &mut Option<crate::Action>,
    ) -> io::Result<()> {
        self.text_toolbar(ui, keys, runner, command)?;
        let stopped = runner.debug_location(self.id);
        let line_height = 16. * text_scale() + 3. + text_spacing();
        let cell_width = 9.6 * text_width();
        let syntax = self.text.syntax.unwrap_or_else(|| self.detected_syntax());
        let len = self.doc.len();
        let v = &mut self.text;
        let rect = ui.available_rect_before_wrap();
        let head = if v.ruler { 26. * text_scale() } else { 0. };
        let gutter = if v.numbers {
            76. * text_width()
        } else if syntax.model() || v.tree.ready() {
            26.
        } else {
            12.
        };
        let width = ((rect.width() - gutter - 35.) / cell_width).max(8.) as u64;
        if v.width != width {
            v.width = width;
            self.cursor.reveal = true;
        }
        v.sync(&self.doc)?;
        let Some(idx) = v.index.clone() else {
            if let Some(job) = v.job.as_ref() {
                ui.horizontal(|ui| widgets::progress(ui, tr("Indexation des lignes"), job));
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(32));
            } else {
                ui.colored_label(colors().warning, &v.error);
                if ui.button(tr("Réessayer")).clicked() {
                    v.pending = None;
                }
            }
            return Ok(());
        };
        if v.resolve_line(&idx, &mut self.cursor)? {
            self.reason = Some(tr("Ligne de commande"));
        }
        v.tree.sync(ui.ctx(), &idx, syntax, &mut v.code);
        if let Some(range) = v.tree.panel(ui, syntax, self.cursor.selected_or_byte(len)) {
            self.columns = Default::default();
            self.cursor.select(range);
            v.selection = None;
            self.reason = Some(tr("Arbre syntaxique"));
        }
        let active = idx.locate(v.caret(&self.cursor, len))?;
        let horizontal = idx.max_width > width;
        let height = (rect.height() - if horizontal { 16. } else { 0. }).max(1.);
        let previous_rows = v.rows;
        v.rows = ((height - head) / line_height).floor().max(1.) as u64;
        let reveal = std::mem::take(&mut self.cursor.reveal);
        if reveal {
            v.code.unfold_to(active.index);
        }
        let current_row = v.code.visual(active.index);
        let resized =
            previous_rows != v.rows && (v.top..v.top + previous_rows).contains(&current_row);
        if (reveal || resized) && !(v.top..v.top + v.rows).contains(&current_row) {
            v.top = current_row.saturating_sub(v.rows / 2);
        }
        if let Some(at) = v.aligned.take() {
            v.top = v.code.visual(idx.locate(at.min(len))?.index);
        }
        let limit = v.code.visual(idx.rows).saturating_sub(v.rows);
        let bar = Rect::from_min_max(
            pos2(rect.right() - 14., rect.top() + head),
            rect.right_bottom(),
        );
        let motion =
            v.scroll
                .vertical(ui, scrolling, bar, (v.rows, line_height), limit, &mut v.top);
        let page = v.code.page(&idx, v.top, v.rows + 1)?;
        let tints = if syntax == Syntax::Plain || v.code.ready() {
            vec![]
        } else {
            v.context.lexer(&idx, syntax, v.top)?.rows(syntax, &page)
        };
        let area = Rect::from_min_max(rect.min, pos2(bar.left(), rect.bottom()));
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            motion
                .area(scrolling)
                .id_salt("text-lines")
                .show(ui, |ui| {
                    motion.apply(ui);
                    let w = area
                        .width()
                        .max(gutter + idx.max_width as f32 * cell_width + 20.);
                    let (r, _) = ui.allocate_exact_size(vec2(w, height), Sense::hover());
                    let response = ui.interact(
                        r,
                        ui.scope_id().with("text-editor-body"),
                        Sense::click_and_drag(),
                    );
                    surface.response = Some(response.clone());
                    let x0 = r.left() + gutter;
                    let top = r.top() + head;
                    let painter = ui.painter_at(r);
                    let clip = painter.clip_rect();
                    if response.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Text);
                        if stopped.is_some()
                            && let Some(pos) = response.hover_pos()
                            && pos.x >= x0
                            && pos.y >= top
                            && let Some(row) = page.get(((pos.y - top) / line_height) as usize)
                            && let Some(name) = debug_name(row, ((pos.x - x0) / cell_width) as u64)
                            && let Some(text) = runner.debug_hover(self.id, &name)
                        {
                            response.clone().on_hover_text_at_pointer(text);
                        }
                    }
                    let pressed = response.is_pointer_button_down_on()
                        && ui.input(|i| i.pointer.primary_pressed());
                    #[cfg(target_os = "linux")]
                    if response.drag_stopped_by(PointerButton::Primary) || response.clicked() {
                        self.primary = Some(crate::clipboard::PrimaryEvent::Publish);
                    } else if response.clicked_by(PointerButton::Middle)
                        && let Some(pos) = response.interact_pointer_pos()
                        && pos.y >= top
                        && let Some(row) = page.get(((pos.y - top) / line_height) as usize)
                    {
                        self.primary = Some(crate::clipboard::PrimaryEvent::Paste {
                            at: hit(row, (pos.x - x0) / cell_width),
                            right: false,
                        });
                    }
                    if (pressed
                        || response.dragged_by(PointerButton::Primary)
                        || response.clicked())
                        && let Some(pos) = ui.input(|i| i.pointer.interact_pos())
                    {
                        let i = (((pos.y - top) / line_height).floor().max(0.) as usize)
                            .min(page.len().saturating_sub(1));
                        if let Some(row) = page.get(i) {
                            let at = hit(row, (pos.x - x0) / cell_width);
                            v.desired_col = None;
                            if self.language.is_some()
                                && v.numbers
                                && pos.x >= r.left() + 20.
                                && pos.x < r.left() + 36.
                                && pos.y >= top
                            {
                                if response.clicked() {
                                    *command =
                                        Some(crate::Action::TogglePoint(row.number as usize));
                                }
                            } else if pos.x < r.left() + 20.
                                && pos.y >= top
                                && v.code.marker(row.index).is_some()
                            {
                                if response.clicked() {
                                    let old_top = v.code.physical(v.top);
                                    let opener =
                                        v.code.toggle(row.index, ui.input(|i| i.modifiers.shift));
                                    v.top = v.code.visual(old_top);
                                    if let Some(at) = opener
                                        && v.code.physical(v.code.visual(active.index))
                                            != active.index
                                    {
                                        self.cursor.go(at, false, len);
                                        v.selection = None;
                                    }
                                    ui.ctx().request_repaint();
                                }
                            } else if self.columns.active() || ui.input(|i| i.modifiers.alt) {
                                let point = hexaforge_editor::columns::Point {
                                    row: row.index,
                                    col: (((pos.x - x0) / cell_width).max(0.) as u64)
                                        .min(idx.layout.columns.saturating_sub(1)),
                                };
                                let anchor = self
                                    .columns
                                    .anchor(point, pressed && !ui.input(|i| i.modifiers.shift));
                                let block =
                                    hexaforge_editor::columns::Block::text(&idx, anchor, point)?;
                                self.columns.set(&self.doc, &mut self.cursor, block, None);
                                v.selection = None;
                                if response.dragged() {
                                    if pos.y < top {
                                        v.top = v.top.saturating_sub(1);
                                    } else if pos.y > r.bottom() {
                                        v.top = (v.top + 1).min(limit);
                                    }
                                    ui.ctx().request_repaint();
                                }
                            } else if pos.x < x0 - 4. && !response.dragged() {
                                v.select(&mut self.cursor, row.start, row.end, len);
                            } else if response.double_clicked() {
                                let range =
                                    word(row, row.byte_at(((pos.x - x0) / cell_width) as u64));
                                v.select(&mut self.cursor, range.start, range.end, len);
                            } else if pressed || response.clicked() {
                                let extend = ui.input(|i| i.modifiers.shift);
                                let anchor = if extend {
                                    v.selection(&self.cursor, len)
                                        .map_or(self.cursor.pos, |(a, _)| a)
                                } else {
                                    at
                                };
                                v.drag = Some(anchor);
                                v.select(&mut self.cursor, anchor, at, len);
                            } else if let Some(anchor) = v.drag {
                                v.select(&mut self.cursor, anchor, at, len);
                                if pos.y < top {
                                    v.top = v.top.saturating_sub(1);
                                } else if pos.y > r.bottom() {
                                    v.top = (v.top + 1).min(limit);
                                }
                                ui.ctx().request_repaint();
                            }
                            self.cursor.reveal = false;
                        }
                    }
                    if !response.is_pointer_button_down_on() {
                        v.drag = None;
                    }
                    let first =
                        (((clip.left() - x0) / cell_width).max(0.) as u64).saturating_sub(4);
                    let last = (((clip.right() - x0) / cell_width).max(0.) as u64) + 2;
                    if v.ruler {
                        painter.rect_filled(
                            Rect::from_min_size(r.min, vec2(w, head)),
                            0.,
                            colors().panel,
                        );
                        let center = r.top() + head / 2.;
                        for col in first..last {
                            let x = x0 + (col as f32 + 0.5) * cell_width;
                            if col == 0 || (col + 1) % 10 == 0 {
                                painter.text(
                                    pos2(x, center),
                                    Align2::CENTER_CENTER,
                                    (col + 1).to_string(),
                                    text_font(11.5),
                                    colors().muted,
                                );
                            } else if (col + 1) % 5 == 0 {
                                painter.line_segment(
                                    [pos2(x, center - 2.), pos2(x, center + 2.)],
                                    (1., colors().muted),
                                );
                            }
                        }
                    }
                    if v.numbers {
                        painter.rect_filled(
                            Rect::from_min_max(pos2(r.left(), top), pos2(x0 - 9., r.bottom())),
                            0.,
                            colors().panel,
                        );
                        painter.vline(x0 - 9., r.y_range(), Stroke::new(1., colors().border));
                    }
                    let caret = v.caret(&self.cursor, len);
                    let pair = v.code.highlight(caret);
                    let selection = self.cursor.selection(len);
                    let matches = v.occurrences.on_page(
                        &idx,
                        selection
                            .clone()
                            .filter(|_| v.highlight.enabled && !self.columns.active()),
                        &page,
                        first..last,
                        v.highlight.case,
                        v.highlight.word,
                    )?;
                    for (i, row) in page.iter().enumerate() {
                        let y = top + i as f32 * line_height;
                        let current = row.index == active.index;
                        let at = current.then(|| row.floor(caret));
                        if current {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    pos2(x0 - 8., y),
                                    vec2(w - gutter + 8., line_height),
                                ),
                                0.,
                                colors().row,
                            );
                        }
                        if self.language.is_some() && v.numbers && row.column == 0 {
                            let center = pos2(r.left() + 28., y + line_height * 0.5);
                            let hovered = ui.rect_contains_pointer(Rect::from_center_size(
                                center,
                                vec2(16., line_height),
                            ));
                            if hovered {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if self.breakpoints.contains(&(row.number as usize)) {
                                painter.circle_filled(center, 5., Color32::from_rgb(240, 91, 97));
                            } else if hovered {
                                painter.circle_stroke(center, 5., (1., colors().muted));
                            }
                        }
                        if stopped == Some(row.number as usize) {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    pos2(x0 - 8., y),
                                    vec2(w - gutter + 8., line_height),
                                ),
                                0.,
                                colors().warning.gamma_multiply(0.16),
                            );
                            painter.vline(x0 - 6., y..=y + line_height, (3., colors().warning));
                        }
                        let begin = matches.partition_point(|r| r.end <= row.start);
                        for range in matches[begin..]
                            .iter()
                            .take_while(|r| r.start < row.content_end)
                        {
                            let a = row.column_at(range.start.max(row.start));
                            let b = row.column_at(range.end.min(row.content_end));
                            let rect = Rect::from_min_max(
                                pos2(x0 + a as f32 * cell_width, y + 1.),
                                pos2(x0 + b as f32 * cell_width, y + line_height - 1.),
                            );
                            painter.rect_filled(rect, 2., colors().accent.gamma_multiply(0.13));
                            painter.rect_stroke(
                                rect,
                                2.,
                                (1., colors().accent.gamma_multiply(0.78)),
                                StrokeKind::Inside,
                            );
                        }
                        if v.numbers {
                            let label = if row.column == 0 {
                                row.number.to_string()
                            } else {
                                "·".into()
                            };
                            painter.text(
                                pos2(x0 - 20., y + line_height / 2.),
                                Align2::RIGHT_CENTER,
                                label,
                                text_font(13.),
                                if current {
                                    colors().accent
                                } else {
                                    colors().muted
                                },
                            );
                        }
                        if let Some((closed, n)) = v.code.marker(row.index) {
                            let mid = pos2(r.left() + 11., y + line_height / 2.);
                            let arrow = if closed {
                                [
                                    mid + vec2(-2.5, -4.),
                                    mid + vec2(2., 0.),
                                    mid + vec2(-2.5, 4.),
                                ]
                            } else {
                                [
                                    mid + vec2(-4., -2.),
                                    mid + vec2(0., 2.5),
                                    mid + vec2(4., -2.),
                                ]
                            };
                            painter.line(arrow.into(), (1.6, colors().accent));
                            if closed {
                                painter.text(
                                    pos2(x0 + row.width as f32 * cell_width + 14., mid.y),
                                    Align2::LEFT_CENTER,
                                    say!("…  {n} ligne{}" => "…  {n} line{}", if n > 1 { "s" } else { "" }),
                                    text_font(12.),
                                    colors().muted,
                                );
                            }
                            if ui.rect_contains_pointer(Rect::from_center_size(
                                mid,
                                vec2(18., line_height),
                            )) {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                        }
                        let values = if self.colors.needs_bytes() {
                            self.doc.snapshot().slice(row.start..row.content_end).ok()
                        } else {
                            None
                        };
                        let start = row.cells.partition_point(|c| c.col + c.width <= first);
                        let syntax_colors = tints.get(i).map_or(&[][..], Vec::as_slice);
                        for (index, g) in row.cells[start..]
                            .iter()
                            .take_while(|c| c.col < last)
                            .enumerate()
                        {
                            let x = x0 + g.col as f32 * cell_width;
                            let size = vec2(cell_width * g.width as f32, line_height);
                            let selected = self.columns.contains(g.begin)
                                || selection
                                    .as_ref()
                                    .is_some_and(|s| s.start < g.end && s.end > g.begin);
                            let found = if self.expressions.active {
                                self.expressions.highlight(g.begin)
                            } else {
                                self.search.highlight(g.begin)
                            };
                            let group = self
                                .rules
                                .highlight(g.begin..g.end)
                                .or_else(|| self.detection.classification.highlight(g.begin..g.end))
                                .or_else(|| self.search.groups.highlight(g.begin));
                            let (foreground, background) = v.tree.template_colors(g.begin);
                            if selected || found || group.is_some() || background.is_some() {
                                painter.rect_filled(
                                    Rect::from_min_size(pos2(x, y), size),
                                    0.,
                                    if selected {
                                        colors().selection
                                    } else if let Some(color) = group {
                                        color.gamma_multiply(0.26)
                                    } else if found {
                                        colors().mark()
                                    } else {
                                        background.unwrap_or_default()
                                    },
                                );
                            }
                            if pair.is_some_and(|p| p.contains(&g.begin)) {
                                let box_rect =
                                    Rect::from_min_size(pos2(x, y + 1.), size - vec2(0., 2.));
                                painter.rect_stroke(
                                    box_rect,
                                    2.,
                                    (1., colors().accent),
                                    StrokeKind::Inside,
                                );
                            }
                            let primary = at == Some(g.begin);
                            let inverted = (primary || self.columns.caret(g.begin))
                                && surface.paint(
                                    &painter,
                                    Rect::from_min_size(pos2(x, y), size),
                                    primary,
                                );
                            let (c, tint) = match g.c {
                                ' ' | '\t' if !v.whitespace => continue,
                                ' ' => ('·', colors().muted),
                                '\t' => ('→', colors().muted),
                                '\0' => ('␀', colors().warning),
                                c if c.is_control() || c == char::REPLACEMENT_CHARACTER => {
                                    ('�', colors().warning)
                                }
                                c => (
                                    c,
                                    if selected {
                                        colors().selected()
                                    } else {
                                        foreground
                                            .or_else(|| v.code.color(g.begin))
                                            .or_else(|| syntax_colors.get(index + start).copied())
                                            .unwrap_or(colors().text)
                                    },
                                ),
                            };
                            let tint = if inverted {
                                colors().background
                            } else if selected {
                                tint
                            } else {
                                let value = values
                                    .as_ref()
                                    .and_then(|b| b.get((g.begin - row.start) as usize))
                                    .copied();
                                self.colors.color(g.begin..g.end, value).unwrap_or(tint)
                            };
                            painter.text(
                                pos2(x + size.x / 2., y + line_height / 2.),
                                Align2::CENTER_CENTER,
                                c,
                                text_font(16.),
                                tint,
                            );
                        }
                        let at_end = at == Some(row.content_end);
                        if at_end || self.columns.caret(row.content_end) {
                            let end = pos2(x0 + row.width as f32 * cell_width, y);
                            surface.paint(
                                &painter,
                                Rect::from_min_size(end, vec2(cell_width, line_height)),
                                at_end,
                            );
                        }
                        if v.whitespace && row.ending != Ending::Keep {
                            painter.text(
                                pos2(
                                    x0 + row.width as f32 * cell_width + 3.,
                                    y + line_height / 2.,
                                ),
                                Align2::LEFT_CENTER,
                                end_label(row.ending),
                                text_font(11.),
                                colors().muted,
                            );
                        }
                        if current && reveal && horizontal {
                            let x = x0 + row.column_at(caret) as f32 * cell_width;
                            ui.scroll_to_rect(
                                Rect::from_min_size(pos2(x, y), vec2(cell_width, line_height)),
                                None,
                            );
                        }
                    }
                    motion.marker(ui, area);
                    Ok(())
                })
                .inner
        })
        .inner
    }
    pub fn text_status(&mut self, ui: &mut Ui, action: &mut Option<crate::Action>) {
        let detected = self.detected_syntax();
        let v = &mut self.text;
        let old = v.layout();
        ui.menu_button(mono(tr(v.encoding.name()), colors().muted), |ui| {
            ui.label(small(tr("Interprétation des octets")));
            if let Some(e) = crate::encodings::menu(ui, Some(v.encoding), &Encoding::ALL) {
                v.encoding = e;
            }
        });
        let name = v.syntax.unwrap_or(detected).name();
        ui.menu_button(mono(name, colors().value), |ui| {
            ui.label(small(tr("Coloration syntaxique")));
            if ui
                .selectable_value(
                    &mut v.syntax,
                    None,
                    say!("Automatique · {}" => "Automatic · {}", detected.name()),
                )
                .clicked()
            {
                ui.close();
            }
            ScrollArea::vertical()
                .id_salt("syntax-catalog")
                .max_height(380.)
                .show(ui, |ui| {
                    for syntax in Syntax::ALL {
                        if ui
                            .selectable_value(&mut v.syntax, Some(syntax), syntax.name())
                            .clicked()
                        {
                            ui.close();
                        }
                    }
                });
        });
        if let Some(idx) = v
            .index
            .as_ref()
            .filter(|idx| idx.source.same_root(self.doc.snapshot()))
        {
            let preferred = idx.preferred();
            let current = match idx.breaks.iter().filter(|&&n| n > 0).count() {
                0 => tr("Sans fin"),
                1 => end_label(preferred),
                _ => tr("Mixtes"),
            };
            let label = if v.new_line == Ending::Keep {
                current.to_owned()
            } else {
                format!("{current} → {}", end_label(v.new_line))
            };
            ui.menu_button(mono(label, colors().muted), |ui| {
                ui.label(small(tr("Fin de ligne insérée par Entrée")));
                if ui
                    .selectable_value(
                        &mut v.new_line,
                        Ending::Keep,
                        say!("Automatique · {}" => "Automatic · {}", end_label(preferred)),
                    )
                    .clicked()
                {
                    ui.close();
                }
                for (e, n) in [Ending::CrLf, Ending::Lf, Ending::Cr, Ending::Nel]
                    .into_iter()
                    .zip(idx.breaks)
                {
                    if ui
                        .selectable_value(&mut v.new_line, e, format!("{}  ·  {n}", end_label(e)))
                        .clicked()
                    {
                        ui.close();
                    }
                }
                ui.separator();
                if ui
                    .add_enabled(
                        self.doc.capabilities().overwrite && self.save.is_none(),
                        Button::new(tr("Convertir le texte existant…")),
                    )
                    .clicked()
                {
                    *action = Some(crate::Action::ConvertText);
                    ui.close();
                }
            });
        }
        ui.menu_button(mono(format!("Tab {}", v.tab), colors().muted), |ui| {
            ui.label(small(tr("Largeur des tabulations")));
            ui.add(
                DragValue::new(&mut v.tab)
                    .range(1..=16)
                    .suffix(tr(" colonnes")),
            );
            ui.horizontal(|ui| {
                for n in [2, 4, 8] {
                    if ui.selectable_value(&mut v.tab, n, n.to_string()).clicked() {
                        ui.close();
                    }
                }
            });
        });
        if v.layout() != old {
            self.cursor.reveal = true;
        }
    }
    pub fn text_position(&self) -> Option<(u64, u64)> {
        let idx = self.text.index.as_ref()?;
        if !idx.source.same_root(self.doc.snapshot()) {
            return None;
        }
        let caret = self.text.caret(&self.cursor, self.doc.len());
        let r = idx.locate(caret).ok()?;
        Some((r.number, r.column + r.column_at(caret) + 1))
    }
}
