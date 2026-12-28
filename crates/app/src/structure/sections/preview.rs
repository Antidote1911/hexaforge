use super::*;
use crate::interface::tr;
use std::io;

const PAGE: u64 = 256;

impl Data<'_> {
    pub(super) fn page(&self, index: u64) -> io::Result<(u64, Vec<u8>)> {
        let start = self
            .range
            .start
            .checked_add(index.saturating_mul(PAGE))
            .filter(|&p| p <= self.range.end)
            .ok_or_else(|| io::Error::other(tr("Page hors limites")))?;
        let end = start.saturating_add(PAGE).min(self.range.end);
        let bytes = if let Some(data) = self.bytes {
            data[start as usize..end as usize].to_vec()
        } else {
            self.source.snapshot().slice(start..end)?
        };
        Ok((start, bytes))
    }
}

fn collect<'a>(fields: &'a [Field], rows: &mut Vec<&'a Field>) {
    for f in fields {
        rows.push(f);
        collect(&f.children, rows);
    }
}

impl Viewer {
    fn fields(&mut self, ui: &mut Ui, data: &Data<'_>) -> Option<Range<u64>> {
        let mut rows = vec![];
        collect(data.fields, &mut rows);
        if rows.is_empty() {
            return None;
        }
        let mut selected = rows
            .iter()
            .position(|f| Some(&f.path) == self.field.as_ref());
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("CHAMP")));
            let mut choice = selected.map_or(0, |i| i + 1);
            if ComboBox::from_id_salt("section-fields")
                .width(208.)
                .selected_text(selected.map_or(tr("Tous les octets"), |i| &rows[i].path))
                .show_index(ui, &mut choice, rows.len() + 1, |i| {
                    if i == 0 {
                        tr("Tous les octets").to_owned()
                    } else {
                        rows[i - 1].path.clone()
                    }
                })
                .changed()
            {
                selected = choice.checked_sub(1);
                self.field = selected.map(|i| rows[i].path.clone());
                self.page = selected.map_or(0, |i| (rows[i].range.start - data.range.start) / PAGE);
            }
            if let Some(i) = selected {
                let f = rows[i];
                ui.add(
                    Label::new(mono(
                        format!(
                            "0x{:X}   {} o   {}",
                            data.base.display(f.range.start),
                            f.range.end - f.range.start,
                            f.value
                        ),
                        colors().value,
                    ))
                    .truncate(),
                );
            }
        });
        selected.map(|i| rows[i].range.clone())
    }

    pub(super) fn preview(
        &mut self,
        ui: &mut Ui,
        data: &Data<'_>,
        sections: &Sections,
    ) -> Option<Action> {
        let mut action = None;
        let len = data.range.end - data.range.start;
        ui.horizontal(|ui| {
            ui.add_sized(
                [(ui.available_width() - 275.).max(95.), 25.],
                Label::new(RichText::new(&data.title).size(17.).strong())
                    .halign(Align::Min)
                    .truncate(),
            )
            .on_hover_text(&data.title);
            ui.label(mono(format!("{len} o"), colors().muted));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(bytes) = data.bytes {
                    if ui
                        .button(tr("Ouvrir en mémoire"))
                        .on_hover_text(tr(
                            "Créer un document indépendant, sans chemin sur le disque",
                        ))
                        .clicked()
                    {
                        action = Some(Action::Open(data.title.clone(), bytes.to_vec()));
                    }
                } else if ui
                    .add_enabled(len > 0, Button::new(tr("Ouvrir la plage")))
                    .clicked()
                {
                    action = Some(Action::Main(data.range.clone()));
                }
            });
        });
        if let Some((id, range)) = &data.origin {
            let section = sections
                .computed
                .get(id)
                .map_or(tr("Section principale"), |s| &s.name);
            ui.horizontal_wrapped(|ui| {
                ui.label(small(format!(
                    "Source  ·  {section}  ·  0x{:X}",
                    if *id == 0 {
                        data.source_base.display(range.start)
                    } else {
                        range.start
                    }
                )));
                if *id == 0
                    && !range.is_empty()
                    && ui.small_button(tr("Voir dans la cible")).clicked()
                {
                    action = Some(Action::Locate(range.clone()));
                }
                if *id != 0 && ui.small_button(tr("Voir la section")).clicked() {
                    self.target = Target::Computed(*id);
                    self.page = range.start / PAGE;
                    self.field = None;
                }
            });
        }
        if data.origin.is_some() && !matches!(self.target, Target::File(_)) {
            ui.ctx().request_repaint();
            return action;
        }
        let selected = self.fields(ui, data);
        ui.separator();
        let total = len.div_ceil(PAGE).max(1);
        self.page = self.page.min(total - 1);
        ui.horizontal(|ui| {
            ui.label(small(tr("OCTETS BRUTS")));
            if total > 1 {
                if ui.add_enabled(self.page > 0, Button::new("‹")).clicked() {
                    self.page -= 1;
                }
                let mut n = self.page + 1;
                if ui.add(DragValue::new(&mut n).range(1..=total)).changed() {
                    self.page = n - 1;
                }
                ui.label(small(format!("/ {total}")));
                if ui
                    .add_enabled(self.page + 1 < total, Button::new("›"))
                    .clicked()
                {
                    self.page += 1;
                }
            }
        });
        match data.page(self.page) {
            Ok((_, bytes)) if bytes.is_empty() => {
                ui.label(small(tr("Section vide")));
            }
            Ok((start, bytes)) => {
                ScrollArea::both()
                    .id_salt(("octets-section", &data.title, self.page))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        raw(ui, &bytes, start, data.base, selected.as_ref());
                    });
            }
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
        }
        action
    }
}

