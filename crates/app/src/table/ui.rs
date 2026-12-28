use super::*;
use crate::interface::{say, tr};
use eframe::egui::*;

impl Table {
    fn clipboard(&mut self, ui: &Ui, data: &impl Data, part: CopyPart) {
        match self.encode(data, part, false) {
            Ok(bytes) => {
                ui.ctx()
                    .copy_text(String::from_utf8_lossy(&bytes).into_owned());
                self.message.clear();
            }
            Err(e) => self.message = e.to_string(),
        }
    }
    fn copy_menu(&mut self, ui: &mut Ui, data: &impl Data) {
        for (part, label) in [
            (CopyPart::Selected, tr("Copier la sélection")),
            (CopyPart::Cell, tr("Copier la cellule")),
            (CopyPart::Column, tr("Copier la colonne")),
            (CopyPart::Row, tr("Copier la ligne")),
            (CopyPart::All, tr("Copier le tableau")),
        ] {
            if ui
                .add_enabled(
                    matches!(part, CopyPart::All) || self.current.is_some(),
                    Button::new(label),
                )
                .clicked()
            {
                self.clipboard(ui, data, part);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(tr("Exporter en CSV…")).clicked() {
            self.message.clear();
            if let Some(path) = crate::locations::Table
                .dialog()
                .add_filter(tr("Tableau CSV"), &["csv"])
                .set_file_name("tableau.csv")
                .save_file()
            {
                self.message = match self.export(data, &path) {
                    Ok(()) => say!("Exporté dans {}" => "Exported to {}", path.display()),
                    Err(e) => e.to_string(),
                };
            }
            ui.close();
        }
    }
    fn options(&mut self, ui: &mut Ui, data: &impl Data) {
        let cols = data.columns();
        ui.horizontal(|ui| {
            ui.label(tr("Sélection"));
            ui.selectable_value(&mut self.mode, Mode::Rows, tr("Lignes"));
            ui.selectable_value(&mut self.mode, Mode::Cells, tr("Cellules"));
        });
        ui.separator();
        let mut swap = None;
        for i in 0..cols.len() {
            let col = self.order[i];
            let spec = &cols[col];
            let can_hide = self.visible().len() > 1 || !self.styles[col].visible;
            let style = &mut self.styles[col];
            ui.push_id(col, |ui| {
                ui.horizontal(|ui| {
                    ui.add_enabled(can_hide, Checkbox::new(&mut style.visible, ""));
                    ui.add_sized(
                        [85., 20.],
                        Label::new(tr(spec.name)).halign(Align::Min).truncate(),
                    );
                    if ui
                        .add_enabled(i > 0, Button::new(tr("Haut")).small())
                        .clicked()
                    {
                        swap = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(i + 1 < cols.len(), Button::new(tr("Bas")).small())
                        .clicked()
                    {
                        swap = Some((i, i + 1));
                    }
                    ui.add(
                        DragValue::new(&mut style.width)
                            .range(34.0..=1200.0)
                            .suffix(" pt"),
                    );
                    if spec.format != Format::Text {
                        ComboBox::from_id_salt(("format", col))
                            .width(133.)
                            .selected_text(style.format.label())
                            .show_ui(ui, |ui| {
                                for &format in spec.format.formats() {
                                    ui.selectable_value(&mut style.format, format, format.label());
                                }
                            });
                    }
                });
            });
        }
        if let Some((a, b)) = swap {
            self.order.swap(a, b);
        }
        ui.separator();
        if ui.button(tr("Rétablir les colonnes")).clicked() {
            self.styles.clear();
            self.setup(data);
        }
        ui.label(small(tr(
            "Clic sur l’en-tête pour trier. Maj étend la sélection.",
        )));
    }
    fn keyboard(
        &mut self,
        ui: &mut Ui,
        focus: &Response,
        data: &impl Data,
        cols: &[usize],
        page: usize,
    ) -> Option<usize> {
        if !focus.has_focus() || Popup::is_any_open(ui.ctx()) || !ui.is_enabled() {
            return None;
        }
        ui.memory_mut(|m| {
            m.set_focus_lock_filter(
                focus.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    ..Default::default()
                },
            )
        });
        let mut target = None;
        for e in ui.input(|i| i.events.clone()) {
            if matches!(e, Event::Copy) {
                self.clipboard(ui, data, CopyPart::Selected);
                continue;
            }
            let Event::Key {
                key,
                modifiers: m,
                pressed: true,
                ..
            } = e
            else {
                continue;
            };
            use Key::*;
            if key == Escape {
                focus.surrender_focus();
                continue;
            }
            if key == C && m.command {
                self.clipboard(ui, data, CopyPart::Selected);
                continue;
            }
            let mut p = self
                .current
                .and_then(|p| self.locate(p, cols))
                .unwrap_or(Point { row: 0, column: 0 });
            let n = data.len();
            match key {
                A if m.command => {
                    self.anchor = Some(Point {
                        row: self.sorted[0],
                        column: cols[0],
                    });
                    p.row = n - 1;
                    p.column = cols.len() - 1;
                }
                ArrowUp => p.row = p.row.saturating_sub(1),
                ArrowDown => p.row = (p.row + 1).min(n - 1),
                ArrowLeft => p.column = p.column.saturating_sub(1),
                ArrowRight => p.column = (p.column + 1).min(cols.len() - 1),
                PageUp => p.row = p.row.saturating_sub(page),
                PageDown => p.row = (p.row + page).min(n - 1),
                Home => {
                    if m.command || self.mode == Mode::Rows {
                        p.row = 0;
                    } else {
                        p.column = 0;
                    }
                }
                End => {
                    if m.command || self.mode == Mode::Rows {
                        p.row = n - 1;
                    } else {
                        p.column = cols.len() - 1;
                    }
                }
                Enter => {}
                _ => continue,
            }
            if key != A {
                self.extend(m.shift);
            }
            self.current = Some(Point {
                row: self.sorted[p.row],
                column: cols[p.column],
            });
            self.scroll = true;
            target = self.selected();
        }
        target
    }
    fn extend(&mut self, shift: bool) {
        if shift {
            self.anchor = self.anchor.or(self.current);
        } else {
            self.anchor = None;
        }
    }
    pub fn show(&mut self, ui: &mut Ui, data: &impl Data, title: &str) -> Option<usize> {
        self.setup(data);
        if data.len() == 0 || self.order.is_empty() {
            return None;
        }
        let id = ui.scope_id().with(("data-table", title));
        ui.horizontal_wrapped(|ui| {
            ui.strong(title);
            let options = ui.button(tr("Colonnes"));
            Popup::menu(&options)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| self.options(ui, data));
            ui.menu_button(tr("Copier / CSV"), |ui| self.copy_menu(ui, data));
        });
        if !self.message.is_empty() {
            ui.horizontal(|ui| {
                if ui.small_button("×").clicked() {
                    self.message.clear();
                }
                ui.add(Label::new(small(self.message.clone())).truncate())
                    .on_hover_text(&self.message);
            });
        }
        self.setup(data);
        let cols = self.visible();
        let height = (ui_size() + 10.).max(23.);
        let header = height + 2.;
        let outer = ui.available_rect_before_wrap();
        let focus = ui.interact(outer, id, Sense::focusable_noninteractive());
        let visible_rows = ((outer.height() - header) / height).floor().max(1.) as usize;
        let mut target = self.keyboard(ui, &focus, data, &cols, visible_rows);
        let mut action = None;
        let mut change_sort = None;
        let sel = self.region(CopyPart::Selected, &cols);
        let mut widths: Vec<f32> = cols.iter().map(|&i| self.styles[i].width).collect();
        let wanted = widths.iter().sum::<f32>();
        let remaining = (ui.available_width() - wanted - 13.).max(0.);
        *widths.last_mut().unwrap() += remaining;
        let width = wanted + remaining;
        let mut scroll = ScrollArea::vertical()
            .id_salt(id.with("rows"))
            .auto_shrink(false);
        let reveal = std::mem::take(&mut self.scroll);
        if reveal && let Some(p) = self.current.and_then(|p| self.locate(p, &cols)) {
            scroll = scroll
                .vertical_scroll_offset(p.row.saturating_sub(visible_rows / 2) as f32 * height);
        }
        ScrollArea::horizontal()
            .id_salt(id.with("horizontal"))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.set_min_width(width + 11.);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                ui.horizontal(|ui| {
                    for (&col, &w) in cols.iter().zip(&widths) {
                        let label = tr(data.columns()[col].name);
                        let active = self.sort.filter(|(i, _)| *i == col);
                        let btn = ui.add_sized(
                            [w, header],
                            Button::new(RichText::new(label).size(12.).color(
                                if active.is_some() {
                                    colors().accent
                                } else {
                                    colors().muted
                                },
                            ))
                            .frame(false)
                            .truncate(),
                        );
                        if let Some((_, desc)) = active {
                            let mid = btn.rect.right_center() - vec2(6., 0.);
                            let y = if desc { 2. } else { -2. };
                            ui.painter().line(
                                vec![mid + vec2(-3., -y), mid + vec2(0., y), mid + vec2(3., -y)],
                                (1.3, colors().accent),
                            );
                        }
                        if btn.clicked() {
                            change_sort = Some((col, self.sort == Some((col, false))));
                        }
                        btn.on_hover_text(say!("Trier par {label}" => "Sort by {label}"));
                    }
                });
                scroll.show_rows(ui, height, data.len(), |ui, range| {
                    for rank in range {
                        let row = self.sorted[rank];
                        let (r, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                        let painter = ui.painter_at(r);
                        if rank % 2 == 0 {
                            painter.rect_filled(r, 2., colors().surface);
                        }
                        if ui.rect_contains_pointer(r) {
                            painter.rect_filled(r, 2., colors().row);
                        }
                        let mut x = r.left();
                        for (ordinal, (&col, &w)) in cols.iter().zip(&widths).enumerate() {
                            let cell = Rect::from_min_size(pos2(x, r.top()), vec2(w, height));
                            x += w;
                            let point = Point { row, column: col };
                            let selected = sel.as_ref().is_some_and(|(rows, columns)| {
                                rows.contains(&rank) && columns.contains(&ordinal)
                            });
                            if selected {
                                painter.rect_filled(cell, 0., colors().selection);
                            }
                            if self.current == Some(point) && focus.has_focus() {
                                painter.rect_stroke(
                                    cell.shrink(0.5),
                                    1.,
                                    (1., colors().accent),
                                    StrokeKind::Inside,
                                );
                                if reveal {
                                    ui.scroll_to_rect(cell, None);
                                }
                            }
                            let value = data.get(row, col);
                            let text = value.display(self.styles[col].format);
                            let right = matches!(value, Value::Integer(_) | Value::Percent(_))
                                && self.styles[col].format != Format::Address;
                            let ink = if selected {
                                colors().text
                            } else {
                                data.tint(row, col)
                            };
                            let label = cell.shrink2(vec2(5., 0.));
                            painter
                                .with_clip_rect(painter.clip_rect().intersect(label))
                                .text(
                                    if right {
                                        label.right_center()
                                    } else {
                                        label.left_center()
                                    },
                                    if right {
                                        Align2::RIGHT_CENTER
                                    } else {
                                        Align2::LEFT_CENTER
                                    },
                                    &text,
                                    FontId::monospace(13.),
                                    ink,
                                );
                            let response = ui.interact(cell, id.with((row, col)), Sense::click());
                            let right_click = response.secondary_clicked();
                            if response.clicked() || right_click {
                                if !right_click || !selected {
                                    self.extend(ui.input(|i| i.modifiers.shift) && !right_click);
                                    target = Some(row);
                                    self.current = Some(point);
                                }
                                focus.request_focus();
                                ui.ctx().request_repaint();
                            }
                            response.context_menu(|ui| {
                                let old = self.current;
                                ui.label(mono(tr(data.columns()[col].name), colors().accent));
                                if ui.button(tr("Copier la cellule")).clicked() {
                                    action = Some((point, CopyPart::Cell));
                                    ui.close();
                                }
                                if ui.button(tr("Copier la ligne")).clicked() {
                                    action = Some((point, CopyPart::Row));
                                    ui.close();
                                }
                                if ui.button(tr("Copier la colonne")).clicked() {
                                    action = Some((point, CopyPart::Column));
                                    ui.close();
                                }
                                if ui.button(tr("Copier la sélection")).clicked() {
                                    action = old.map(|p| (p, CopyPart::Selected));
                                    ui.close();
                                }
                                if ui.button(tr("Copier le tableau")).clicked() {
                                    action = Some((point, CopyPart::All));
                                    ui.close();
                                }
                            });
                            response.on_hover_text(text);
                        }
                    }
                });
            });
        if let Some((col, desc)) = change_sort {
            self.set_sort(col, desc);
            ui.ctx().request_repaint();
        }
        if let Some((point, part)) = action {
            let old = self.current.replace(point);
            self.clipboard(ui, data, part);
            self.current = old;
        }
        target
    }
}
