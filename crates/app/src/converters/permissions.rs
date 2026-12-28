use super::*;
use crate::interface::tr;

const SPECIAL: [char; 3] = ['s', 's', 't'];

fn symbolic(value: u16) -> String {
    let mut result = String::with_capacity(9);
    for (i, special) in SPECIAL.into_iter().enumerate() {
        let bits = value >> (6 - 3 * i);
        result.push(if bits & 4 != 0 { 'r' } else { '-' });
        result.push(if bits & 2 != 0 { 'w' } else { '-' });
        result.push(match (value & (0o4000 >> i) != 0, bits & 1 != 0) {
            (false, false) => '-',
            (false, true) => 'x',
            (true, false) => special.to_ascii_uppercase(),
            (true, true) => special,
        });
    }
    result
}

fn parse_symbolic(text: &str) -> Option<u16> {
    let text = text.trim();
    if text.len() != 9 || !text.is_ascii() {
        return None;
    }
    let mut value = 0;
    for (i, ch) in text.chars().enumerate() {
        let special = SPECIAL[i / 3];
        match (i % 3, ch) {
            (_, '-') => continue,
            (0, 'r') | (1, 'w') | (2, 'x') => {}
            (2, ch) if ch.to_ascii_lowercase() == special => {
                value |= 0o4000 >> (i / 3);
                if ch.is_ascii_uppercase() {
                    continue;
                }
            }
            _ => return None,
        }
        value |= 0o400 >> i;
    }
    Some(value)
}

fn parse_octal(text: &str) -> Option<u16> {
    let text = text.trim();
    let digits = text.strip_prefix("0o").unwrap_or(text);
    if !(3..=4).contains(&digits.len()) || !digits.bytes().all(|b| matches!(b, b'0'..=b'7')) {
        return None;
    }
    u16::from_str_radix(digits, 8).ok()
}

pub(super) struct Mode {
    value: u16,
    octal: String,
    symbolic: String,
    error: Option<&'static str>,
}

impl Default for Mode {
    fn default() -> Self {
        Self::new(0o644)
    }
}

impl Mode {
    fn new(value: u16) -> Self {
        Self {
            value,
            octal: format!("{value:04o}"),
            symbolic: symbolic(value),
            error: None,
        }
    }

    fn set_octal(&mut self) {
        if let Some(value) = parse_octal(&self.octal) {
            self.value = value;
            self.symbolic = symbolic(value);
            self.error = None;
        } else {
            self.error = Some("Saisissez trois ou quatre chiffres de 0 à 7.");
        }
    }

    fn set_symbolic(&mut self) {
        if let Some(value) = parse_symbolic(&self.symbolic) {
            self.value = value;
            self.octal = format!("{value:04o}");
            self.error = None;
        } else {
            self.error = Some("Neuf caractères attendus, par exemple rwxr-xr-x.");
        }
    }

    pub(super) fn edit(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(tr("Octal"));
            if ui
                .add(
                    TextEdit::singleline(&mut self.octal)
                        .font(TextStyle::Monospace)
                        .desired_width(68.)
                        .char_limit(16),
                )
                .changed()
            {
                self.set_octal();
            }
            copy(ui, &self.octal);
            ui.add_space(12.);
            if ui
                .add(
                    TextEdit::singleline(&mut self.symbolic)
                        .font(TextStyle::Monospace)
                        .desired_width(116.)
                        .char_limit(24),
                )
                .changed()
            {
                self.set_symbolic();
            }
            copy(ui, &self.symbolic);
        });
        if let Some(error) = self.error {
            ui.horizontal_wrapped(|ui| {
                warning(ui, error);
                if ui.small_button(tr("Rétablir")).clicked() {
                    *self = Self::new(self.value);
                }
            });
        }
        ui.separator();
        let mut next = self.value;
        Grid::new("unix-permissions")
            .min_col_width(46.)
            .spacing([14., 9.])
            .striped(false)
            .show(ui, |ui| {
                for label in [
                    "",
                    tr("Lecture"),
                    tr("Écriture"),
                    tr("Exécution"),
                    tr("Spécial"),
                ] {
                    ui.label(small(tr(label)));
                }
                ui.end_row();
                for (i, who) in [tr("Propriétaire"), tr("Groupe"), tr("Autres")]
                    .into_iter()
                    .enumerate()
                {
                    ui.label(tr(who));
                    for (j, label) in ["r", "w", "x", ["setuid", "setgid", "sticky"][i]]
                        .into_iter()
                        .enumerate()
                    {
                        let mask = if j == 3 {
                            0o4000 >> i
                        } else {
                            0o400 >> (i * 3 + j)
                        };
                        let mut checked = next & mask != 0;
                        if ui
                            .checkbox(&mut checked, label)
                            .on_hover_text(format!("{mask:04o}"))
                            .changed()
                        {
                            next ^= mask;
                        }
                    }
                    ui.end_row();
                }
            });
        ui.separator();
        let mut preset = false;
        ui.horizontal(|ui| {
            ui.label(mono(
                format!(
                    "{:03b}  {:03b}  {:03b}  {:03b}",
                    next >> 9,
                    (next >> 6) & 7,
                    (next >> 3) & 7,
                    next & 7
                ),
                colors().accent,
            ));
            for value in [0o600, 0o644, 0o755, 0o1777] {
                if ui
                    .selectable_label(value == next, format!("{value:04o}"))
                    .clicked()
                {
                    next = value;
                    preset = true;
                }
            }
        });
        if next != self.value || preset {
            *self = Self::new(next);
        }
        ui.label(small(tr(
            "S et T indiquent un bit spécial sans le droit d’exécution.",
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_twelve_bits_round_trip() {
        for value in 0..=0o7777 {
            assert_eq!(parse_symbolic(&symbolic(value)), Some(value));
            assert_eq!(parse_octal(&format!("{value:04o}")), Some(value));
        }
        assert_eq!(symbolic(0o7754), "rwsr-sr-T");
        assert_eq!(symbolic(0o7645), "rwSr-Sr-t");
        assert_eq!(parse_octal("0o755"), Some(0o755));
        assert_eq!(parse_octal("000"), Some(0));
    }
    #[test]
    fn invalid_edits_do_not_replace_the_last_mode() {
        let mut mode = Mode::default();
        for text in ["7555x", "0999", "+75", "00", "10000"] {
            mode.octal = text.into();
            mode.set_octal();
            assert!(mode.error.is_some());
            assert_eq!(mode.value, 0o644);
        }
        for text in ["rwxrwtrwx", "t--------", "rwxrw-rws", "é-------"] {
            assert_eq!(parse_symbolic(text), None);
        }
        mode.symbolic = "rwSr-s--T".into();
        mode.set_symbolic();
        assert_eq!(mode.octal, "7650");
        assert!(mode.error.is_none());
    }
}
