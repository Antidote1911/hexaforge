use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{
    Tab,
    addressing::Base,
    locations,
    theme::{mono, small},
    widgets::progress,
};
use eframe::egui::*;

impl Classification {
    fn choose(&mut self, magic: bool) {
        let picks = if magic {
            locations::MagicBase
                .dialog()
                .add_filter(tr("Base Magic compilée"), &["mgc"])
                .pick_files()
        } else {
            locations::YaraRules
                .dialog()
                .add_filter(tr("Règles YARA"), &["yar", "yara"])
                .pick_files()
        };
        if let Some(paths) = picks {
            match self.files.add(paths, magic) {
                Ok(()) => self.clear(),
                Err(e) => self.message = e.to_string(),
            }
        }
    }
    fn inputs(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Ajouter des bases .mgc…")).clicked() {
                self.choose(true);
            }
            if ui.button(tr("Ajouter des règles YARA…")).clicked() {
                self.choose(false);
            }
            if !self.files.is_empty() && ui.button(tr("Tout retirer")).clicked() {
                self.files = Files::default();
                self.clear();
            }
        });
        if self.files.is_empty() {
            ui.label(tr(
                "Choisissez des fichiers locaux de confiance pour cet onglet.",
            ));
            ui.label(small(tr("Magic lit les premiers 256 Kio contigus. YARA examine la plage entière, jusqu’à 64 Mio, sans inclusions.")));
            return;
        }
        let mut removed = false;
        ScrollArea::vertical()
            .id_salt("sources")
            .max_height(90.)
            .show(ui, |ui| {
                for (name, paths) in [
                    ("MAGIC", &mut self.files.magic),
                    ("YARA", &mut self.files.rules),
                ] {
                    paths.retain(|p| {
                        let remove = ui
                            .horizontal(|ui| {
                                let remove = ui
                                    .small_button("×")
                                    .on_hover_text(tr("Retirer de la liste"))
                                    .clicked();
                                ui.label(small(name));
                                ui.add(Label::new(p.display().to_string()).truncate())
                                    .on_hover_text(p.display().to_string());
                                remove
                            })
                            .inner;
                        removed |= remove;
                        !remove
                    });
                }
            });
        if removed {
            self.clear();
        }
    }

    fn results(&mut self, ui: &mut Ui, base: Base) -> Option<Range<u64>> {
        let report = self.report.as_ref()?;
        let mut jump = None;
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                say!(
                    "0x{:X} · {} octets" => "0x{:X} · {} bytes",
                    base.display(report.range.start),
                    report.range.end - report.range.start
                ),
                colors().accent,
            ));
            if !report.rules.is_empty() {
                ui.label(say!(
                    "{} / {} règles reconnues" => "{} / {} rules matched",
                    report.matched(),
                    report.rules.len()
                ));
                ui.checkbox(&mut self.matches_only, tr("Correspondances seules"));
                let mut show = !self.muted;
                if ui.checkbox(&mut show, tr("Surligner")).changed() {
                    self.muted = !show;
                }
            }
        });
        for value in &report.bases {
            ui.horizontal_wrapped(|ui| {
                ui.label(small("MAGIC"));
                ui.add(Label::new(value).wrap().selectable(true));
            });
        }
        if report.rules.is_empty() {
            return None;
        }
        if self.matches_only && self.selected >= report.matched() {
            self.selected = 0;
        }
        ui.columns(2, |cols| {
            let ui = &mut cols[0];
            ui.label(small(tr("RÈGLES ET FICHIERS")));
            if self.matches_only && report.matched() == 0 {
                ui.label(tr("Aucune correspondance"));
            }
            ScrollArea::vertical()
                .id_salt("rules")
                .max_height(272.)
                .show(ui, |ui| {
                    for (i, r) in report.rules.iter().enumerate() {
                        if !r.matched && self.matches_only {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                if r.matched {
                                    colors().value
                                } else {
                                    colors().muted
                                },
                                if r.matched { "●" } else { "○" },
                            );
                            if ui
                                .add(Button::selectable(self.selected == i, &r.name).truncate())
                                .on_hover_text(&r.name)
                                .clicked()
                            {
                                self.selected = i;
                            }
                            ui.add(Label::new(small(&r.file)).truncate())
                                .on_hover_text(&r.file);
                        });
                    }
                });
            let Some(rule) = report
                .rules
                .get(self.selected)
                .filter(|r| !self.matches_only || r.matched)
            else {
                return;
            };
            let ui = &mut cols[1];
            ui.label(small(
                say!("VARIABLES ET PLAGES · {}" => "VARIABLES AND RANGES · {}", rule.hits.len()),
            ));
            if !rule.tags.is_empty() {
                ui.add(Label::new(mono(&rule.tags, colors().accent)).truncate())
                    .on_hover_text(&rule.tags);
            }
            if !rule.description.is_empty() {
                ui.add(Label::new(&rule.description).wrap());
            }
            if !rule.matched {
                ui.label(tr("Condition non vérifiée"));
            } else if rule.hits.is_empty() {
                ui.label(tr("Condition vérifiée sans plage publique."));
            }
            let height = ui.spacing().interact_size.y;
            ScrollArea::vertical()
                .id_salt(("hits", self.selected))
                .max_height(230.)
                .show_rows(ui, height, rule.hits.len(), |ui, ids| {
                    for i in ids {
                        let h = &rule.hits[i];
                        ui.horizontal(|ui| {
                            let address = format!(
                                "0x{:X} → 0x{:X}",
                                base.display(h.range.start),
                                base.display(h.range.end - 1)
                            );
                            if ui
                                .button(mono(address, colors().value))
                                .on_hover_text(say!(
                                    "Sélectionner {} octets" => "Select {} bytes",
                                    h.range.end - h.range.start
                                ))
                                .clicked()
                            {
                                jump = Some(h.range.clone());
                            }
                            ui.add(Label::new(&*h.variable).truncate())
                                .on_hover_text(&*h.variable);
                        });
                    }
                });
        });
        jump
    }
}

