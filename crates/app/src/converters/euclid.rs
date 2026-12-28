use super::*;
use crate::interface::tr;
use hexaforge_editor::calculator;

#[derive(Debug)]
struct Factors {
    gcd: u64,
    lcm: Option<u64>,
    p: i128,
    q: i128,
}

fn integer(text: &str) -> Option<i128> {
    let n = calculator::evaluate(text, Default::default()).ok()?;
    (n.unsigned_abs() <= u128::from(u64::MAX)).then_some(n)
}

// Operands have at most 64 magnitude bits. Keep signs and all intermediate
// coefficients in i128. Only the LCM can exceed a 64-bit unsigned result.
fn solve(a: i128, b: i128) -> Factors {
    let (mut x, mut y) = (a.abs(), b.abs());
    let (mut p, mut next_p) = (a.signum(), 0);
    let (mut q, mut next_q) = (0, b.signum());
    while y != 0 {
        let factor = x / y;
        (x, y) = (y, x % y);
        (p, next_p) = (next_p, p - factor * next_p);
        (q, next_q) = (next_q, q - factor * next_q);
    }
    let gcd = x as u64;
    let lcm = (a.unsigned_abs() as u64)
        .checked_div(gcd)
        .unwrap_or(0)
        .checked_mul(b.unsigned_abs() as u64);
    Factors { gcd, lcm, p, q }
}

pub(super) struct Euclid {
    a: String,
    b: String,
}

impl Default for Euclid {
    fn default() -> Self {
        Self {
            a: "240".into(),
            b: "46".into(),
        }
    }
}
impl Euclid {
    pub fn edit(&mut self, ui: &mut Ui) {
        ui.label(small(tr(
            "Deux entiers · jusqu’à 64 bits de valeur et un signe",
        )));
        ui.horizontal_wrapped(|ui| {
            for (name, value) in [("A", &mut self.a), ("B", &mut self.b)] {
                ui.label(name);
                ui.add(
                    TextEdit::singleline(value)
                        .desired_width(185.)
                        .char_limit(128),
                );
            }
        });
        let (Some(a), Some(b)) = (integer(&self.a), integer(&self.b)) else {
            warning(
                ui,
                tr("Expression invalide ou valeur absolue supérieure à 64 bits."),
            );
            return;
        };
        ui.add_space(6.);
        ui.separator();
        let result = solve(a, b);
        Grid::new("euclid-results")
            .min_col_width(85.)
            .spacing([14., 6.])
            .show(ui, |ui| {
                for (label, result) in [
                    (tr("PGCD"), Some(result.gcd.to_string())),
                    (tr("PPCM"), result.lcm.map(|v| v.to_string())),
                    ("p", Some(result.p.to_string())),
                    ("q", Some(result.q.to_string())),
                ] {
                    ui.strong(label);
                    if let Some(value) = result {
                        ui.label(mono(&value, colors().value));
                        copy(ui, &value);
                    } else {
                        warning(ui, tr("Dépassement de 64 bits"));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(8.);
        ui.label(small(tr("IDENTITÉ DE BÉZOUT")));
        let identity = format!(
            "({a}) × ({}) + ({b}) × ({}) = {}",
            result.p, result.q, result.gcd
        );
        ui.label(mono(&identity, colors().accent));
        copy(ui, &identity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_inputs_and_zero_satisfy_both_identities() {
        for a in -90i128..=90 {
            for b in -90i128..=90 {
                let r = solve(a, b);
                assert_eq!(a * r.p + b * r.q, i128::from(r.gcd));
                if r.gcd != 0 {
                    assert_eq!(a % i128::from(r.gcd), 0);
                    assert_eq!(b % i128::from(r.gcd), 0);
                }
                assert_eq!(
                    i128::from(r.lcm.unwrap()) * i128::from(r.gcd),
                    (a * b).abs()
                );
            }
        }
        let r = solve(240, 46);
        assert_eq!((r.gcd, r.lcm, r.p, r.q), (2, Some(5520), -9, 47));
    }
    #[test]
    fn overflow_is_local_to_the_lcm_and_division_precedes_multiplication() {
        let m = i128::from(u64::MAX);
        assert_eq!(solve(m, m).lcm, Some(u64::MAX));
        let r = solve(-m, m - 1);
        assert_eq!((r.gcd, r.lcm), (1, None));
        assert_eq!(-m * r.p + (m - 1) * r.q, 1);
        assert_eq!(integer("-0xFFFFFFFFFFFFFFFF"), Some(-m));
        assert_eq!(integer("1 << 64"), None);
        assert_eq!(integer("0 / 0"), None);
    }
}
