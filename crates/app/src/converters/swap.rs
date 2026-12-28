use super::*;
use crate::interface::tr;
use crate::tab::hex_string;

const MAX_BYTES: usize = 256;

pub(super) struct Bytes {
    input: String,
    width: usize,
    load_error: Option<&'static str>,
}

impl Default for Bytes {
    fn default() -> Self {
        Self {
            input: "01 23 45 67 89 AB CD EF".into(),
            width: 4,
            load_error: None,
        }
    }
}

fn swap(text: &str, width: usize) -> Result<String, &'static str> {
    let mut bytes =
        hexaforge_editor::parse_bytes(text).map_err(|_| tr("Octets hexadécimaux attendus."))?;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(tr("Indiquez de 1 à 256 octets."));
    }
    let width = if width == 0 { bytes.len() } else { width };
    if !bytes.len().is_multiple_of(width) {
        return Err(tr("Le dernier groupe est incomplet."));
    }
    for block in bytes.chunks_exact_mut(width) {
        block.reverse();
    }
    Ok(hex_string(&bytes))
}

impl Bytes {
    fn load(&mut self, tab: &Tab) -> Result<(), &'static str> {
        let n = match tab.cursor.selection(tab.doc.len()) {
            Some(range) if range.end - range.start > MAX_BYTES as u64 => {
                return Err(tr("Sélection supérieure à 256 octets."));
            }
            Some(range) => (range.end - range.start) as usize,
            None if self.width == 0 => return Err(tr("Sélectionnez des octets dans le document.")),
            None => self.width,
        };
        let bytes = sample(tab, n).ok_or(tr("Lecture incomplète à cette position."))?;
        self.input = hex_string(&bytes);
        Ok(())
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Groupe"));
            for width in [2, 4, 8, 16] {
                ui.selectable_value(&mut self.width, width, format!("{} bits", width * 8));
            }
            ui.selectable_value(&mut self.width, 0, tr("Bloc entier"));
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(small(tr("HEXADÉCIMAL")));
            let label = if tab.cursor.selection(tab.doc.len()).is_some() {
                tr("Depuis la sélection")
            } else {
                tr("Depuis le curseur")
            };
            if ui.small_button(tr(label)).clicked() {
                self.load_error = self.load(tab).err();
            }
        });
        if ui
            .add(
                TextEdit::multiline(&mut self.input)
                    .font(TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
                    .char_limit(2048),
            )
            .changed()
        {
            self.load_error = None;
        }
        if let Some(message) = self.load_error {
            warning(ui, message);
        }
        ui.separator();
        match swap(&self.input, self.width) {
            Ok(output) => {
                ui.horizontal(|ui| {
                    ui.label(small(tr("RÉSULTAT")));
                    copy(ui, &output);
                    if ui.small_button(tr("Réutiliser")).clicked() {
                        self.input.clone_from(&output);
                        self.load_error = None;
                    }
                });
                ui.add(
                    Label::new(mono(output, colors().accent))
                        .wrap()
                        .selectable(true),
                );
            }
            Err(error) => warning(ui, error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverses_whole_words_only() {
        assert_eq!(swap("0x01, 02 aBcD", 2).unwrap(), "02 01 CD AB");
        assert_eq!(swap("0x0102AB", 0).unwrap(), "AB 02 01");
        assert!(swap("00 01 02", 2).is_err());
        assert!(swap("f", 0).is_err());
        assert!(swap("", 0).is_err());
        assert!(swap(&"00".repeat(MAX_BYTES + 1), 0).is_err());
        for width in [0, 2, 4, 8, 16] {
            let input = hex_string(&(0..=255).collect::<Vec<_>>());
            assert_eq!(swap(&swap(&input, width).unwrap(), width).unwrap(), input);
        }
    }
}
