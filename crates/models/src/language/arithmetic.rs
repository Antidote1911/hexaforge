//! The interpreter and paused watches use identical overflow checks and lazy branches.
use super::{Error, Result, parse::Value};
use hexaforge_core::language::tr;

pub(super) fn binary(op: &str, a: i128, b: i128, line: usize) -> Result<i128> {
    let flag = |x: bool| Some(i128::from(x));
    let out = match op {
        "+" => a.checked_add(b),
        "-" => a.checked_sub(b),
        "*" => a.checked_mul(b),
        "/" | "%" if b == 0 => return Err(Error::data(line, tr("Division par zéro"))),
        "/" => a.checked_div(b),
        "%" => a.checked_rem(b),
        "<<" | ">>" if !(0..=63).contains(&b) => {
            return Err(Error::data(line, tr("Décalage hors limites")));
        }
        "<<" => a.checked_mul(1i128 << (b as u32)),
        ">>" => Some(a >> (b as u32)),
        "&" => Some(a & b),
        "|" => Some(a | b),
        "^" => Some(a ^ b),
        "==" => flag(a == b),
        "!=" => flag(a != b),
        ">=" => flag(a >= b),
        "<=" => flag(a <= b),
        ">" => flag(a > b),
        "<" => flag(a < b),
        "||" => flag(a != 0 || b != 0),
        "&&" => flag(a != 0 && b != 0),
        _ => return Err(Error::new(line, tr("Opérateur inconnu"))),
    };
    out.ok_or_else(|| Error::data(line, tr("Dépassement de capacité du calcul entier")))
}

pub(super) fn operation(
    expression: &Value,
    line: usize,
    mut evaluate: impl FnMut(&Value) -> Result<i128>,
) -> Result<i128> {
    match expression {
        Value::Unary(op, x) => {
            let x = evaluate(x)?;
            match op.as_str() {
                "-" => x
                    .checked_neg()
                    .ok_or_else(|| Error::data(line, tr("Négation hors limites"))),
                "~" => Ok(!x),
                "!" => Ok(i128::from(x == 0)),
                _ => Ok(x),
            }
        }
        Value::Binary(op, x, y) => {
            let a = evaluate(x)?;
            if op == "&&" && a == 0 {
                Ok(0)
            } else if op == "||" && a != 0 {
                Ok(1)
            } else {
                binary(op, a, evaluate(y)?, line)
            }
        }
        Value::Conditional(test, yes, no) => {
            let branch = if evaluate(test)? != 0 { yes } else { no };
            evaluate(branch)
        }
        _ => Err(Error::new(line, tr("Opération entière attendue"))),
    }
}
