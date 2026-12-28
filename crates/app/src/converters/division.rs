use super::*;
use crate::interface::tr;
use hexaforge_editor::number;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Division {
    divisor: u64,
    multiplier: u64,
    shift: u32,
}

fn maximum(bits: u32) -> u64 {
    u64::MAX >> (64 - bits)
}

impl Division {
    fn from_divisor(divisor: u64, shift: u32) -> Option<Self> {
        let multiplier = (1u128 << shift)
            .div_ceil(u128::from(divisor))
            .try_into()
            .ok()?;
        Some(Self {
            divisor,
            multiplier,
            shift,
        })
    }
    fn from_multiplier(multiplier: u64, shift: u32) -> Option<Self> {
        // The first input for which the shifted product is nonzero must be d.
        let divisor = (1u128 << shift)
            .div_ceil(u128::from(multiplier))
            .try_into()
            .ok()?;
        Some(Self {
            divisor,
            multiplier,
            shift,
        })
    }
    fn product(self, x: u64) -> u128 {
        (u128::from(x) * u128::from(self.multiplier)) >> self.shift
    }
    fn mismatch(self, max: u64) -> Option<u64> {
        let d = self.divisor;
        if d > max {
            return (self.product(max) != 0).then_some(max);
        }
        // Check the first multiple. Once d*m >= 2^shift, the excess over
        // floor(x/d) * 2^shift increases with both quotient and remainder.
        // Its maximum is at the last full block's end or at the range end.
        [d, max - max % d - 1, max]
            .into_iter()
            .find(|&x| self.product(x) != u128::from(x / d))
    }
    fn automatic(divisor: u64, max: u64) -> Option<Self> {
        (0..=127)
            .filter_map(|s| Self::from_divisor(divisor, s))
            .find(|v| v.mismatch(max).is_none())
    }
}

pub(super) struct Decoder {
    bits: u32,
    shift: u32,
    automatic: bool,
    inverse: bool,
    divisor: String,
    multiplier: String,
    input: String,
}

