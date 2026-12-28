use super::*;
use crate::interface::tr;

impl Draft {
    pub(super) fn insert(&mut self, mut w: Workspace) {
        if self.data.profiles.len() >= 32 {
            self.error = tr("Limite de 32 espaces de travail").into();
            return;
        }
        let stem = w.name.chars().take(55).collect::<String>();
        let mut i = 2;
        while self
            .data
            .profiles
            .iter()
            .any(|o| o.name.to_lowercase() == w.name.to_lowercase())
        {
            w.name = format!("{stem} {i}");
            i += 1;
        }
        self.data.active = self.data.profiles.len();
        self.data.profiles.push(w);
        self.error.clear();
    }
    fn io(&mut self, save: bool) {
        let dlg = (if save {
            crate::locations::ExportSpace
        } else {
            crate::locations::ImportSpace
        })
        .dialog()
        .add_filter(tr("Disposition ImHex et HexaForge"), &["hexlyt"]);
        let result = if save {
            let Some(mut path) = dlg.set_file_name("Espace.hexlyt").save_file() else {
                return;
            };
            if !exchange::is_layout(&path) {
                path.as_mut_os_string().push(".hexlyt");
            }
            exchange::save(&path, self.data.current())
        } else {
            let Some(path) = dlg.pick_file() else {
                return;
            };
            exchange::load(&path).map(|w| self.insert(w))
        };
        if let Err(e) = result {
            self.error = e.to_string();
        }
    }
    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Espaces de travail"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button(tr("Exporter…"))
                    .on_hover_text(tr("Exporter la disposition au format .hexlyt"))
                    .clicked()
                {
                    self.io(true);
                }
                if ui.button(tr("Importer…")).clicked() {
                    self.io(false);
                }
            });
        });
        ui.separator();
        ui.add_space(5.);
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("profiles")
                .selected_text(&self.data.current().name)
                .width(172.)
                .show_ui(ui, |ui| {
                    for (i, w) in self.data.profiles.iter().enumerate() {
                        ui.selectable_value(&mut self.data.active, i, &w.name);
                    }
                });
            if ui.button(tr("Dupliquer")).clicked() {
                let mut next = self.data.current().clone();
                next.locked = false;
                self.insert(next);
            }
            if ui.button(tr("Nouveau")).clicked() {
                self.insert(Workspace {
                    name: tr("Espace").into(),
                    ..Default::default()
                });
            }
            if ui
                .add_enabled(
                    self.data.profiles.len() > 1 && !self.data.current().locked,
                    Button::new(tr("Supprimer")),
                )
                .clicked()
            {
                self.data.profiles.remove(self.data.active);
                self.data.active = self.data.active.saturating_sub(1);
            }
            let w = self.data.current_mut();
            ui.checkbox(&mut w.locked, tr("Verrouiller"))
                .on_hover_text(tr(
                    "Garder cette disposition et ses dimensions lors de la prochaine ouverture",
                ));
        });
        let w = self.data.current_mut();
        ui.add_enabled_ui(!w.locked, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Nom"));
                ui.add(
                    TextEdit::singleline(&mut w.name)
                        .desired_width(135.)
                        .char_limit(64),
                );
                if ui.button(tr("Rétablir")).clicked() {
                    *w = Workspace {
                        name: w.name.clone(),
                        ..Workspace::default()
                    };
                }
                if ui.button(tr("Tout masquer")).clicked() {
                    for slot in &mut w.slots {
                        slot.visible = false;
                    }
                    w.mini = false;
                    w.tree = false;
                }
                ui.checkbox(&mut w.mini, tr("Mini-carte"));
            });
        });
        ui.add_space(5.);
        ui.label(small(tr("L’ordre va du bord extérieur vers la grille. Les positions et les tailles des fenêtres flottantes sont mémorisées.")));
    }
    fn slots(&mut self, ui: &mut Ui) {
        let w = self.data.current_mut();
        ui.add_enabled_ui(!w.locked, |ui| {
            let mut swap = None;
            let len = w.slots.len();
            Grid::new("workspaces")
                .striped(true)
                .num_columns(5)
                .spacing([12., 5.])
                .min_col_width(22.)
                .show(ui, |ui| {
                    for t in [
                        tr("Panneau"),
                        tr("Ancrage"),
                        tr("Taille"),
                        tr("Ordre"),
                        "Options",
                    ] {
                        ui.label(small(t));
                    }
                    ui.end_row();
                    for (i, s) in w.slots.iter_mut().enumerate() {
                        ui.checkbox(&mut s.visible, tr(s.kind.name()));
                        ComboBox::from_id_salt(("side", i))
                            .width(95.)
                            .selected_text(tr(s.edge.label()))
                            .show_ui(ui, |ui| {
                                for edge in s.edges() {
                                    ui.selectable_value(&mut s.edge, edge, tr(edge.label()));
                                }
                            });
                        if s.edge == Floating {
                            if ui.small_button(tr("Recentrer")).clicked() {
                                s.position = [140., 132.];
                                s.window = Slot::new(s.kind).window;
                            }
                        } else if s.kind.compact() {
                            ui.label(small(tr("Auto")));
                        } else {
                            let (min, _, max) = s.kind.limits();
                            ui.add(
                                DragValue::new(&mut s.size)
                                    .range(min..=max)
                                    .fixed_decimals(0)
                                    .suffix(" pt"),
                            );
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(i > 0, Button::new(tr("Haut")).small())
                                .clicked()
                            {
                                swap = Some((i, i - 1));
                            }
                            if ui
                                .add_enabled(i + 1 < len, Button::new(tr("Bas")).small())
                                .clicked()
                            {
                                swap = Some((i, i + 1));
                            }
                        });
                        match s.kind {
                            Inspector => {
                                ui.checkbox(&mut w.tree, "Structure");
                            }
                            TextSearch => {
                                ComboBox::from_id_salt("special-search")
                                    .selected_text(if w.constants {
                                        tr("Constantes")
                                    } else if w.expressions {
                                        "Expressions"
                                    } else {
                                        tr("Chaînes")
                                    })
                                    .show_ui(ui, |ui| {
                                        for (expr, constants, label) in [
                                            (false, false, tr("Chaînes")),
                                            (true, false, "Expressions"),
                                            (false, true, tr("Constantes")),
                                        ] {
                                            if ui
                                                .selectable_label(
                                                    w.expressions == expr
                                                        && w.constants == constants,
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                w.expressions = expr;
                                                w.constants = constants;
                                                ui.close();
                                            }
                                        }
                                    });
                            }
                            _ => {
                                ui.label("");
                            }
                        }
                        ui.end_row();
                    }
                });
            if let Some((a, b)) = swap {
                w.slots.swap(a, b);
            }
        });
    }
}
impl Workspaces {
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.menu_button(
            (
                crate::icons::Icon::Command(crate::Action::WorkspaceSettings).atom(),
                tr("Changer d’espace"),
            ),
            |ui| {
                for (i, w) in self.data.profiles.iter().enumerate() {
                    if ui
                        .selectable_label(i == self.data.active, &w.name)
                        .clicked()
                    {
                        self.switch = Some(i);
                        ui.close();
                    }
                }
            },
        );
    }
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut d) = self.draft.take() else {
            return;
        };
        let rect = ctx.content_rect();
        let mut apply = false;
        let mut cancel = false;
        let modal =
            crate::secondary::modal(ctx, Id::unique("dock-editor"), "Espaces de travail", |ui| {
                ui.set_width((rect.width() - 72.).clamp(340., 815.));
                let high = (rect.height() - 142.).clamp(165., 660.);
                ScrollArea::both()
                    .max_height(high)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        d.top(ui);
                        ui.separator();
                        d.slots(ui);
                    });
                ui.separator();
                if !d.error.is_empty() {
                    ui.colored_label(colors().warning, &d.error);
                }
                ui.horizontal_wrapped(|ui| {
                    let mut names = std::collections::HashSet::new();
                    let valid = d.data.profiles.iter().all(|w| {
                        !w.name.trim().is_empty() && names.insert(w.name.trim().to_lowercase())
                    });
                    if !valid {
                        ui.colored_label(
                            colors().warning,
                            tr("Chaque espace doit porter un nom distinct."),
                        );
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        apply = ui
                            .add_enabled(
                                valid,
                                Button::new(tr("Appliquer")).fill(colors().selection),
                            )
                            .clicked();
                        cancel = ui.button(tr("Annuler")).clicked();
                    });
                });
            });
        if apply {
            d.data.normalize();
            d.data.geometry = self.data.geometry.clone();
            if let Some(p) = &self.path
                && let Err(e) = config::save(p, &d.data)
            {
                d.error = e.to_string();
                self.draft = Some(d);
                return;
            }
            self.data = d.data;
            self.revision = self.revision.wrapping_add(1);
            self.switch = Some(self.data.active);
            ctx.request_repaint();
        } else if !modal.should_close() && !cancel {
            self.draft = Some(d);
        }
    }
}
