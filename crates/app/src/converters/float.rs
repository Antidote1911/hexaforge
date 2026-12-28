use super::*;
use crate::interface::tr;
use half::f16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Format {
    Half,
    Single,
    Double,
}

impl Format {
    fn width(self) -> usize {
        match self {
            Self::Half => 2,
            Self::Single => 4,
            Self::Double => 8,
        }
    }
    fn exponent_bits(self) -> usize {
        match self {
            Self::Half => 5,
            Self::Single => 8,
            Self::Double => 11,
        }
    }
    fn sign(self) -> usize {
        8 * self.width() - 1
    }
    fn fraction_bits(self) -> usize {
        self.sign() - self.exponent_bits()
    }
    fn max_exponent(self) -> u64 {
        (1 << self.exponent_bits()) - 1
    }
    fn fraction_mask(self) -> u64 {
        (1 << self.fraction_bits()) - 1
    }
    fn split(self, bits: u64) -> Fields {
        Fields {
            negative: bits >> self.sign() != 0,
            exponent: (bits >> self.fraction_bits()) & self.max_exponent(),
            fraction: bits & self.fraction_mask(),
        }
    }
    fn value(self, bits: u64) -> f64 {
        match self {
            Self::Half => f16::from_bits(bits as u16).to_f64(),
            Self::Single => f32::from_bits(bits as u32) as f64,
            Self::Double => f64::from_bits(bits),
        }
    }
    fn encode(self, value: f64) -> u64 {
        match self {
            Self::Half => f16::from_f64(value).to_bits() as u64,
            Self::Single => (value as f32).to_bits() as u64,
            Self::Double => value.to_bits(),
        }
    }
    fn parse(self, text: &str) -> Option<u64> {
        let text = text.trim().replace(',', ".");
        // Parse Float32 directly to avoid double rounding near a midpoint.
        if self == Self::Single {
            Some(text.parse::<f32>().ok()?.to_bits() as u64)
        } else {
            Some(self.encode(text.parse().ok()?))
        }
    }
    fn raw(self, text: &str) -> Option<u64> {
        let text = text.trim();
        let digits = text
            .strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text);
        if digits.len() > self.width() * 2 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u64::from_str_radix(digits, 16).ok()
    }
    fn decimal(self, bits: u64) -> String {
        match self {
            Self::Single => format!("{:?}", f32::from_bits(bits as u32)),
            _ => format!("{:?}", self.value(bits)),
        }
    }
    fn hex(self, bits: u64) -> String {
        format!("{bits:0digits$X}", digits = self.width() * 2)
    }
}

fn from_bytes(bytes: &[u8], big: bool) -> u64 {
    let mut little = [0; 8];
    let word = &mut little[..bytes.len()];
    word.copy_from_slice(bytes);
    if big {
        word.reverse();
    }
    u64::from_le_bytes(little)
}

#[derive(Clone, Copy)]
struct Fields {
    negative: bool,
    exponent: u64,
    fraction: u64,
}

impl Fields {
    fn bits(self, f: Format) -> u64 {
        (u64::from(self.negative) << f.sign())
            | (self.exponent << f.fraction_bits())
            | self.fraction
    }

    fn class(self, f: Format) -> &'static str {
        match self.exponent {
            0 if self.fraction == 0 => tr("Zéro"),
            0 => tr("Sous-normal"),
            exp if exp != f.max_exponent() => tr("Normalisé"),
            _ if self.fraction == 0 => tr("Infini"),
            _ if self.fraction >> (f.fraction_bits() - 1) != 0 => tr("NaN silencieux"),
            _ => tr("NaN signalant"),
        }
    }

    fn formula(self, f: Format) -> String {
        if self.exponent == f.max_exponent() {
            return String::new();
        }
        let power = self.exponent.max(1) as i32 - (f.max_exponent() / 2) as i32;
        let sign = if self.negative { "−" } else { "+" };
        let leading = u8::from(self.exponent != 0);
        format!(
            "{sign}({leading} + {} / 2^{}) × 2^({power})",
            self.fraction,
            f.fraction_bits()
        )
    }
}

