use std::cmp::Ordering;

// Les décimaux sont normalisés sans passage par un flottant. Une unité
// ou un commentaire à la suite du préfixe numérique n'entre pas dans la clé.
#[derive(Eq, PartialEq, Debug)]
pub(super) struct Number {
    sign: i8,
    power: i64,
    digits: String,
}
impl Number {
    pub fn parse(text: &str) -> Option<Self> {
        let s = text.trim_start();
        let negative = s.starts_with('-');
        let mut chars = s.strip_prefix(['+', '-']).unwrap_or(s).chars().peekable();
        let mut digits = String::new();
        while let Some(c) = chars.next_if(char::is_ascii_digit) {
            digits.push(c)
        }
        let whole = digits.len() as i64;
        if chars.next_if_eq(&'.').is_some() {
            while let Some(c) = chars.next_if(char::is_ascii_digit) {
                digits.push(c)
            }
        }
        if digits.is_empty() {
            return None;
        }
        let mut exp = 0i64;
        if chars.next_if(|c| matches!(c, 'e' | 'E')).is_some() {
            let minus = chars.next_if(|c| matches!(c, '+' | '-')) == Some('-');
            while let Some(c) = chars.next_if(char::is_ascii_digit) {
                exp = exp.checked_mul(10)?.checked_add((c as u8 - b'0') as i64)?;
            }
            if minus {
                exp = -exp
            }
        }
        let significant = digits.trim_start_matches('0');
        if significant.is_empty() {
            return Some(Self {
                sign: 0,
                power: 0,
                digits: String::new(),
            });
        }
        let zeros = (digits.len() - significant.len()) as i64;
        Some(Self {
            sign: if negative { -1 } else { 1 },
            power: (whole - zeros - 1).checked_add(exp)?,
            digits: significant.trim_end_matches('0').into(),
        })
    }
    pub fn size(&self) -> usize {
        self.digits.capacity()
    }
    pub fn display(&self) -> String {
        if self.sign == 0 {
            return "0".into();
        }
        let sign = if self.sign < 0 { "-" } else { "" };
        let prefix = &self.digits[..self.digits.len().min(36)];
        if self.digits.len() <= 36 && (-5..36).contains(&self.power) {
            if self.power < 0 {
                return format!("{sign}0.{}{prefix}", "0".repeat((-1 - self.power) as usize));
            }
            let whole = self.power as usize + 1;
            return if whole >= prefix.len() {
                format!("{sign}{prefix}{}", "0".repeat(whole - prefix.len()))
            } else {
                format!("{sign}{}.{}", &prefix[..whole], &prefix[whole..])
            };
        }
        let tail = if self.digits.len() > 36 { "…" } else { "" };
        let point = if prefix.len() > 1 { "." } else { "" };
        format!(
            "{sign}{}{point}{}{tail}e{}",
            &prefix[..1],
            &prefix[1..],
            self.power
        )
    }
}
impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        self.sign.cmp(&other.sign).then_with(|| {
            let cmp = self
                .power
                .cmp(&other.power)
                .then_with(|| self.digits.cmp(&other.digits));
            if self.sign < 0 { cmp.reverse() } else { cmp }
        })
    }
}