pub(in crate::structure) fn raw(
    ui: &mut Ui,
    bytes: &[u8],
    start: u64,
    base: Base,
    selected: Option<&Range<u64>>,
) {
    let font = FontId::monospace(13.);
    let w = ui.fonts_mut(|f| f.glyph_width(&font, '0'));
    let step = 2.8 * w;
    let left = if base.display(start.saturating_add(255)) > u64::from(u32::MAX) {
        18. * w
    } else {
        10. * w
    };
    let text = left + step * 16. + w;
    let width = text + 16. * w + 8.;
    let (area, _) = ui.allocate_exact_size(
        vec2(width, 22. * (1 + bytes.len().div_ceil(16)) as f32),
        Sense::hover(),
    );
    let p = ui.painter_at(area);
    let at = |x: f32, y: usize| area.min + vec2(x + 3., 11. + y as f32 * 22.);
    let label = |x, y, s: String, c| p.text(at(x, y), Align2::LEFT_CENTER, s, font.clone(), c);
    label(0., 0, tr("ADRESSE").into(), colors().muted);
    label(text, 0, "ASCII".into(), colors().muted);
    for col in 0..16 {
        label(
            left + col as f32 * step,
            0,
            format!("{col:02X}"),
            colors().muted,
        );
    }
    for (row, data) in bytes.chunks(16).enumerate() {
        let address = start + (row * 16) as u64;
        if row % 2 == 0 {
            p.rect_filled(
                Rect::from_min_size(at(0., row + 1) - vec2(3., 11.), vec2(width, 22.)),
                2.,
                colors().surface,
            );
        }
        label(
            0.,
            row + 1,
            format!("{:08X}", base.display(address)),
            colors().accent,
        );
        for (i, &byte) in data.iter().enumerate() {
            let x = left + i as f32 * step;
            let highlighted = selected.is_some_and(|s| s.contains(&(address + i as u64)));
            if highlighted {
                p.rect_filled(
                    Rect::from_min_size(at(x, row + 1) - vec2(3., 10.), vec2(step, 20.)),
                    1.,
                    colors().selection,
                );
            }
            label(
                x,
                row + 1,
                format!("{byte:02X}"),
                if highlighted {
                    colors().accent
                } else {
                    colors().text
                },
            );
        }
        let ascii = data
            .iter()
            .map(|&b| {
                if (32..127).contains(&b) {
                    char::from(b)
                } else {
                    '·'
                }
            })
            .collect();
        label(text, row + 1, ascii, colors().value);
    }
}
