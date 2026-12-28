//! No scripting or general-purpose format strings. Numeric expressions consist
//! of sums of products of named fields, constants and the displayed address.
use super::{Slots, Tables};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::sync::Arc;
type Result<T> = std::result::Result<T, String>;

#[derive(Debug)]
enum Atom {
    Address,
    Field(usize),
    Constant(u64),
}

fn slot(key: &str, widths: &Slots) -> Result<usize> {
    if let [b] = key.as_bytes()
        && b.is_ascii_alphabetic()
        && widths[*b as usize] != 0
    {
        return Ok(*b as usize);
    }
    Err(say!("champ « {key} » absent du masque" => "field “{key}” missing from the mask"))
}

#[derive(Debug)]
pub(super) struct Expression(Vec<Vec<Atom>>);

impl Expression {
    pub(super) fn parse(text: &str, widths: &Slots) -> Result<Self> {
        if text.len() > 128 {
            return Err(tr("expression trop longue").into());
        }
        let mut terms = Vec::new();
        for sum in text.split('+') {
            let mut factors = Vec::new();
            for value in sum.split('*').map(str::trim) {
                factors.push(if value == "offset" {
                    Atom::Address
                } else if value.len() == 1 && value.as_bytes()[0].is_ascii_alphabetic() {
                    Atom::Field(slot(value, widths)?)
                } else if let Ok(n) = crate::number(value) {
                    Atom::Constant(n)
                } else {
                    return Err(say!("expression « {text} » non prise en charge" => "unsupported expression “{text}”"));
                });
            }
            terms.push(factors);
        }
        Ok(Self(terms))
    }
    pub(super) fn eval(&self, address: u64, values: &[u64; 128]) -> Option<u64> {
        self.0.iter().try_fold(0u64, |sum, term| {
            let product = term.iter().try_fold(1u64, |acc, value| {
                acc.checked_mul(match value {
                    Atom::Address => address,
                    Atom::Constant(n) => *n,
                    Atom::Field(i) => values[*i],
                })
            })?;
            sum.checked_add(product)
        })
    }
}

#[derive(Debug)]
pub(super) enum Operand {
    Literal(String),
    Table(Arc<[String]>, usize),
    Number(Expression, u8, usize),
}

impl Operand {
    fn parse(source: &str, widths: &Slots, tables: &Tables) -> Result<Self> {
        if let Some((name, index)) = source.split_once('[') {
            let id = slot(
                index
                    .strip_suffix(']')
                    .ok_or(tr("crochet fermant attendu"))?,
                widths,
            )?;
            let rows = tables
                .get(name)
                .ok_or_else(|| say!("table « {name} » inconnue" => "unknown table “{name}”"))?;
            if (1u128 << widths[id]) > rows.len() as u128 {
                return Err(
                    say!("table « {name} » trop courte pour ce champ" => "table “{name}” is too short for this field"),
                );
            }
            return Ok(Self::Table(rows.clone(), id));
        }
        let (expr, style) = source.split_once(':').unwrap_or((source, "d"));
        let Some((&base, width)) = style.as_bytes().split_last() else {
            return Err(tr("format numérique absent").into());
        };
        if !matches!(base, b'd' | b'x' | b'X' | b'b' | b'o')
            || (!width.is_empty() && (width[0] != b'0' || !width.iter().all(u8::is_ascii_digit)))
        {
            return Err(
                say!("format « {style} » non pris en charge" => "unsupported format “{style}”"),
            );
        }
        let width = if width.is_empty() {
            0
        } else {
            style[..width.len()]
                .parse::<usize>()
                .ok()
                .filter(|&n| n <= 64)
                .ok_or(tr("largeur supérieure à 64"))?
        };
        Ok(Self::Number(Expression::parse(expr, widths)?, base, width))
    }

    pub(super) fn write(&self, out: &mut String, address: u64, values: &[u64; 128]) -> Result<()> {
        use std::fmt::Write;
        match self {
            Self::Literal(text) => out.push_str(text),
            Self::Table(rows, id) => out.push_str(&rows[values[*id] as usize]),
            Self::Number(expr, style, width) => {
                let value = expr
                    .eval(address, values)
                    .ok_or(tr("valeur hors des limites de 64 bits"))?;
                match style {
                    b'X' => write!(out, "{value:0width$X}"),
                    b'x' => write!(out, "{value:0width$x}"),
                    b'b' => write!(out, "{value:0width$b}"),
                    b'o' => write!(out, "{value:0width$o}"),
                    _ => write!(out, "{value:0width$}"),
                }
                .unwrap();
            }
        }
        Ok(())
    }
}

pub(super) fn parse(source: &str, widths: &Slots, tables: &Tables) -> Result<Vec<Operand>> {
    let mut result = Vec::new();
    let mut literal = String::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.next_if_eq(&c).is_some() => literal.push(c),
            '{' => {
                if !literal.is_empty() {
                    result.push(Operand::Literal(std::mem::take(&mut literal)));
                }
                let mut key = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => key.push(ch),
                        None => return Err(tr("accolade fermante attendue").into()),
                    }
                }
                result.push(Operand::parse(&key, widths, tables)?);
                if result.len() > 32 {
                    return Err(tr("trop de champs de format").into());
                }
            }
            '}' => return Err(tr("accolade fermante inattendue").into()),
            _ => literal.push(c),
        }
    }
    if !literal.is_empty() {
        result.push(Operand::Literal(literal));
    }
    Ok(result)
}