pub(super) struct Float {
    format: Format,
    bits: u64,
    decimal: String,
    hex: String,
    big: bool,
    detail: bool,
    error: Option<&'static str>,
}

impl Default for Float {
    fn default() -> Self {
        let mut state = Self {
            format: Format::Single,
            bits: 0,
            decimal: String::new(),
            hex: String::new(),
            big: false,
            detail: true,
            error: None,
        };
        state.set(1.5f32.to_bits().into());
        state
    }
}

impl Float {
    // The raw word is authoritative. Converting a NaN to text and back would
    // change its sign, quiet bit and payload.
    fn set(&mut self, bits: u64) {
        self.bits = bits;
        self.decimal = self.format.decimal(bits);
        self.hex = self.format.hex(bits);
        self.error = None;
    }
    fn inputs(&mut self, ui: &mut Ui) {
        let f = self.format;
        Grid::new("float-inputs").spacing([14., 6.]).show(ui, |ui| {
            ui.label(tr("Décimal"));
            if ui
                .add(
                    TextEdit::singleline(&mut self.decimal)
                        .min_size(vec2(258., 22.))
                        .font(TextStyle::Monospace)
                        .char_limit(64),
                )
                .changed()
            {
                if let Some(bits) = f.parse(&self.decimal) {
                    self.bits = bits;
                    self.hex = f.hex(bits);
                    self.error = None;
                } else {
                    self.error = Some("Valeur flottante incomplète ou invalide.");
                }
            }
            copy(ui, &self.decimal);
            ui.end_row();
            ui.label(tr("Hexadécimal"));
            if ui
                .add(
                    TextEdit::singleline(&mut self.hex)
                        .min_size(vec2(258., 22.))
                        .font(TextStyle::Monospace)
                        .char_limit(32),
                )
                .changed()
            {
                if let Some(bits) = f.raw(&self.hex) {
                    self.bits = bits;
                    self.decimal = f.decimal(bits);
                    self.error = None;
                } else {
                    self.error = Some("Valeur hexadécimale invalide pour cette largeur.");
                }
            }
            copy(ui, &self.hex);
            ui.end_row();
        });
    }

