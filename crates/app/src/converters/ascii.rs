use super::*;
use crate::interface::tr;

const CONTROLS: [&str; 33] = [
    "NUL", "SOH", "STX", "ETX", "EOT", "ENQ", "ACK", "BEL", "BS", "HT", "LF", "VT", "FF", "CR",
    "SO", "SI", "DLE", "DC1", "DC2", "DC3", "DC4", "NAK", "SYN", "ETB", "CAN", "EM", "SUB", "ESC",
    "FS", "GS", "RS", "US", "SP",
];

fn label(code: u8) -> String {
    match code {
        0..=32 => CONTROLS[code as usize].into(),
        127 => "DEL".into(),
        _ => char::from(code).to_string(),
    }
}

pub(super) struct AsciiTable {
    code: u8,
    octal: bool,
    error: bool,
}

impl Default for AsciiTable {
    fn default() -> Self {
        Self {
            code: b'A',
            octal: false,
            error: false,
        }
    }
}

impl AsciiTable {
    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.octal, tr("Octal"));
            if ui.button(tr("Lire dans le document")).clicked() {
                if let Some(b) = sample(tab, 1).filter(|b| b[0].is_ascii()) {
                    self.code = b[0];
                    self.error = false;
                } else {
                    self.error = true;
                }
            }
        });
        if self.error {
            warning(ui, tr("Octet absent ou hors ASCII."));
        }
        let code = self.code;
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(label(code), colors().accent).strong());
            for (name, value) in [
                (tr("Décimal"), code.to_string()),
                ("Hex", format!("0x{code:02X}")),
                (tr("Binaire"), format!("{code:08b}")),
                ("Octal", format!("{code:03o}")),
            ] {
                if name == "Octal" && !self.octal {
                    continue;
                }
                ui.label(small(tr(name)));
                if ui
                    .button(mono(&value, colors().text))
                    .on_hover_text(tr("Copier"))
                    .clicked()
                {
                    ui.ctx().copy_text(value);
                }
            }
        });
        ui.separator();
        // Keep 00, 20, 40 and 60 aligned across the four columns.
        Grid::new("ascii-codes")
            .spacing([8., 2.])
            .min_col_width(0.)
            .min_row_height(17.)
            .show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 17.;
                ui.spacing_mut().button_padding.y = 1.;
                for _ in 0..4 {
                    ui.label(small(if self.octal {
                        "DEC  HEX  OCT"
                    } else {
                        "DEC  HEX"
                    }));
                    ui.label(small(tr("Car.")));
                }
                ui.end_row();
                for row in 0..32 {
                    for col in 0..4 {
                        let b = row + col * 32;
                        let mut text = format!("{b:3}   {b:02X}");
                        if self.octal {
                            text.push_str(&format!("  {b:03o}"));
                        }
                        let color = if b == code {
                            colors().accent
                        } else {
                            colors().muted
                        };
                        ui.label(mono(text, color).size(12.));
                        let glyph = mono(
                            label(b),
                            if b.is_ascii_control() {
                                colors().warning
                            } else {
                                colors().text
                            },
                        )
                        .size(12.);
                        if ui
                            .add_sized([38., 17.], Button::new(glyph).selected(code == b))
                            .clicked()
                        {
                            self.code = b;
                            self.error = false;
                        }
                    }
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn printable_labels_and_control_mnemonics_are_unambiguous() {
        let names = (0..=127)
            .map(label)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(names.len(), 128);
        assert_eq!(label(0x0a), "LF");
        assert_eq!(label(0x20), "SP");
        assert_eq!(label(0x41), "A");
        assert_eq!(label(0x7f), "DEL");
    }
}
