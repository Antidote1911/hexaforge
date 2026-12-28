use super::*;
use crate::interface::tr;
use crate::{
    secondary,
    theme::{colors, mono, small, value_size},
};
use eframe::egui::*;
use hexaforge_editor::assembly::{FAMILIES, Order};

fn settings(ui: &mut Ui, target: &mut Target) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Architecture"));
        let previous = target.family;
        ComboBox::from_id_salt("family")
            .width(134.)
            .height(350.)
            .selected_text(tr(target.architecture().label))
            .show_ui(ui, |ui| {
                let columns = if ui.ctx().content_rect().width() < 580. {
                    2
                } else {
                    3
                };
                Grid::new("architectures")
                    .num_columns(columns)
                    .min_col_width(105.)
                    .spacing([10., 4.])
                    .show(ui, |ui| {
                        for (i, f) in FAMILIES.iter().enumerate() {
                            if ui
                                .selectable_value(&mut target.family, i, tr(f.label))
                                .clicked()
                            {
                                ui.close();
                            }
                            if (i + 1) % columns == 0 {
                                ui.end_row();
                            }
                        }
                    });
            });
        if target.family != previous {
            target.mode = 0;
            target.syntax = 0;
        }
        let family = target.architecture();
        let mode = family.modes().nth(target.mode).unwrap();
        ui.add_enabled_ui(family.modes().count() > 1, |ui| {
            ComboBox::from_id_salt("mode")
                .selected_text(tr(mode))
                .height(320.)
                .width(106.)
                .show_ui(ui, |ui| {
                    for (i, name) in family.modes().enumerate() {
                        ui.selectable_value(&mut target.mode, i, tr(name));
                    }
                });
        });
        ui.separator();
        let mut order = target.is_big();
        ui.add_enabled_ui(family.order == Order::Both, |ui| {
            ui.selectable_value(&mut order, false, "LE")
                .on_hover_text(tr("Petit-boutiste"));
            ui.selectable_value(&mut order, true, "BE")
                .on_hover_text(tr("Grand-boutiste"));
        });
        if family.order == Order::Both {
            target.big = order;
        }
        if family.syntaxes().len() > 1 {
            ui.separator();
            for (i, &syntax) in family.syntaxes().iter().enumerate() {
                ui.selectable_value(&mut target.syntax, i, tr(syntax));
            }
        }
    });
}

impl Tool {
    fn architecture(&mut self, ui: &mut Ui) -> bool {
        let before = self.custom.clone();
        if let Some(result) = Job::poll(&mut self.parsing) {
            match result {
                Ok(desc) => {
                    self.custom = Some(desc);
                    self.choose_json = false;
                    self.error.clear();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if self.choose_json {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Description JSON"));
                let mut picked = None;
                let response = ui.add_enabled(
                    self.parsing.is_none(),
                    TextEdit::singleline(&mut self.description_path)
                        .desired_width(355.)
                        .hint_text(tr("Chemin de la description")),
                );
                if ui
                    .add_enabled(self.parsing.is_none(), Button::new(tr("Parcourir…")))
                    .clicked()
                    && let Some(path) = crate::locations::Architecture
                        .dialog()
                        .add_filter("JSON", &["json"])
                        .pick_file()
                {
                    self.description_path = path.to_string_lossy().into_owned();
                    picked = Some(path);
                }
                let valid = !self.description_path.trim().is_empty() && self.parsing.is_none();
                if ui.add_enabled(valid, Button::new(tr("Charger"))).clicked()
                    || (valid && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                    || picked.is_some()
                {
                    let path =
                        picked.unwrap_or_else(|| std::path::PathBuf::from(&self.description_path));
                    self.error.clear();
                    self.parsing = Some(Job::spawn(move |_| Description::load(&path)));
                }
            });
        }
        if self.parsing.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(55));
            ui.spinner();
        }
        if let Some(desc) = &self.custom {
            let mut reset = false;
            ui.horizontal_wrapped(|ui| {
                ui.strong(desc.name());
                ui.label(small(format!("{} {}", desc.count(), tr("règles JSON"))));
                reset = ui
                    .button(tr("Revenir aux architectures intégrées"))
                    .clicked();
            });
            if reset {
                self.custom = None;
                self.parsing = None;
                self.choose_json = false;
            }
        } else {
            settings(ui, &mut self.target);
        }
        self.custom != before
    }

