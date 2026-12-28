//! Checked integer expressions for offsets, byte counts and base conversions.
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::io;
mod formula;
pub use formula::{Formula, Number};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub struct Variables {
    pub offset: u64,
    pub address: u64,
    pub length: u64,
    pub selection: u64,
    pub previous: Option<i128>,
}
pub fn evaluate(input: &str, variables: Variables) -> io::Result<i128> {
    if input.len() > 4096 {
        return Err(io::Error::other(tr("Expression trop longue")));
    }
    let mut parser = Parser {
        rest: input,
        variables,
    };
    let answer = parser.expr(1, 0)?;
    if !parser.rest.trim().is_empty() {
        return Err(io::Error::other(tr("Opérateur attendu")));
    }
    Ok(answer)
}
pub fn bits(value: i128, width: u32) -> io::Result<u64> {
    if !matches!(width, 8 | 16 | 32 | 64)
        || value < -(1i128 << (width - 1))
        || value >= (1i128 << width)
    {
        return Err(io::Error::other(say!(
            "La valeur ne tient pas sur {width} bits" => "The value does not fit in {width} bits"
        )));
    }
    Ok((value & ((1i128 << width) - 1)) as u64)
}
pub fn representations(value: i128, width: u32) -> io::Result<[String; 4]> {
    let raw = bits(value, width)?;
    Ok([
        value.to_string(),
        format!("0x{raw:0w$X}", w = (width / 4) as usize),
        format!("0o{raw:0w$o}", w = width.div_ceil(3) as usize),
        format!("0b{raw:0w$b}", w = width as usize),
    ])
}
fn overflow() -> io::Error {
    io::Error::other(tr("Dépassement numérique"))
}
fn integer(op: &str, a: i128, b: i128) -> io::Result<i128> {
    match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" | "%" if b == 0 => return Err(io::Error::other(tr("Division par zéro"))),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        "&" => Some(a & b),
        "|" => Some(a | b),
        "^" => Some(a ^ b),
        "<<" | ">>" => {
            let shift = u32::try_from(b)
                .ok()
                .filter(|v| *v < 128)
                .ok_or_else(|| io::Error::other(tr("Décalage attendu entre 0 et 127")))?;
            if op == "<<" {
                a.checked_shl(shift).filter(|v| *v >> shift == a)
            } else {
                a.checked_shr(shift)
            }
        }
        _ => unreachable!(),
    }
    .ok_or_else(overflow)
}
struct Parser<'a> {
    rest: &'a str,
    variables: Variables,
}
impl<'a> Parser<'a> {
    fn take(&mut self, pattern: &str) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(s) = self.rest.strip_prefix(pattern) {
            self.rest = s;
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> &'a str {
        self.rest = self.rest.trim_start();
        let n = self
            .rest
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count();
        let (word, rest) = self.rest.split_at(n);
        self.rest = rest;
        word
    }
    fn expr(&mut self, min: u8, depth: usize) -> io::Result<i128> {
        if depth >= 64 {
            return Err(io::Error::other(tr("Expression trop imbriquée")));
        }
        let mut a = if self.take("(") {
            let v = self.expr(1, depth + 1)?;
            if !self.take(")") {
                return Err(io::Error::other(tr("Parenthèse fermante attendue")));
            }
            v
        } else if self.take("-") {
            self.expr(7, depth + 1)?
                .checked_neg()
                .ok_or_else(overflow)?
        } else if self.take("+") {
            self.expr(7, depth + 1)?
        } else if self.take("~") {
            !self.expr(7, depth + 1)?
        } else {
            self.atom()?
        };
        loop {
            self.rest = self.rest.trim_start();
            let Some((op, priority)) = [
                ("|", 1),
                ("^", 2),
                ("&", 3),
                ("<<", 4),
                (">>", 4),
                ("+", 5),
                ("-", 5),
                ("*", 6),
                ("/", 6),
                ("%", 6),
            ]
            .into_iter()
            .find(|(op, priority)| *priority >= min && self.rest.starts_with(op)) else {
                break;
            };
            self.rest = &self.rest[op.len()..];
            let b = self.expr(priority + 1, depth + 1)?;
            a = integer(op, a, b)?;
        }
        Ok(a)
    }
    fn atom(&mut self) -> io::Result<i128> {
        let token = self.word().to_ascii_lowercase();
        let vars = self.variables;
        match token.as_str() {
            "offset" => return Ok(vars.offset.into()),
            "adresse" | "address" => return Ok(vars.address.into()),
            "taille" | "size" => return Ok(vars.length.into()),
            "selection" | "sel" => return Ok(vars.selection.into()),
            "ans" => {
                return vars
                    .previous
                    .ok_or_else(|| io::Error::other(tr("Aucun résultat précédent")));
            }
            "" => return Err(io::Error::other(tr("Nombre ou variable attendu"))),
            _ => {}
        }
        let mut v = crate::number(&token).map(i128::from).or_else(|_| {
            token
                .parse::<i128>()
                .map_err(|_| io::Error::other(say!("Nombre ou variable inconnu « {token} »" => "Unknown number or variable “{token}”")))
        })?;
        let mut scale = 1;
        if self.take(".") || self.take(",") {
            let decimal = self.word();
            if !token.bytes().all(|c| c.is_ascii_digit())
                || decimal.is_empty()
                || decimal.len() > 15
                || !decimal.bytes().all(|c| c.is_ascii_digit())
            {
                return Err(io::Error::other(tr("Fraction décimale invalide")));
            }
            scale = 10i128.pow(decimal.len() as u32);
            v = v
                .checked_mul(scale)
                .and_then(|v| v.checked_add(decimal.parse().ok()?))
                .ok_or_else(overflow)?;
        }
        let unit = self.word().to_ascii_lowercase();
        let factor = match unit.as_str() {
            "" | "o" | "b" => 1,
            "kio" | "kib" => 1 << 10,
            "mio" | "mib" => 1 << 20,
            "gio" | "gib" => 1 << 30,
            "tio" | "tib" => 1i128 << 40,
            "ko" | "kb" => 1000,
            "mo" | "mb" => 1_000_000,
            "go" | "gb" => 1_000_000_000,
            "to" | "tb" => 1_000_000_000_000,
            _ => return Err(io::Error::other(tr("Unité de taille inconnue"))),
        };
        v = v.checked_mul(factor).ok_or_else(overflow)?;
        if v % scale != 0 {
            return Err(io::Error::other(tr(
                "La valeur doit représenter un nombre entier d’octets",
            )));
        }
        Ok(v / scale)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arithmetic_bitwise_units_and_variables() {
        let vars = Variables {
            offset: 17,
            address: 0x1011,
            length: 60,
            selection: 4,
            previous: Some(-2),
        };
        for (expr, value) in [
            ("0x10 + 3 * 4", 28),
            ("16 << 2+1", 128),
            ("~0 & 0xFF", 255),
            ("101b + 10o + 0d4", 17),
            ("1,5 Mio - 512 Kio", 1 << 20),
            ("0.001 ko", 1),
            ("(adresse - offset) / sel + ans", 1022),
            ("taille % 7", 4),
            ("10-3-1", 6),
        ] {
            assert_eq!(evaluate(expr, vars).unwrap(), value, "{expr}");
        }
        for expr in [
            "1/0",
            "(1+2",
            "32>>-1",
            "1 << 128",
            "0,1 Kio",
            "1.5",
            "taille 2",
            "0xff |",
            "1 << 127",
            "0xFFFFFFFFFFFFFFFF*0xFFFFFFFFFFFFFFFF",
        ] {
            assert!(evaluate(expr, vars).is_err(), "{expr}");
        }
        assert!(evaluate(&"-".repeat(1024), vars).is_err());
    }
    #[test]
    fn exact_width_conversions_do_not_silently_truncate() {
        assert_eq!(
            representations(-128, 8).unwrap(),
            ["-128", "0x80", "0o200", "0b10000000"]
        );
        assert!(bits(-129, 8).is_err());
        assert!(bits(256, 8).is_err());
        assert_eq!(bits(u64::MAX as i128, 64).unwrap(), u64::MAX);
    }
}