    fn fields(&mut self, ui: &mut Ui) {
        let f = self.format;
        let mut parts = f.split(self.bits);
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(tr(parts.class(f)), colors().accent));
            ui.label(mono(f.decimal(self.bits), colors().text));
        });
        if !self.detail {
            return;
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(
                &mut parts.negative,
                RichText::new(tr("Négatif")).color(colors().warning),
            );
            ui.label(RichText::new(tr("Exposant")).color(colors().accent));
            ui.add(DragValue::new(&mut parts.exponent).range(0..=f.max_exponent()));
            ui.label(tr("Mantisse"));
            ui.add(
                DragValue::new(&mut parts.fraction)
                    .range(0..=f.fraction_mask())
                    .hexadecimal(f.fraction_bits().div_ceil(4), false, true),
            );
        });
        let mut next = parts.bits(f);
        for row in (0..f.width() / 2).rev() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.;
                ui.label(small(format!("{:02} ", row * 16 + 15)));
                for offset in (0..16).rev() {
                    let bit = row * 16 + offset;
                    let color = if bit == f.sign() {
                        colors().warning
                    } else if bit >= f.fraction_bits() {
                        colors().accent
                    } else {
                        colors().text
                    };
                    let on = next & (1 << bit) != 0;
                    let digit = mono(if on { "1" } else { "0" }, color);
                    if ui
                        .add_sized([22., 22.], Button::new(digit).selected(on))
                        .on_hover_text(format!("Bit {bit}"))
                        .clicked()
                    {
                        next ^= 1 << bit;
                    }
                    if offset % 4 == 0 {
                        ui.add_space(5.);
                    }
                }
                ui.label(small(format!("{:02}", row * 16)));
            });
        }
        if next != self.bits {
            self.set(next);
        }
        if let formula = f.split(self.bits).formula(f)
            && !formula.is_empty()
        {
            ui.label(mono(formula, colors().text));
        }
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.set_min_height(346.);
        ui.horizontal(|ui| {
            for f in [Format::Half, Format::Single, Format::Double] {
                if ui
                    .selectable_label(f == self.format, format!("Float{}", f.width() * 8))
                    .clicked()
                    && f != self.format
                {
                    let value = self.format.value(self.bits);
                    self.format = f;
                    self.set(f.encode(value));
                }
            }
            ui.separator();
            ui.checkbox(&mut self.detail, tr("Détails"));
        });
        ui.separator();
        self.inputs(ui);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.big, false, "LE");
            ui.selectable_value(&mut self.big, true, "BE");
            if ui.button(tr("Lire dans le document")).clicked() {
                match sample(tab, self.format.width()) {
                    Some(bytes) => self.set(from_bytes(&bytes, self.big)),
                    None => self.error = Some("Lecture incomplète à cette position."),
                }
            }
            if ui.small_button(tr("Permuter")).clicked() {
                let bytes = self.bits.to_le_bytes();
                self.set(from_bytes(&bytes[..self.format.width()], true));
            }
        });
        if let Some(error) = self.error {
            ui.horizontal_wrapped(|ui| {
                warning(ui, error);
                if ui.small_button(tr("Rétablir")).clicked() {
                    self.set(self.bits);
                }
            });
        }
        self.fields(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Format::*;

    #[test]
    fn exact_patterns_even_for_negative_zero_and_nan_payloads() {
        for bits in 0..=65535 {
            assert_eq!(Half.split(bits).bits(Half), bits);
        }
        for f in [Half, Single, Double] {
            for bits in [0, 1, 1 << f.sign(), f.fraction_mask(), (1 << f.sign()) - 1] {
                assert_eq!(f.split(bits).bits(f), bits);
                assert_eq!(f.raw(&f.hex(bits)), Some(bits));
            }
            assert_eq!(f.parse("-0.0"), Some(1 << f.sign()));
            assert_eq!(f.split(0).class(f), "Zéro");
            assert_eq!(f.split(1).class(f), "Sous-normal");
            let inf = f.max_exponent() << f.fraction_bits();
            assert_eq!(f.split(inf).class(f), "Infini");
            assert_eq!(f.split(inf | 1).class(f), "NaN signalant");
            assert_eq!(f.split(inf | f.fraction_mask()).class(f), "NaN silencieux");
            assert_eq!(f.split(f.parse("1,5").unwrap()).class(f), "Normalisé");
            assert_eq!(f.parse(&f.decimal(inf)), Some(inf));
        }
    }

    #[test]
    fn widening_preserves_the_actual_binary_value() {
        let bits = Single.parse("1.1").unwrap();
        let wide = Double.encode(Single.value(bits));
        assert_eq!(wide, (1.1f32 as f64).to_bits());
        assert_ne!(wide, 1.1f64.to_bits());
        assert_eq!(Single.encode(Double.value(wide)), bits);
        for bits in 0..=65535 {
            let value = Half.value(bits);
            if !value.is_nan() {
                assert_eq!(Half.encode(value), bits);
            }
        }
    }
    #[test]
    fn exact_exponents_and_byte_order() {
        assert_eq!(
            Single.split(0x3fc00000).formula(Single),
            "+(1 + 4194304 / 2^23) × 2^(0)"
        );
        assert_eq!(
            Double.split(1).formula(Double),
            "+(0 + 1 / 2^52) × 2^(-1022)"
        );
        assert_eq!(from_bytes(&[0x3c, 0], true), Half.parse("1").unwrap());
        assert_eq!(
            from_bytes(&[0, 0, 0xc0, 0x3f], false),
            Single.parse("1.5").unwrap()
        );
        assert_eq!(Double.raw("0xFFFFFFFFFFFFFFFF"), Some(u64::MAX));
        assert_eq!(Half.raw("FFFFF"), None);
        assert_eq!(Single.raw("0x+1"), None);
    }
}
