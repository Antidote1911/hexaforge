use super::*;
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;

impl Severity {
    fn color(self) -> Color32 {
        match self {
            Self::Debug => colors().muted,
            Self::Info => colors().accent,
            Self::Warning => colors().warning,
            Self::Error => crate::theme::readable(255, 118, 124),
        }
    }
}

impl Row {
    fn time(&self) -> String {
        let s = self.elapsed.as_secs();
        format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    }
    fn text(&self) -> String {
        format!(
            "{}   {}   {}   {}",
            self.time(),
            self.level.name(),
            tr(self.component),
            self.message
        )
    }
}

impl Journal {
    #[cfg(any(windows, target_os = "linux"))]
    fn resources(&mut self, ui: &mut Ui) {
        let (sample, delay) = self.monitor.refresh();
        ui.ctx().request_repaint_after(delay);
        let memory = |bytes: Option<u64>| {
            bytes.map_or_else(
                || "—".into(),
                |n| format!("{:.1} {}", n as f64 / 1048576., tr("Mio")),
            )
        };
        let cpu = self
            .monitor
            .percent
            .map_or_else(|| "—".into(), |n| format!("{n:.1} %"));
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("PROCESSUS HEXAFORGE")));
            for (name, value) in [
                ("CPU", cpu),
                (tr("Mémoire résidente"), memory(sample.resident)),
                (tr("Pic"), memory(sample.peak)),
            ] {
                ui.separator();
                ui.label(small(name));
                ui.label(mono(value, colors().value));
            }
        });
        ui.separator();
    }

    fn filters(&mut self, ui: &mut Ui) {
        let mut counts = [0usize; 4];
        for row in &self.rows {
            counts[row.level as usize] += 1;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(self.filter.all(), tr("Tous")).clicked() {
                self.filter.active.fill(true);
            }
            for level in Severity::ALL {
                let i = level as usize;
                let label =
                    RichText::new(format!("{}  {}", level.name(), counts[i])).color(level.color());
                let active = !self.filter.all() && self.filter.active[i];
                if ui.selectable_label(active, label).clicked() {
                    self.filter.toggle(level);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter.query)
                    .hint_text(tr("Filtrer par composant ou message…"))
                    .desired_width((ui.available_width() - 255.).clamp(130., 390.))
                    .char_limit(256),
            );
            if ui
                .small_button("×")
                .on_hover_text(tr("Effacer le filtre"))
                .clicked()
            {
                self.filter.query.clear();
            }
            if ui
                .add_enabled(!self.rows.is_empty(), Button::new(tr("Effacer le journal")))
                .clicked()
            {
                self.clear();
            }
        });
    }

    fn table(&mut self, ui: &mut Ui) {
        let needle = self.filter.query.trim().to_lowercase();
        let visible: Vec<_> = self
            .rows
            .iter()
            .rev()
            .filter(|row| self.filter.matches(row, &needle))
            .collect();
        let narrow = ui.available_width() < 615.;
        let height = ui
            .text_style_height(&TextStyle::Body)
            .max(ui.text_style_height(&TextStyle::Monospace))
            + 9.;
        let width = ui.available_width();
        let sizes = if narrow {
            [0., 104., 0.]
        } else {
            [90., 120., 125.]
        };
        let selected = visible
            .iter()
            .copied()
            .find(|row| Some(row.serial) == self.selected);
        if selected.is_none() {
            self.selected = None;
        }
        ui.separator();
        ui.horizontal(|ui| {
            for (title, w) in [
                (tr("Temps"), sizes[0]),
                (tr("Gravité"), sizes[1]),
                (tr("Composant"), sizes[2]),
            ] {
                if w > 0. {
                    ui.add_sized([w, 19.], Label::new(small(tr(title))));
                }
            }
            let title = if narrow {
                tr("Composant et message")
            } else {
                tr("Message")
            };
            ui.label(small(format!(
                "{title}   ·   {} / {}",
                visible.len(),
                self.rows.len()
            )));
        });
        let space =
            (ui.available_height() - if selected.is_some() { 108. } else { 22. }).max(height * 3.);
        let row_height = if narrow { height * 1.9 } else { height };
        if visible.is_empty() {
            ui.label(small(tr("Aucun événement correspondant.")));
        } else {
            ScrollArea::vertical()
                .id_salt("events")
                .auto_shrink([false, false])
                .max_height(space)
                .show_rows(ui, row_height, visible.len(), |ui, range| {
                    for i in range {
                        let row = visible[i];
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), row_height),
                            Sense::click(),
                        );
                        let active = Some(row.serial) == self.selected;
                        let fill = if active {
                            colors().selection
                        } else if response.hovered() {
                            colors().border
                        } else if i.is_multiple_of(2) {
                            colors().surface
                        } else {
                            colors().background
                        };
                        ui.painter().rect_filled(rect, 3., fill);
                        ui.painter().vline(
                            rect.left() + 1.,
                            rect.y_range(),
                            (2., row.level.color()),
                        );
                        if response.clicked() {
                            self.selected = (!active).then_some(row.serial);
                        }
                        response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(row.text());
                        let mut x = rect.left();
                        let mid = rect.center().y;
                        let p = ui.painter();
                        for (value, w, color) in [
                            (row.time(), sizes[0], colors().muted),
                            (row.level.name().into(), sizes[1], row.level.color()),
                            (tr(row.component).into(), sizes[2], colors().text),
                        ] {
                            if w > 0. {
                                p.with_clip_rect(Rect::from_min_size(
                                    pos2(x, rect.top()),
                                    vec2(w, row_height),
                                ))
                                .text(
                                    pos2(x + w / 2., mid),
                                    Align2::CENTER_CENTER,
                                    value,
                                    FontId::proportional(ui_size()),
                                    color,
                                );
                                x += w + ui.spacing().item_spacing.x;
                            }
                        }
                        let clipped =
                            p.with_clip_rect(Rect::from_min_max(pos2(x, rect.top()), rect.max));
                        if narrow {
                            clipped.text(
                                pos2(x, mid - 2.),
                                Align2::LEFT_BOTTOM,
                                tr(row.component),
                                FontId::proportional(ui_size()),
                                colors().muted,
                            );
                        }
                        clipped.text(
                            pos2(x, if narrow { mid + height * 0.4 } else { mid }),
                            Align2::LEFT_CENTER,
                            row.message.lines().next().unwrap_or_default(),
                            FontId::proportional(ui_size()),
                            colors().text,
                        );
                    }
                });
        }
        if let Some(row) = selected {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(mono(row.time(), colors().muted));
                ui.colored_label(row.level.color(), row.level.name());
                ui.strong(tr(row.component));
                if ui.small_button(tr("Copier")).clicked() {
                    ui.ctx().copy_text(row.text());
                }
            });
            ScrollArea::vertical()
                .max_height(68.)
                .id_salt(("detail", row.serial))
                .show(ui, |ui| {
                    ui.set_max_width(width);
                    ui.add(Label::new(&row.message).wrap().selectable(true));
                });
        }
    }

    pub fn show(&mut self, ctx: &Context, enabled: bool) {
        if !self.visible {
            return;
        }
        let mut open = true;
        let size = ctx.content_rect().size();
        crate::secondary::tool(
            ctx,
            Id::unique("diagnostic-log"),
            tr("Journal de diagnostic"),
            &mut open,
            enabled,
            |window| {
                window
                    .default_size(vec2(
                        (size.x - 60.).clamp(320., 850.),
                        (size.y - 100.).clamp(235., 455.),
                    ))
                    .default_pos(ctx.content_rect().center() - vec2(425., 235.))
                    .min_width(290.)
                    .min_height(200.)
                    .collapsible(false)
            },
            |ui| {
                #[cfg(any(windows, target_os = "linux"))]
                self.resources(ui);
                if self.minimum != Severity::Debug {
                    ui.label(small(format!(
                        "{} · {}",
                        tr("Niveau minimal"),
                        self.minimum.name()
                    )));
                }
                self.filters(ui);
                self.table(ui);
            },
        );
        self.visible = open;
    }
}