    pub(super) fn window(
        &mut self,
        ctx: &Context,
        t: &mut Tab,
        enabled: bool,
    ) -> Option<(Snapshot, Plan)> {
        let mut open = self.open;
        let mut export = None;
        secondary::tool(
            ctx,
            Id::unique("instructions"),
            "Désassemblage",
            &mut open,
            enabled,
            |window| window.default_size([918., 558.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(555.));
                ui.set_min_height(ui.available_height().min(320.));
                let Some(session) = self.session.as_ref() else {
                    ui.label(tr("Document vide"));
                    return;
                };
                let range = session.plan.range.clone();
                let mut next = None;
                let before = self.target;
                ui.horizontal_wrapped(|ui| {
                    ui.label(mono(t.title(), colors().text));
                    ui.separator();
                    ui.label(mono(
                        format!("0x{:X} … 0x{:X}", range.start, range.end - 1),
                        colors().value,
                    ));
                    ui.label(small(format!(
                        "{} {}",
                        range.end - range.start,
                        tr(if range.end - range.start == 1 {
                            "octet"
                        } else {
                            "octets"
                        })
                    )));
                    ui.separator();
                    if ui.button(tr("Document entier")).clicked() {
                        next = Some(0..t.doc.len());
                    }
                    let selection = t.cursor.selection(t.doc.len());
                    if ui
                        .add_enabled(selection.is_some(), Button::new(tr("Sélection")))
                        .clicked()
                    {
                        next = selection;
                    }
                    ui.toggle_value(&mut self.choose_json, tr("Architecture JSON…"));
                });
                if self.architecture(ui) && next.is_none() {
                    next = Some(range.clone());
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Début de l’image"))
                        .on_hover_text(tr("Décalage du premier octet de l’image dans le document"));
                    ui.add(
                        TextEdit::singleline(&mut self.image)
                            .font(TextStyle::Monospace)
                            .desired_width(112.),
                    );
                    ui.label(tr("Chargement"))
                        .on_hover_text(tr("Adresse attribuée au premier octet de l’image"));
                    ui.add(
                        TextEdit::singleline(&mut self.load)
                            .font(TextStyle::Monospace)
                            .desired_width(132.),
                    );
                    if ui.button(tr("Appliquer")).clicked() {
                        next = Some(range.clone());
                    }
                    if ui.button(tr("Réinitialiser")).clicked() {
                        self.image = "0x0".into();
                        self.load = format!("0x{:X}", t.base.0);
                        next = Some(range.clone());
                    }
                });
                if before != self.target && next.is_none() {
                    next = Some(range.clone());
                }
                if let Some(range) = next {
                    self.apply(t, range);
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                let changed = self
                    .plan(self.session.as_ref().unwrap().plan.range.clone())
                    .ok()
                    .as_ref()
                    != Some(&self.session.as_ref().unwrap().plan);
                let session = self.session.as_mut().unwrap();
                if changed {
                    ui.label(small(format!(
                        "{} · {}",
                        tr("Vue actuelle"),
                        session.plan.label()
                    )));
                }
                ui.separator();
                if session.controls(ui, t, !changed) {
                    export = Some((session.source.clone(), session.plan.clone()));
                }
                if session.job.is_none() && session.result.is_some() {
                    session.lines(ui, t);
                }
            },
        );
        self.open = open;
        if !open {
            self.session = None;
            self.parsing = None;
        }
        export
    }
}

