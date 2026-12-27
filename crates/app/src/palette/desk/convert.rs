use super::*;
use hexaforge_core::{Snapshot, charset::Page as CodePage};
use hexaforge_editor::text::{Decoder, Encoding};
use std::io::{Error, Result};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Kind {
    #[default]
    Float,
    Double,
    Ascii,
    Ebcdic,
    Utf8,
    Utf16,
    Utf32,
}
use Kind::*;
impl Kind {
    fn encoding(self, big: bool) -> Option<Encoding> {
        Some(match (self, big) {
            (Ascii, _) => Encoding::Ascii,
            (Ebcdic, _) => Encoding::Legacy(CodePage::Ebcdic),
            (Utf8, _) => Encoding::Utf8,
            (Utf16, true) => Encoding::Utf16Be,
            (Utf16, false) => Encoding::Utf16Le,
            (Utf32, true) => Encoding::Utf32Be,
            (Utf32, false) => Encoding::Utf32Le,
            _ => return None,
        })
    }
    fn bytes(self, big: bool, s: &str) -> Result<Vec<u8>> {
        if let Some(enc) = self.encoding(big) {
            return enc.bytes(s);
        }
        let s = s.trim().replace(',', ".");
        let bad = || Error::other(tr("Nombre flottant attendu."));
        let mut bytes = match self {
            Float => s.parse::<f32>().map_err(|_| bad())?.to_le_bytes().to_vec(),
            Double => s.parse::<f64>().map_err(|_| bad())?.to_le_bytes().to_vec(),
            _ => unreachable!(),
        };
        if big {
            bytes.reverse();
        }
        Ok(bytes)
    }
    fn text(self, big: bool, data: &[u8]) -> Result<String> {
        if let Some(enc) = self.encoding(big) {
            let snapshot = Snapshot::bytes(data.to_vec());
            let mut reader = Decoder::new(&snapshot, 0..snapshot.len(), enc)?;
            let mut text = String::new();
            while let Some(c) = reader.character()? {
                text.push(c);
            }
            return Ok(text);
        }
        let mut bytes = data.to_vec();
        if big {
            bytes.reverse();
        }
        let n = if self == Float { 4 } else { 8 };
        if bytes.len() != n {
            return Err(Error::other(format!("{n} {}", tr("octets attendus"))));
        }
        Ok(if self == Float {
            f32::from_le_bytes(bytes.try_into().unwrap()).to_string()
        } else {
            f64::from_le_bytes(bytes.try_into().unwrap()).to_string()
        })
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Source {
    #[default]
    Value,
    Hex,
    Decimal,
    Octal,
    Binary,
}
impl Source {
    const ALL: [Self; 5] = [
        Self::Value,
        Self::Hex,
        Self::Decimal,
        Self::Octal,
        Self::Binary,
    ];
    fn label(self) -> &'static str {
        tr(match self {
            Self::Value => "Valeur",
            Self::Hex => "Hexadécimal",
            Self::Decimal => "Décimal",
            Self::Octal => "Octal",
            Self::Binary => "Binaire",
        })
    }
    fn parse(self, s: &str) -> Result<Vec<u8>> {
        use crate::transfer::format::Format;
        match self {
            Self::Hex => Format::Hex.decode(s),
            Self::Decimal => Format::Decimal.decode(s),
            Self::Binary => Format::Binary.decode(s),
            Self::Octal => s
                .split_whitespace()
                .map(|t| {
                    u8::from_str_radix(t, 8)
                        .map_err(|_| Error::other(tr("Octets en base 8 attendus.")))
                })
                .collect(),
            Self::Value => unreachable!(),
        }
    }
    fn format(self, data: &[u8]) -> String {
        data.iter()
            .map(|b| match self {
                Self::Hex => format!("{b:02X}"),
                Self::Decimal => b.to_string(),
                Self::Octal => format!("{b:03o}"),
                Self::Binary => format!("{b:08b}"),
                Self::Value => unreachable!(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}
pub(super) struct Panel {
    kind: Kind,
    big: bool,
    source: Source,
    entry: String,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            kind: Float,
            big: false,
            source: Source::Value,
            entry: "1.5".into(),
        }
    }
}
impl Panel {
    fn bytes(&self) -> Result<Vec<u8>> {
        let data = if self.source == Source::Value {
            self.kind.bytes(self.big, &self.entry)?
        } else {
            self.source.parse(&self.entry)?
        };
        if data.len() > 256 {
            return Err(Error::other(tr("Conversion limitée à 256 octets.")));
        }
        Ok(data)
    }
    fn output(&self, source: Source, data: &[u8]) -> Result<String> {
        if source == Source::Value {
            self.kind.text(self.big, data)
        } else {
            Ok(source.format(data))
        }
    }
    pub(super) fn ui(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in [
                (Float, "Float 32"),
                (Double, "Float 64"),
                (Ascii, "ASCII"),
                (Ebcdic, "EBCDIC 037"),
                (Utf8, "UTF-8"),
                (Utf16, "UTF-16"),
                (Utf32, "UTF-32"),
            ] {
                ui.selectable_value(&mut self.kind, kind, name);
            }
        });
        ui.horizontal(|ui| {
            ui.label(small(tr("Saisie")));
            let mut next = self.source;
            ComboBox::from_id_salt("base-source")
                .selected_text(self.source.label())
                .show_ui(ui, |ui| {
                    for source in Source::ALL {
                        ui.selectable_value(&mut next, source, source.label());
                    }
                });
            if next != self.source {
                self.entry = self
                    .bytes()
                    .and_then(|b| self.output(next, &b))
                    .unwrap_or_default();
                self.source = next;
            }
            ui.add_enabled_ui(matches!(self.kind, Float | Double | Utf16 | Utf32), |ui| {
                ui.selectable_value(&mut self.big, false, tr("Petit-boutiste (LE)"));
                ui.selectable_value(&mut self.big, true, tr("Grand-boutiste (BE)"));
            });
            if ui.button(tr("Effacer")).clicked() {
                self.entry.clear();
            }
        });
        ui.add(
            TextEdit::multiline(&mut self.entry)
                .desired_rows(2)
                .font(TextStyle::Monospace)
                .desired_width(f32::INFINITY)
                .char_limit(2304),
        );
        ui.separator();
        let data = match self.bytes() {
            Ok(v) => v,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return;
            }
        };
        for source in Source::ALL {
            if source == self.source {
                continue;
            }
            let result = self.output(source, &data);
            ui.horizontal(|ui| {
                ui.add_sized([108., 25.], Label::new(source.label()));
                match result {
                    Ok(text) => {
                        if ui.small_button(tr("Copier")).clicked() {
                            ui.ctx().copy_text(text.clone());
                        }
                        if ui.small_button(tr("Réutiliser")).clicked() {
                            self.source = source;
                            self.entry = text.clone();
                        }
                        ui.add(Label::new(mono(&text, colors().value)).truncate())
                            .on_hover_text(&text);
                    }
                    Err(e) => {
                        ui.colored_label(colors().warning, e.to_string());
                    }
                }
            });
        }
        ui.label(small(format!("{} / 256 {}", data.len(), tr("octets"))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn float_and_text_inputs_round_trip_in_both_orders() {
        for big in [true, false] {
            for (kind, s) in [
                (Float, "-1.5"),
                (Double, "1.25"),
                (Ascii, "Az"),
                (Ebcdic, "Az"),
                (Utf8, "é🙂"),
                (Utf16, "é🙂"),
                (Utf32, "é🙂"),
            ] {
                let bytes = kind.bytes(big, s).unwrap();
                assert_eq!(kind.text(big, &bytes).unwrap(), s);
                for base in &Source::ALL[1..] {
                    assert_eq!(base.parse(&base.format(&bytes)).unwrap(), bytes);
                }
            }
        }
        assert_eq!(Float.bytes(true, "1,5").unwrap(), [0x3f, 0xc0, 0, 0]);
        assert_eq!(Ebcdic.bytes(true, "A").unwrap(), [0xc1]);
        assert_eq!(Utf16.bytes(false, "é").unwrap(), [233, 0]);
        assert_eq!(Utf32.bytes(true, "é").unwrap(), [0, 0, 0, 233]);
        assert!(Ascii.bytes(false, "é").is_err());
        assert!(Utf16.text(true, &[0xD8, 0]).is_err());
        assert!(Double.text(true, &[0; 7]).is_err());
        assert!(Source::Octal.parse("400").is_err());
    }
}
