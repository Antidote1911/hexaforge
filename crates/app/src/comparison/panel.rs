use super::Options;
use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{Action, export::Format, theme::*, widgets};
use eframe::egui::*;

pub(super) fn description(kind: Kind) -> (&'static str, Color32) {
    match kind {
        Kind::Changed => (tr("Modifié"), colors().warning),
        Kind::Added => (tr("Ajout"), colors().value),
        Kind::Removed => (tr("Suppression"), crate::theme::readable(255, 136, 149)),
        Kind::Equal => (tr("Identique"), colors().muted),
    }
}
pub(super) fn bounds(r: &Range<u64>) -> String {
    if r.is_empty() {
        say!("0x{:X} (vide)" => "0x{:X} (empty)", r.start)
    } else {
        format!("0x{:X}…0x{:X}", r.start, r.end - 1)
    }
}

fn source(ui: &mut Ui, tabs: &[Tab], s: &mut Side, k: usize, active: &mut usize) {
    let name = ["A", "B"][k];
    let color = [colors().accent, colors().value][k];
    let idx = tabs.iter().position(|t| t.id == s.id).unwrap();
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(*active == idx, RichText::new(name).color(color).strong())
            .on_hover_text(tr("Afficher cet onglet"))
            .clicked()
        {
            *active = idx;
        }
        let width = (ui.available_width() - 365.).clamp(112., 255.);
        ComboBox::from_id_salt(("side", k))
            .width(width)
            .truncate()
            .selected_text(tabs[idx].title())
            .show_ui(ui, |ui| {
                for (i, t) in tabs.iter().enumerate() {
                    if ui
                        .selectable_label(i == idx, format!("{}   ·   {}", i + 1, t.title()))
                        .clicked()
                        && i != idx
                    {
                        *s = Side::new(t);
                    }
                }
            });
        let t = &tabs[idx];
        ui.selectable_value(&mut s.full, true, tr("Tout"));
        ui.selectable_value(&mut s.full, false, tr("Plage"));
        let selection = t.cursor.selection(t.doc.len());
        if ui
            .add_enabled(selection.is_some(), Button::new(tr("Sélection")))
            .on_hover_text(tr("Reprendre la sélection actuelle"))
            .clicked()
        {
            s.full = false;
            s.set(selection.unwrap());
        }
        if s.full {
            ui.label(small(say!("{} octets" => "{} bytes", t.doc.len())));
        }
    });
    if !s.full {
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Début")));
            ui.add(
                TextEdit::singleline(&mut s.at)
                    .font(TextStyle::Monospace)
                    .desired_width(151.),
            )
            .on_hover_text(tr("Décalage physique, à partir de zéro"));
            ui.label(small(tr("Longueur")));
            ui.add(
                TextEdit::singleline(&mut s.len)
                    .font(TextStyle::Monospace)
                    .desired_width(135.),
            );
        });
    }
}
fn settings(ui: &mut Ui, opts: &mut Options) {
    ui.set_min_width(245.);
    ui.label(RichText::new(tr("Réalignement")).strong());
    ui.add_enabled_ui(opts.myers, |ui| {
        ui.horizontal(|ui| {
            ui.label(tr("Fenêtre"));
            ui.add(
                DragValue::new(&mut opts.window)
                    .range(64..=8192)
                    .suffix(tr(" octets")),
            );
        });
        ui.horizontal(|ui| {
            ui.label(tr("Seuil rapide"));
            ui.add(DragValue::new(&mut opts.quick_match).range(0..=opts.window))
                .on_hover_text(tr("Accepter un décalage après cette suite d’octets identiques. Zéro désactive ce raccourci."));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Correspondance min."));
            ui.add(DragValue::new(&mut opts.min_match).range(1..=opts.window));
        });
    });
    ui.separator();
    ui.horizontal(|ui| {
        ui.label(tr("Lignes max."));
        ui.add(
            DragValue::new(&mut opts.max_rows)
                .range(1..=1_000_000)
                .speed(250.),
        );
    });
    if ui.button(tr("Réinitialiser")).clicked() {
        *opts = Options::default();
    }
}
fn preview(t: &Tab, r: &Range<u64>, columns: usize) -> String {
    if r.is_empty() {
        return "—".into();
    }
    let end = r.start.saturating_add(columns as u64).min(r.end);
    let Ok(data) = t.doc.snapshot().window(r.start..end) else {
        return tr("Lecture impossible").into();
    };
    let mut s = String::new();
    for b in data {
        use std::fmt::Write;
        if let Some(b) = b {
            let _ = write!(s, "{b:02X} ");
        } else {
            s.push_str("-- ");
        }
    }
    if end < r.end {
        s.push('…');
    }
    s
}
fn display_row(ui: &mut Ui, pair: [&Tab; 2], row: Option<&Row>, selected: bool) -> Option<usize> {
    let w = ui.available_width();
    let (r, response) = ui.allocate_exact_size(
        vec2(w, 24.),
        if row.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let p = ui.painter_at(r);
    let (name, color) = row.map_or((tr("Écart"), colors().muted), |row| description(row.kind));
    if selected || response.hovered() || row.is_none() {
        p.rect_filled(
            r,
            3.,
            if selected {
                colors().selection
            } else {
                colors().surface
            },
        );
    }
    let origin = r.left_center();
    let column = (w - 115.) / 2.;
    p.text(
        origin + vec2(9., 0.),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(13.),
        color,
    );
    if selected {
        p.rect_filled(Rect::from_min_size(r.min, vec2(3., r.height())), 1., color);
    }
    for (k, t) in pair.into_iter().enumerate() {
        let start = 107. + k as f32 * column;
        let x = origin + vec2(start, 0.);
        let digits = format!("{:08X}", t.doc.len()).len();
        let size_x = 15. + (digits + 2) as f32 * 8.;
        let data_x = size_x + 78.;
        let cell = p.with_clip_rect(Rect::from_min_size(
            pos2(x.x, r.top()),
            vec2(column - 6., r.height()),
        ));
        let tint = [colors().accent, colors().value][k];
        if let Some(row) = row {
            let span = if k == 0 { &row.a } else { &row.b };
            let text = format!("0x{:0digits$X}", span.start);
            cell.text(x, Align2::LEFT_CENTER, text, FontId::monospace(13.), tint);
            cell.text(
                x + vec2(size_x, 0.),
                Align2::LEFT_CENTER,
                (span.end - span.start).to_string(),
                FontId::monospace(13.),
                colors().muted,
            );
            let columns = ((column - data_x - 14.) / 23.6).clamp(0., 18.) as usize;
            if columns > 0 {
                cell.text(
                    x + vec2(data_x, 0.),
                    Align2::LEFT_CENTER,
                    preview(t, span, columns),
                    FontId::monospace(13.),
                    if row.kind == Kind::Equal {
                        colors().muted
                    } else {
                        colors().text
                    },
                );
            }
        } else {
            for (offset, label, ink) in [
                (0., [tr("A  ·  Début"), tr("B  ·  Début")][k], tint),
                (size_x, tr("Octets"), colors().muted),
                (data_x, tr("Aperçu hexadécimal"), colors().muted),
            ] {
                cell.text(
                    x + vec2(offset, 0.),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(12.),
                    ink,
                );
            }
        }
    }
    if let Some(row) = row {
        let a = bounds(&row.a);
        let b = bounds(&row.b);
        response.context_menu(|ui| {
            for (name, text) in [
                (tr("Copier les bornes A"), a.clone()),
                (tr("Copier les bornes B"), b.clone()),
                (tr("Copier les deux plages"), format!("A  {a}\nB  {b}")),
            ] {
                if ui.button(name).clicked() {
                    ui.ctx().copy_text(text);
                    ui.close();
                }
            }
        });
        response.clone().on_hover_text(say!(
            "A   {a}\nB   {b}\nCliquez dans une colonne pour afficher son onglet." => "A   {a}\nB   {b}\nClick a column to show its tab."
        ));
    }
    if response.clicked() {
        Some(usize::from(
            response
                .interact_pointer_pos()
                .is_some_and(|v| v.x >= origin.x + 107. + column),
        ))
    } else {
        None
    }
}
impl Comparison {
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        tabs: &mut [Tab],
        active: &mut usize,
        action: &mut Option<Action>,
        message: &mut String,
    ) {
        let Ok(pair) = self.indices(tabs) else {
            self.close();
            *message = tr("Comparaison fermée avec sa source").into();
            return;
        };
        if let Err(e) = self.refresh(tabs, pair) {
            self.notice = e.to_string();
        }
        if self.job.is_some() || self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        ui.set_min_height(ui.available_height());
        let opts = self.options;
        let mut start = false;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(tr("Comparaison"))
                    .color(colors().accent)
                    .strong(),
            );
            ui.separator();
            ui.selectable_value(&mut self.options.myers, false, tr("Par position"));
            ui.selectable_value(&mut self.options.myers, true, "Myers");
            ui.menu_button(tr("Réglages"), |ui| settings(ui, &mut self.options));
            if ui
                .toggle_value(&mut self.visual.open, tr("Graphe et vues"))
                .changed()
            {
                self.visual.toggled();
            }
            ui.checkbox(&mut self.options.ignore_case, tr("Ignorer la casse ASCII"));
            if ui
                .checkbox(&mut self.matches, tr("Correspondances"))
                .changed()
            {
                self.scroll = true;
                if !self.matches && self.row().is_some_and(|r| r.kind == Kind::Equal) {
                    self.current = None;
                }
            }
            start = ui
                .add(
                    Button::new(RichText::new(tr("Comparer")).color(colors().text))
                        .fill(colors().selection),
                )
                .clicked();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = ui
                    .button("×")
                    .on_hover_text(tr("Fermer la comparaison"))
                    .clicked();
            });
        });
        if close {
            self.close();
            return;
        }
        let sides = self.sides.as_mut().unwrap();
        let before = sides.clone();
        ui.columns(2, |cols| {
            for (k, side) in sides.iter_mut().enumerate() {
                cols[k].push_id(k, |ui| source(ui, tabs, side, k, active));
            }
        });
        if *sides != before || self.options != opts {
            self.reset();
            self.notice = tr("Paramètres modifiés. Cliquez sur Comparer.").into();
        }
        if start {
            if let Err(e) = self.start(tabs, true) {
                self.notice = e.to_string();
            }
            ui.ctx().request_repaint();
        }
        if let Some(job) = self.job.as_ref() {
            ui.horizontal(|ui| widgets::progress(ui, tr("Comparaison"), job));
            return;
        }
        let Some(report) = self.report.clone() else {
            ui.colored_label(colors().muted, &self.notice);
            return;
        };
        if self.visual.open {
            self.visual_panel(ui, tabs, pair, active, &report);
        }
        let n = report.differences.len();
        let mut merge = None;
        ui.horizontal_wrapped(|ui| {
            if n == 0 {
                ui.colored_label(colors().value, tr("Aucune différence"));
            } else {
                let rank = if self.row().is_some_and(|r| r.kind != Kind::Equal) {
                    format!("{} / ", self.rank() + 1)
                } else {
                    String::new()
                };
                ui.label(mono(
                    say!("{rank}{n} écart{}" => "{rank}{n} difference{}", if n > 1 { "s" } else { "" }),
                    colors().text,
                ));
                for (title, prev) in [(tr("Précédent"), true), (tr("Suivant"), false)] {
                    if ui.button(title).clicked() {
                        let _ = self.navigate(tabs, prev);
                    }
                }
                ui.separator();
                for (target, name) in [(1, tr("A vers B")), (0, tr("B vers A"))] {
                    let result = self.check_merge(tabs, pair, target);
                    let response = ui.add_enabled(result.is_ok(), Button::new(name));
                    if let Err(e) = result {
                        response.on_disabled_hover_text(e.to_string());
                    } else if response
                        .on_hover_text(tr("Fusionner l’écart sélectionné en une opération annulable"))
                        .clicked()
                    {
                        merge = Some(target);
                    }
                }
            }
            ui.menu_button(tr("Exporter"), |ui| {
                for format in Format::ALL {
                    if ui.button(format.label()).clicked() {
                        *action = Some(Action::ExportDiff(format));
                        ui.close();
                    }
                }
            });
            ui.label(small(
                tr("Décalages physiques   ·   Clic droit pour copier les bornes"),
            ));
        });
        if let Some(k) = merge {
            match self.merge(tabs, k) {
                Ok(i) => {
                    *active = i;
                    ui.ctx().request_repaint();
                    return;
                }
                Err(e) => *message = e.to_string(),
            }
        }
        let docs = pair.map(|i| &tabs[i]);
        display_row(ui, docs, None, false);
        let count = if self.matches { report.rows.len() } else { n };
        let mut scroll = ScrollArea::vertical()
            .id_salt("comparison-rows")
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll) {
            let item = if self.matches {
                self.current.unwrap_or(0)
            } else {
                self.rank()
            };
            scroll = scroll.vertical_scroll_offset(
                item.saturating_sub(1) as f32 * (24. + ui.spacing().item_spacing.y),
            );
        }
        let mut select = None;
        scroll.show_rows(ui, 24., count, |ui, range| {
            for rank in range {
                let i = if self.matches {
                    rank
                } else {
                    report.differences[rank]
                };
                if let Some(k) =
                    display_row(ui, docs, Some(&report.rows[i]), Some(i) == self.current)
                {
                    select = Some((i, k));
                }
            }
        });
        if let Some((i, k)) = select {
            self.select(tabs, pair, i, k);
            *active = pair[k];
        }
    }
}
