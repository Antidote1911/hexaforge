use crate::interface::tr;
use crate::{addressing::Base, theme::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum Unit {
    #[default]
    Byte,
    Line,
    Sector,
    Word,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Ruler {
    pub visible: bool,
    unit: Unit,
    decimal: bool,
    one_based: bool,
    interval: usize,
    digits: usize,
    group: usize,
    divider: u64,
    pub boundaries: bool,
    pub sector: u64,
}
impl Default for Ruler {
    fn default() -> Self {
        Self {
            visible: true,
            unit: Unit::Byte,
            decimal: false,
            one_based: false,
            interval: 1,
            digits: 8,
            group: 0,
            divider: 0,
            boundaries: false,
            sector: 512,
        }
    }
}

impl Ruler {
    pub fn normalize(&mut self) {
        self.interval = self.interval.clamp(1, 64);
        self.digits = self.digits.clamp(1, 20);
        if !(2..=4).contains(&self.group) {
            self.group = 0;
        }
        self.sector = self.sector.clamp(1, 1 << 30);
        self.divider = self.divider.min(1_000_000);
    }
    pub fn title(self) -> &'static str {
        match self.unit {
            Unit::Byte => tr("ADRESSE"),
            Unit::Line => tr("LIGNE"),
            Unit::Sector => tr("SECTEUR + OCTET"),
            Unit::Word => tr("MOT 16"),
        }
    }
    fn number(self, n: u64, width: usize, lower: bool) -> String {
        if self.decimal {
            format!("{n:0width$}")
        } else if lower {
            format!("{n:0width$x}")
        } else {
            format!("{n:0width$X}")
        }
    }
    pub fn column(self, col: usize, lower: bool) -> Option<String> {
        col.is_multiple_of(self.interval)
            .then(|| self.number((col + usize::from(self.one_based)) as u64, 2, lower))
    }
    fn unit(self, base: Base, offset: u64, cols: u64) -> u64 {
        match self.unit {
            Unit::Byte => base.display(offset),
            Unit::Line => offset / cols,
            Unit::Sector => offset / self.sector,
            Unit::Word => offset / 2,
        }
    }
    pub fn digits(self, last: u64) -> usize {
        self.number(self.unit(Base(0), last, 1), self.digits, false)
            .len()
    }
    pub fn address(self, base: Base, offset: u64, cols: u64, digits: usize, lower: bool) -> String {
        let n = self.unit(base, offset, cols);
        let mut text = self.number(n, digits, lower);
        if self.group != 0 {
            let mut end = text.len();
            while end > self.group {
                end -= self.group;
                text.insert(end, ' ');
            }
        }
        if self.unit == Unit::Sector {
            let width = self.number(self.sector - 1, 1, false).len();
            text.push('+');
            text.push_str(&self.number(offset % self.sector, width, lower));
        }
        text
    }
    pub fn rule(self, offset: u64, cols: u64) -> Option<Stroke> {
        if offset == 0 {
            return None;
        }
        if self.boundaries && offset.is_multiple_of(self.sector) {
            Some(Stroke::new(1.5, colors().accent.gamma_multiply(0.75)))
        } else if self.divider != 0 && (offset / cols).is_multiple_of(self.divider) {
            Some(Stroke::new(1., colors().border))
        } else {
            None
        }
    }
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(316.);
        ui.checkbox(&mut self.visible, tr("Afficher la règle des colonnes"));
        ui.add_enabled_ui(self.visible, |ui| {
            ui.checkbox(
                &mut self.one_based,
                tr("Numéroter les colonnes à partir de 1"),
            );
            ui.horizontal(|ui| {
                ui.label(tr("Une graduation tous les"));
                ui.add(
                    DragValue::new(&mut self.interval)
                        .range(1..=64)
                        .suffix(tr(" o")),
                );
            });
        });
        ui.separator();
        ui.label(small(tr("Unité de la colonne d’adresses")));
        ui.horizontal(|ui| {
            for (unit, label) in [
                (Unit::Byte, tr("Octet")),
                (Unit::Line, tr("Ligne")),
                (Unit::Sector, tr("Secteur")),
                (Unit::Word, tr("Mot 16 bits")),
            ] {
                ui.selectable_value(&mut self.unit, unit, label);
            }
        });
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.decimal, false, tr("Hexadécimal"));
            ui.radio_value(&mut self.decimal, true, tr("Décimal"));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Chiffres minimum"));
            ui.add(DragValue::new(&mut self.digits).range(1..=20));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Groupes de chiffres"));
            for (n, title) in [(0, tr("Aucun")), (2, "2"), (3, "3"), (4, "4")] {
                ui.selectable_value(&mut self.group, n, title);
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr("Diviser toutes les"));
            ui.add(
                DragValue::new(&mut self.divider)
                    .range(0..=1_000_000)
                    .suffix(tr(" lignes")),
            );
            ui.label(small(tr("0 = sans")));
        });
        ui.checkbox(&mut self.boundaries, tr("Marquer les limites de secteurs"));
        ui.horizontal(|ui| {
            ui.label(tr("Secteur par défaut"));
            ui.add(
                DragValue::new(&mut self.sector)
                    .range(1..=1u64 << 30)
                    .suffix(tr(" o")),
            );
        });
        ui.label(small(tr(
            "La taille définie dans Aller à prévaut pour cet onglet.",
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_units_group_from_the_right_without_truncating() {
        let mut r = Ruler::default();
        assert_eq!(r.address(Base(10), 246, 16, 8, false), "00000100");
        r.group = 4;
        assert_eq!(
            r.address(Base(0), u64::MAX, 16, 8, true),
            "ffff ffff ffff ffff"
        );
        r.unit = Unit::Sector;
        assert_eq!(r.address(Base(0x8000), 1023, 16, 8, false), "0000 0001+1FF");
        r.decimal = true;
        r.sector = 100;
        assert_eq!(r.address(Base(0), 106, 16, 3, false), "001+06");
        r.unit = Unit::Line;
        assert_eq!(r.address(Base(0), 1023, 16, 3, false), "063");
        r.unit = Unit::Word;
        assert_eq!(r.address(Base(0), 1023, 16, 3, false), "511");
    }
    #[test]
    fn normalize_invalid_config_and_select_major_ticks() {
        let mut r: Ruler =
            serde_json::from_str(r#"{"sector":0,"digits":500,"interval":0,"group":1}"#).unwrap();
        r.normalize();
        assert_eq!((r.sector, r.digits, r.interval, r.group), (1, 20, 1, 0));
        r.interval = 4;
        r.one_based = true;
        assert_eq!(r.column(12, false).as_deref(), Some("0D"));
        assert_eq!(r.column(15, false), None);
    }
}