impl Tab {
    pub fn classification_window(&mut self, ctx: &Context, enabled: bool) {
        if !self.detection.classification.visible {
            return;
        }
        let name = self.title();
        let selection = self.cursor.selection(self.doc.len());
        let origin = self.mapping.as_ref().map_or(0, |m| m.regions[0].start);
        let state = &mut self.detection.classification;
        let mut open = true;
        let mut jump = None;
        let rect = ctx.content_rect();
        let size = vec2(
            780f32.min(rect.width() - 40.),
            530f32.min(rect.height() - 65.),
        );
        crate::secondary::tool(
            ctx,
            Id::unique("classification"),
            tr("Classification locale · Magic et YARA"),
            &mut open,
            enabled,
            |window| {
                window
                    .default_size(size)
                    .default_pos(rect.center() - size * 0.5)
                    .min_width(440.)
                    .vscroll(true)
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(tr("SOURCE")));
                    ui.selectable_value(&mut state.selection, false, tr("Document"));
                    ui.add_enabled_ui(selection.is_some(), |ui| {
                        ui.selectable_value(&mut state.selection, true, tr("Sélection"));
                    });
                    ui.add(Label::new(mono(&name, colors().accent)).truncate());
                });
                ui.separator();
                ui.add_enabled_ui(state.job.is_none(), |ui| state.inputs(ui));
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if let Some(job) = &state.job {
                        progress(ui, "Classification", job);
                    } else {
                        let target = if state.selection {
                            selection.clone()
                        } else {
                            Some(origin..self.doc.len())
                        };
                        let ready = target.is_some() && !self.loading && !state.files.is_empty();
                        if ui
                            .add_enabled(
                                ready,
                                Button::new(tr("Analyser")).fill(colors().selection),
                            )
                            .clicked()
                            && let Some(range) = target
                        {
                            state.run(self.doc.snapshot(), range, name.clone());
                        }
                        if state.report.is_some()
                            && ui.button(tr("Effacer les résultats")).clicked()
                        {
                            state.clear();
                        }
                        if state.selection && selection.is_none() {
                            ui.label(small(tr("Sélectionnez une plage ou choisissez Document.")));
                        }
                    }
                });
                if !state.message.is_empty() {
                    ui.colored_label(colors().warning, &state.message);
                }
                jump = state.results(ui, self.base);
            },
        );
        state.visible = open;
        if state.job.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }
        if let Some(range) = jump {
            self.clear_columns();
            self.cursor.select(range);
            self.reason = Some(tr("Classification YARA"));
        }
    }
}