impl Session {
    fn controls(&mut self, ui: &mut Ui, t: &mut Tab, clean: bool) -> bool {
        let mut export = false;
        ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.job {
                ui.spinner();
                ui.label(format!("{} · {} %", tr("Décodage"), job.percent()));
                if ui.button(tr("Annuler")).clicked() {
                    job.cancel();
                }
                return;
            }
            if let Some(loaded) = &self.result {
                let current = loaded.page.range.clone();
                let n = loaded.page.rows.len();
                if ui
                    .add_enabled(
                        current.start > self.plan.range.start,
                        Button::new(tr("Précédente")),
                    )
                    .clicked()
                {
                    self.seek(current.start - 1);
                }
                if ui
                    .add_enabled(
                        current.end < self.plan.range.end,
                        Button::new(tr("Suivante")),
                    )
                    .clicked()
                {
                    self.seek(current.end);
                }
                if ui
                    .add_enabled(
                        self.plan.range.contains(&self.cursor),
                        Button::new(tr("Au curseur")),
                    )
                    .clicked()
                {
                    self.seek(self.cursor);
                }
                if ui
                    .add_enabled(!self.back.is_empty(), Button::new(tr("Retour")))
                    .clicked()
                    && let Some(pos) = self.back.pop()
                {
                    self.jump(t, pos, false);
                }
                ui.label(small(format!(
                    "{n} {} · +0x{:X}",
                    tr(if n == 1 { "ligne" } else { "lignes" }),
                    current.start
                )));
                if ui
                    .add_enabled(clean && t.save.is_none(), Button::new(tr("Exporter .asm…")))
                    .on_hover_text(tr("Exporter toute la plage décodée"))
                    .clicked()
                {
                    export = true;
                }
            }
        });
        export
    }

    fn lines(&mut self, ui: &mut Ui, t: &mut Tab) {
        let Some(loaded) = &self.result else {
            return;
        };
        let page = &loaded.page;
        let focus = page.index(t.cursor.pos);
        let mut click = None;
        let height = (value_size() + 10.).max(23.);
        let font = TextStyle::Monospace.resolve(ui.style());
        let cell = ui
            .painter()
            .layout_no_wrap("0".into(), font.clone(), colors().text)
            .size()
            .x;
        let digits = |value: u64| format!("{value:X}").len().max(8);
        let file_digits = digits(self.plan.range.end - 1);
        let addr_digits = digits(self.plan.address(self.plan.range.end - 1).unwrap());
        let x1 = 8.;
        let x2 = x1 + cell * (file_digits + 3) as f32;
        let x3 = x2 + cell * (addr_digits + 3) as f32;
        let x4 = x3 + cell * 7.;
        let x5 = x4 + cell * 26.;
        let x6 = x5 + cell * 30.;
        let width = (x6 + cell * (addr_digits + 6) as f32).max(ui.available_width() - 12.);
        let colors = colors();
        let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
        if let Some(i) = self.reveal.take().and_then(|pos| page.index(pos)) {
            scroll = scroll
                .vertical_scroll_offset((height * i as f32 - ui.available_height() / 2.).max(0.));
        }
        ScrollArea::horizontal()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_min_width(width);
                let (header, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
                ui.painter().rect_filled(header, 3., colors.surface);
                for (x, label) in [
                    (x1, tr("Fichier")),
                    (x2, tr("Adresse")),
                    (x3, tr("Taille")),
                    (x4, tr("Octets")),
                    (x5, "Instruction"),
                    (x6, tr("Cible")),
                ] {
                    ui.painter().text(
                        pos2(header.left() + x, header.center().y),
                        Align2::LEFT_CENTER,
                        tr(label),
                        FontId::proportional(value_size()),
                        colors.muted,
                    );
                }
                ui.spacing_mut().item_spacing.y = 0.;
                scroll.show_rows(ui, height, page.rows.len(), |ui, visible| {
                    for i in visible {
                        let row = &page.rows[i];
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(width, height), Sense::click());
                        let painter = ui.painter();
                        let selected = focus == Some(i);
                        let bg = if selected {
                            colors.selection
                        } else if response.hovered() {
                            colors.border
                        } else if i % 2 == 0 {
                            colors.row
                        } else {
                            colors.panel
                        };
                        painter.rect_filled(rect, 1., bg);
                        let cell_text = |x: f32, end: f32, text: &str, fg: Color32| {
                            let mut clip = rect;
                            clip.set_right(rect.left() + end - 3.);
                            painter.with_clip_rect(clip.intersect(ui.clip_rect())).text(
                                pos2(rect.left() + x, rect.center().y),
                                Align2::LEFT_CENTER,
                                text,
                                font.clone(),
                                fg,
                            );
                        };
                        let bytes = page.bytes(row);
                        let bytes_text = bytes
                            .iter()
                            .take(8)
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        cell_text(
                            x1,
                            x2,
                            &format!("{:0file_digits$X}", row.range.start),
                            colors.muted,
                        );
                        cell_text(
                            x2,
                            x3,
                            &format!("{:0addr_digits$X}", row.address),
                            colors.accent,
                        );
                        cell_text(x3, x4, &bytes.len().to_string(), colors.muted);
                        cell_text(
                            x4,
                            x5,
                            &format!("{bytes_text}{}", if bytes.len() > 8 { " …" } else { "" }),
                            colors.value,
                        );
                        cell_text(
                            x5,
                            x6,
                            &row.text,
                            if row.data {
                                colors.warning
                            } else {
                                colors.text
                            },
                        );
                        let target = row.destination.and_then(|dst| self.plan.offset(dst));
                        if let Some(dst) = row.destination {
                            let arrow = if dst < row.address { "↑" } else { "↓" };
                            cell_text(
                                x6,
                                width,
                                &format!("{arrow} 0x{dst:X}"),
                                if target.is_some() {
                                    colors.accent
                                } else {
                                    colors.muted
                                },
                            );
                        }
                        if response.clicked() {
                            let follow = response
                                .interact_pointer_pos()
                                .is_some_and(|p| p.x >= rect.left() + x6)
                                || response.double_clicked();
                            click = Some(if follow && let Some(dst) = target {
                                (dst, true)
                            } else {
                                (row.range.start, false)
                            });
                        }
                        response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_ui(|ui| {
                                ui.monospace(&row.text);
                                if bytes.len() > 8 {
                                    ui.monospace(
                                        bytes
                                            .iter()
                                            .take(64)
                                            .map(|b| format!("{b:02X}"))
                                            .collect::<Vec<_>>()
                                            .join(" "),
                                    );
                                }
                                if let Some(dst) = target {
                                    ui.label(format!(
                                        "{} · +0x{dst:X}",
                                        tr("Cliquer sur la cible pour la suivre")
                                    ));
                                } else if row.destination.is_some() {
                                    ui.label(tr("Cible hors de la plage"));
                                }
                            });
                    }
                });
            });
        if let Some((pos, follow)) = click {
            if follow {
                self.jump(t, pos, true);
            } else {
                self.select(t, pos);
            }
            ui.ctx().request_repaint();
        }
    }
}