impl Default for Decoder {
    fn default() -> Self {
        Self {
            bits: 32,
            shift: 35,
            automatic: true,
            inverse: false,
            divisor: "10".into(),
            multiplier: "0xCCCCCCCD".into(),
            input: "12345".into(),
        }
    }
}
impl Decoder {
    fn solve(&self) -> Result<Division, &'static str> {
        let max = maximum(self.bits);
        if self.inverse {
            let m = number(&self.multiplier)
                .ok()
                .filter(|n| *n > 0)
                .ok_or(tr("Multiplicateur non nul de 64 bits attendu."))?;
            Division::from_multiplier(m, self.shift)
                .filter(|v| v.divisor <= max)
                .ok_or(tr("Le produit décalé reste nul sur toute la plage."))
        } else {
            let d = number(&self.divisor)
                .ok()
                .filter(|&n| n > 0 && n <= max)
                .ok_or(tr("Diviseur non nul attendu dans la largeur choisie."))?;
            if self.automatic {
                Division::automatic(d, max).ok_or(tr(
                    "Aucune multiplication simple exacte sur 64 bits pour cette largeur.",
                ))
            } else {
                Division::from_divisor(d, self.shift)
                    .ok_or(tr("Le multiplicateur dépasse 64 bits."))
            }
        }
    }

    pub fn edit(&mut self, ui: &mut Ui) {
        ui.label(small(tr("DIVISION ENTIÈRE NON SIGNÉE")));
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Largeur de X"));
            ui.add(DragValue::new(&mut self.bits).range(1..=64).suffix(" bits"));
            for bits in [8, 16, 32, 64] {
                ui.selectable_value(&mut self.bits, bits, bits.to_string());
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.inverse, false, tr("Depuis le diviseur"));
            ui.selectable_value(&mut self.inverse, true, tr("Depuis le multiplicateur"));
        });
        ui.horizontal_wrapped(|ui| {
            let (label, value) = if self.inverse {
                (tr("Multiplicateur"), &mut self.multiplier)
            } else {
                (tr("Diviseur"), &mut self.divisor)
            };
            ui.label(tr(label));
            ui.add(
                TextEdit::singleline(value)
                    .desired_width(192.)
                    .char_limit(64),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Décalage à droite"));
            ui.add_enabled(
                self.inverse || !self.automatic,
                DragValue::new(&mut self.shift)
                    .range(0..=127)
                    .suffix(" bits"),
            );
            if !self.inverse {
                ui.checkbox(&mut self.automatic, tr("Automatique"));
            }
        });
        ui.add_space(6.);
        let calc = match self.solve() {
            Ok(calc) => calc,
            Err(e) => {
                warning(ui, e);
                return;
            }
        };
        if self.inverse {
            self.divisor = calc.divisor.to_string();
        } else {
            self.shift = calc.shift;
            self.multiplier = format!("0x{:X}", calc.multiplier);
        }
        let max = maximum(self.bits);
        let expr = format!("(X × 0x{:X}) >> {}", calc.multiplier, calc.shift);
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(format!("X / {}", calc.divisor), colors().value));
            ui.separator();
            ui.label(mono(&expr, colors().accent));
            copy(ui, &expr);
        });
        if let Some(x) = calc.mismatch(max) {
            warning(ui, tr("Résultats différents sur la plage choisie."));
            ui.label(mono(
                format!("X = {x}    ·    {} ≠ {}", x / calc.divisor, calc.product(x)),
                colors().warning,
            ));
            if ui.button(tr("Tester ce contre-exemple")).clicked() {
                self.input = x.to_string();
            }
        } else {
            ui.label(mono(
                format!("{}   0 … {max}", tr("Exact sur")),
                colors().value,
            ));
        }
        ui.add_space(4.);
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.label("X");
            ui.add(
                TextEdit::singleline(&mut self.input)
                    .desired_width(195.)
                    .char_limit(64),
            );
            if ui.small_button("Max").clicked() {
                self.input = max.to_string();
            }
        });
        if let Ok(x) = number(&self.input)
            && x <= max
        {
            ui.label(mono(
                format!(
                    "{}   {}    ·    {}   {}",
                    tr("Division"),
                    x / calc.divisor,
                    tr("Produit décalé"),
                    calc.product(x)
                ),
                colors().text,
            ));
        } else {
            warning(ui, tr("X est hors de la plage choisie."));
        }
        ui.label(small(tr(
            "Produit complet sur 128 bits, sans troncature avant le décalage.",
        )));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exactness_matches_exhaustive_checks_for_small_inputs() {
        for bits in 1..=7 {
            let max = maximum(bits);
            for d in 1..=max {
                for shift in 0..=14 {
                    let v = Division::from_divisor(d, shift).unwrap();
                    let exact = (0..=max).all(|x| v.product(x) == u128::from(x / d));
                    assert_eq!(v.mismatch(max).is_none(), exact, "{bits} {v:?}");
                    if exact {
                        assert_eq!(Division::from_multiplier(v.multiplier, shift), Some(v));
                    }
                }
                let v = Division::automatic(d, max).unwrap();
                assert!((0..=max).all(|x| v.product(x) == u128::from(x / d)));
            }
            for m in 1..=max {
                for shift in 0..=14 {
                    let v = Division::from_multiplier(m, shift).unwrap();
                    let exact = (0..=max).all(|x| v.product(x) == u128::from(x / v.divisor));
                    assert_eq!(v.mismatch(max).is_none(), exact, "{bits} {v:?}");
                }
            }
        }
    }

    #[test]
    fn familiar_divisions_and_inexact_multipliers() {
        let v = Division::automatic(10, maximum(32)).unwrap();
        assert_eq!((v.multiplier, v.shift), (0xCCCC_CCCD, 35));
        assert_eq!(v.product(12345), 1234);
        let v = Division::from_divisor(10, 32).unwrap();
        let bad = v.mismatch(maximum(32)).unwrap();
        assert_ne!(v.product(bad), u128::from(bad / 10));
        assert_eq!(Division::automatic(1, u64::MAX).unwrap().shift, 0);
        assert!(Division::automatic(7, u64::MAX).is_none());
        assert_eq!(
            Division::automatic(10, u64::MAX).unwrap().product(u64::MAX),
            u128::from(u64::MAX / 10)
        );
        assert!(Division::from_multiplier(1, 127).is_none());
        assert!(Division::from_divisor(1, 127).is_none());
        assert_eq!(
            Division::automatic(u64::MAX, u64::MAX)
                .unwrap()
                .product(u64::MAX),
            1
        );
    }
    #[test]
    fn bad_inputs_do_not_turn_into_divisions_by_zero() {
        let mut d = Decoder {
            divisor: "0".into(),
            ..Default::default()
        };
        assert!(d.solve().is_err());
        d.inverse = true;
        d.multiplier = "0".into();
        assert!(d.solve().is_err());
        d.shift = 127;
        d.multiplier = "1".into();
        assert!(d.solve().is_err());
    }
}
