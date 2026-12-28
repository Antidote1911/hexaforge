use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, theme::*};
use eframe::egui::*;
use hexaforge_editor::{address, number};
use std::io;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Base(pub u64);
impl Base {
    pub fn display(self, offset: u64) -> u64 {
        self.0.wrapping_add(offset)
    }
    pub fn parse(self, text: &str, cursor: u64, len: u64) -> io::Result<u64> {
        let s = text.trim();
        if s.starts_with(['+', '-', '<']) {
            return address(s, cursor, len);
        }
        let offset = if let Some(raw) = s.strip_prefix('@') {
            number(raw)?
        } else {
            number(s)?.wrapping_sub(self.0)
        };
        if offset <= len {
            Ok(offset)
        } else {
            Err(io::Error::other(tr("Adresse hors du document")))
        }
    }
    pub fn max(self, len: u64) -> u64 {
        self.0.saturating_add(len)
    }
}

pub struct Form {
    reference: u64,
    at_cursor: bool,
    value: String,
}
impl Form {
    pub fn new(t: &Tab) -> Self {
        Self {
            reference: t.cursor.selected_or_byte(t.doc.len()).start,
            at_cursor: false,
            value: format!("0x{:X}", t.base.0),
        }
    }
    pub fn base(&self) -> io::Result<Base> {
        Ok(Base(number(&self.value)?.wrapping_sub(if self.at_cursor {
            self.reference
        } else {
            0
        })))
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) {
        ui.set_width(460.);
        ui.heading(tr("Adresses affichées"));
        ui.label(small(tr(
            "Ce réglage s’applique à cet onglet. Le fichier reste inchangé.",
        )));
        ui.add_space(6.);
        let old = self.at_cursor;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.at_cursor, false, tr("Adresse de base"));
            ui.selectable_value(
                &mut self.at_cursor,
                true,
                say!("Octet à l’offset 0x{:X}" => "Byte at offset 0x{:X}", self.reference),
            );
        });
        if old != self.at_cursor {
            let offset = if self.at_cursor { self.reference } else { 0 };
            self.value = format!("0x{:X}", t.base.display(offset));
        }
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.value)
                    .font(TextStyle::Monospace)
                    .desired_width(218.),
            );
            if ui.button(tr("Réinitialiser")).clicked() {
                self.at_cursor = false;
                self.value = "0x0".into();
            }
        });
        if let Ok(base) = self.base() {
            let end = t.doc.len().saturating_sub(1);
            ui.label(mono(
                format!("0x{:08X} → 0x{:08X}", base.0, base.display(end)),
                colors().accent,
            ));
            if base.0.checked_add(t.doc.len()).is_none() {
                ui.label(small(tr(
                    "L’adressage sur 64 bits reprend à zéro après 0xFFFFFFFFFFFFFFFF.",
                )));
            }
        }
        ui.label(small(tr(
            "Dans « Aller à », le préfixe @ désigne un offset du fichier.",
        )));
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_address_at_an_arbitrary_byte_roundtrips_with_wraparound() -> io::Result<()> {
        let form = Form {
            reference: 0x100,
            at_cursor: true,
            value: "0x10".into(),
        };
        let base = form.base()?;
        assert_eq!(base.display(0x100), 16);
        assert_eq!(base.parse("0x10", 0, 256)?, 256);
        assert_eq!(base.parse("@0x10", 0, 256)?, 16);
        assert_eq!(base.parse("<16", 0, 256)?, 240);
        assert_eq!(base.parse("-16", 256, 256)?, 240);
        assert_eq!(base.parse("+16", 0, 256)?, 16);
        assert!(base.parse("0x11", 0, 256).is_err());
        assert_eq!(base.parse(&format!("0x{:X}", base.display(0)), 0, 256)?, 0);
        Ok(())
    }
}
