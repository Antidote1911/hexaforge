use super::*;
use crate::interface::tr;
use hexaforge_models::language::Binding;

const HEADERS: [(&str, f32); 7] = [
    ("Nom ou chemin", 210.),
    ("Type", 116.),
    ("Valeur", 144.),
    ("Adresse", 112.),
    ("Taille", 70.),
    ("Ligne", 56.),
    ("Origine", 96.),
];

impl Row<'_> {
    pub(super) fn cell(self, index: usize, base: Base, format: Format, report: &Report) -> String {
        match index {
            0 => self.path().into(),
            1 => self.ty().into(),
            2 => self.value(format),
            3 => self
                .field()
                .map(|f| format!("0x{:X}", base.display(f.range.start)))
                .unwrap_or_default(),
            4 => self
                .field()
                .map(|f| {
                    if let Some(bits) = &f.bit_range {
                        format!("{} b", bits.end - bits.start)
                    } else {
                        format!("{} o", f.range.end - f.range.start)
                    }
                })
                .unwrap_or_default(),
            5 => self
                .line()
                .map(|n| report.variables.sources.location(n).1.to_string())
                .unwrap_or_default(),
            _ => match self {
                Row::Local(v) if v.binding == Binding::Input => tr("Entrée (in)"),
                Row::Local(v) if matches!(v.binding, Binding::Output { .. }) => tr("Sortie (out)"),
                Row::Local(v) if v.fixed => tr("Constante"),
                Row::Local(_) => tr("Locale"),
                Row::Field(_) => "Document",
            }
            .into(),
        }
    }
}

impl Viewer {
    pub(super) fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let old = self.scope;
            for (scope, label) in [
                (Scope::All, tr("Tout")),
                (Scope::Local, tr("Locales")),
                (Scope::Fields, tr("Champs")),
            ] {
                ui.selectable_value(&mut self.scope, scope, label);
            }
            if ui
                .add(
                    TextEdit::singleline(&mut self.query)
                        .desired_width(176.)
                        .char_limit(128)
                        .hint_text(tr("Nom, type ou valeur")),
                )
                .changed()
                || old != self.scope
            {
                self.selected = 0;
            }
            containers::menu::MenuButton::new(tr("Colonnes"))
                .config(
                    containers::menu::MenuConfig::default()
                        .close_behavior(PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| {
                    for ((name, _), hidden) in HEADERS.iter().skip(1).zip(&mut self.hidden) {
                        let mut visible = !*hidden;
                        if ui.checkbox(&mut visible, tr(name)).changed() {
                            *hidden = !visible;
                        }
                    }
                });
            let formats = [
                (Format::Native, tr("Modèle")),
                (Format::Decimal, tr("Décimal")),
                (Format::Hex, tr("Hexadécimal")),
                (Format::Binary, tr("Binaire")),
                (Format::Octal, "Octal"),
            ];
            let title = formats.iter().find(|(f, _)| *f == self.format).unwrap().1;
            ComboBox::from_id_salt("variable-format")
                .selected_text(tr(title))
                .width(119.)
                .show_ui(ui, |ui| {
                    for (fmt, label) in formats {
                        ui.selectable_value(&mut self.format, fmt, tr(label));
                    }
                })
                .response
                .on_hover_text(tr("Format des valeurs entières"));
        });
    }
    pub(super) fn table(
        &mut self,
        ui: &mut Ui,
        rows: &[Row<'_>],
        report: &Report,
        base: Base,
    ) -> Option<Jump> {
        let mut jump = None;
        let widths: Vec<_> = HEADERS
            .iter()
            .enumerate()
            .filter(|(i, _)| *i == 0 || !self.hidden[i - 1])
            .collect();
        let gap = ui.spacing().item_spacing.x;
        let width = widths.iter().map(|(_, (_, w))| *w + gap).sum::<f32>();
        let height = ui.spacing().interact_size.y.max(22.);
        ScrollArea::horizontal()
            .id_salt("variables-x")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(width.max(ui.available_width()));
                ui.horizontal(|ui| {
                    for (_, (name, w)) in &widths {
                        ui.add_sized(
                            [*w, height],
                            Label::new(small(tr(name).to_uppercase()))
                                .halign(Align::Min)
                                .truncate(),
                        );
                    }
                });
                ScrollArea::vertical()
                    .id_salt(("variables-y", self.scope as u8, &self.query))
                    .auto_shrink([false, false])
                    .show_rows(ui, height, rows.len(), |ui, visible| {
                        for i in visible {
                            let row = rows[i];
                            let selected = i == self.selected;
                            if selected || i % 2 == 0 {
                                let rect = Rect::from_min_size(
                                    ui.next_widget_position(),
                                    vec2(width, height),
                                );
                                ui.painter().rect_filled(
                                    rect,
                                    2.,
                                    if selected {
                                        colors().selection
                                    } else {
                                        colors().surface
                                    },
                                );
                            }
                            ui.horizontal(|ui| {
                                for &(index, (_, w)) in &widths {
                                    let text = row.cell(index, base, self.format, report);
                                    let color = match index {
                                        0 if row.field().is_none() => colors().accent,
                                        2 => colors().value,
                                        _ => colors().text,
                                    };
                                    let resp = ui.add_sized(
                                        [*w, height],
                                        Label::new(mono(&text, color))
                                            .halign(Align::Min)
                                            .truncate()
                                            .selectable(false)
                                            .sense(Sense::click()),
                                    );
                                    if resp.clicked() {
                                        self.selected = i;
                                        if let Some(field) = row.field()
                                            && !field.range.is_empty()
                                        {
                                            jump = Some(Jump::Range(field.range.clone()));
                                        }
                                    }
                                    if !text.is_empty() {
                                        resp.on_hover_text(text);
                                    }
                                }
                            });
                        }
                    });
            });
        jump
    }
}
