use super::*;
use crate::interface::tr;
use hexaforge_editor::symbols::{Family, Family::*, decode};
pub(crate) use hexaforge_editor::symbols::{MAX_INPUT, candidate, name};
use std::io;

pub(super) struct Decoder {
    input: String,
    choice: Option<Family>,
    output: Option<(Family, String)>,
    error: Option<String>,
}

impl Default for Decoder {
    fn default() -> Self {
        let input = Itanium.example();
        Self {
            input: input.into(),
            choice: None,
            output: decode(input, None),
            error: None,
        }
    }
}

fn selected(tab: &Tab) -> io::Result<String> {
    let range = tab
        .cursor
        .selection(tab.doc.len())
        .filter(|r| r.end - r.start <= MAX_INPUT as u64)
        .ok_or_else(|| io::Error::other(tr("Sélectionnez un symbole de 1 à 4 096 octets.")))?;
    let data = tab.doc.snapshot().slice(range)?;
    let value = String::from_utf8(data)
        .map_err(|_| io::Error::other(tr("La sélection doit être en UTF-8.")))?;
    Ok(value.trim_end_matches('\0').to_owned())
}

impl Decoder {
    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            changed |= ui
                .selectable_value(&mut self.choice, None, tr("Automatique"))
                .changed();
            for f in [Itanium, Microsoft, Rust, D] {
                changed |= ui
                    .selectable_value(&mut self.choice, Some(f), f.label())
                    .changed();
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(small(tr("SYMBOLE")));
            if ui.small_button(tr("Depuis la sélection")).clicked() {
                match selected(tab) {
                    Ok(text) => {
                        self.input = text;
                        changed = true;
                    }
                    Err(e) => {
                        self.error = Some(e.to_string());
                        self.output = None;
                    }
                }
            }
        });
        changed |= ui
            .add(
                TextEdit::singleline(&mut self.input)
                    .font(TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .char_limit(MAX_INPUT + 1),
            )
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Exemples")));
            for f in [Itanium, Microsoft, Rust, D] {
                if ui.small_button(f.label()).clicked() {
                    self.input = f.example().into();
                    self.choice = None;
                    changed = true;
                }
            }
        });
        if changed {
            self.error = None;
            self.output = decode(&self.input, self.choice);
        }
        ui.separator();
        if let Some((family, value)) = &self.output {
            ui.horizontal(|ui| {
                ui.label(small(family.label()));
                copy(ui, value);
            });
            ui.add(
                Label::new(mono(value, colors().accent))
                    .wrap()
                    .selectable(true),
            );
        } else if let Some(message) = &self.error {
            warning(ui, message);
        } else if self.input.len() > MAX_INPUT {
            warning(ui, tr("Symbole supérieur à 4 096 octets."));
        } else if !self.input.is_empty() {
            warning(ui, tr("Symbole non reconnu ou format non pris en charge."));
        }
    }
}
