use super::*;
use hexaforge_core::language::tr;
use hexaforge_editor::inspector::Number;

/// Preserve exact integer operations (including division) until a real operand
/// is actually encountered. Never evaluate an expression twice to infer a type.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(in super::super) enum Numeric {
    Int(i128),
    Wide(u128),
    Real(f64),
}
use Numeric::{Int, Real, Wide};

impl From<Numeric> for EnvValue {
    fn from(value: Numeric) -> Self {
        match value {
            Int(v) => Self::Integer(v),
            Wide(v) => Self::Unsigned(v),
            Real(v) => Self::Float(v),
        }
    }
}

pub(in super::super) fn decoded_real(
    kind: Kind,
    bytes: &[u8],
    big: bool,
    line: usize,
) -> Result<f64> {
    match kind.number(bytes, big) {
        Some(Number::Single(n)) => Ok(n.into()),
        Some(Number::Double(n)) => Ok(n),
        _ => Err(Error::new(line, tr("Lecture de nombre réel invalide"))),
    }
}

impl Numeric {
    pub(super) fn unsigned(v: u128) -> Self {
        i128::try_from(v).map_or(Wide(v), Int)
    }
    pub(super) fn real(v: f64, line: usize) -> Result<Self> {
        if v.is_finite() {
            Ok(Real(v))
        } else {
            Err(Error::data(
                line,
                tr("Nombre réel hors domaine ou non fini"),
            ))
        }
    }
    pub(in super::super) fn float(self) -> f64 {
        match self {
            Int(v) => v as f64,
            Wide(v) => v as f64,
            Real(v) => v,
        }
    }
    pub(super) fn integer(self, line: usize) -> Result<i128> {
        match self {
            Int(v) => Ok(v),
            Wide(_) => Err(Error::new(
                line,
                tr("Valeur u128 hors de la plage de calcul i128"),
            )),
            Real(_) => Err(Error::new(
                line,
                tr("Entier attendu, utilisez une conversion explicite du réel"),
            )),
        }
    }
    pub(super) fn truth(self) -> bool {
        match self {
            Int(v) => v != 0,
            Wide(v) => v != 0,
            Real(v) => v != 0.0,
        }
    }
    pub(super) fn record(self, target: &mut crate::language::LocalValue) {
        match self {
            Int(v) => {
                target.value = v;
                target.text = None;
            }
            Real(v) => {
                target.value = 0;
                target.text = Some(v.to_string());
            }
            Wide(v) => {
                target.value = v as i128;
                target.text = Some(v.to_string());
            }
        }
    }
    fn binary(self, op: &str, rhs: Self, line: usize) -> Result<Self> {
        if let (Int(a), Int(b)) = (self, rhs) {
            return binary(op, a, b, line).map(Int);
        }
        if !matches!(self, Real(_)) && !matches!(rhs, Real(_)) {
            let bits = |n| match n {
                Int(v) => v as u128,
                Wide(v) => v,
                Real(_) => unreachable!(),
            };
            let (a, b) = (bits(self), bits(rhs));
            let value = match op {
                "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                    return binary(op, a.cmp(&b) as i128, 0, line).map(Int);
                }
                "&&" | "||" => {
                    return binary(op, self.truth().into(), rhs.truth().into(), line).map(Int);
                }
                "&" => a & b,
                "|" => a | b,
                "^" => a ^ b,
                ">>" if b < 128 => a >> b,
                "<<" if b < 128 => a << b,
                "<<" | ">>" => return Err(Error::data(line, tr("Décalage hors limites"))),
                _ => {
                    return Err(Error::new(
                        line,
                        tr("Valeur u128 hors de la plage de calcul i128"),
                    ));
                }
            };
            return Ok(Self::unsigned(value));
        }
        let (a, b) = (self.float(), rhs.float());
        let n = match op {
            "+" => a + b,
            "-" => a - b,
            "*" => a * b,
            "/" | "%" if b == 0.0 => return Err(Error::data(line, tr("Division par zéro"))),
            "/" => a / b,
            "%" => a % b,
            "==" | "!=" | "<" | ">" | "<=" | ">=" => {
                let order = a
                    .partial_cmp(&b)
                    .ok_or_else(|| Error::data(line, tr("Nombre réel non comparable")))?;
                return binary(op, order as i128, 0, line).map(Int);
            }
            "&&" | "||" => {
                return binary(op, self.truth().into(), rhs.truth().into(), line).map(Int);
            }
            _ => return Err(Error::new(line, tr("Opérateur réservé aux entiers"))),
        };
        Self::real(n, line)
    }
}

impl Engine<'_, '_> {
    pub(super) fn convert(&self, ty: &str, n: Numeric, line: usize) -> Result<Numeric> {
        let ty = self.resolve(ty, line)?;
        if ty == "auto" {
            return Ok(n);
        }
        if ty == "bool" {
            return Ok(Int(n.truth().into()));
        }
        let kind = scalar(ty, self.request.language);
        if matches!(kind, Some(Scalar::Format(Format::Ole))) {
            return Numeric::real(n.float(), line);
        }
        if let Some(Scalar::Num(Kind::Float(w))) = kind {
            let v = n.float();
            return Numeric::real(
                match w {
                    2 => half::f16::from_f64(v).to_f64(),
                    4 => (v as f32).into(),
                    _ => v,
                },
                line,
            );
        }
        if ty == "u128" || matches!(kind, Some(Scalar::Format(Format::Guid))) {
            match n {
                Int(v) => return Ok(Numeric::unsigned(v as u128)),
                Wide(_) => return Ok(n),
                Real(_) => {}
            }
        }
        let int = match n {
            Int(n) => n,
            Wide(v) => v as i128,
            Real(v) if (i128::MIN as f64..-(i128::MIN as f64)).contains(&v) => v.trunc() as i128,
            Real(_) => {
                return Err(Error::data(
                    line,
                    tr("Réel hors des limites de conversion entière"),
                ));
            }
        };
        self.cast(ty, int, line).map(Int)
    }

    pub(in super::super) fn lookup_numeric(
        &mut self,
        name: &str,
        parent: &str,
        line: usize,
    ) -> Result<Numeric> {
        if let Some(i) = self.local_scope(name) {
            return Ok(self.current_value(&self.locals[i].numbers[name]));
        }
        if let Some(Passed::Scalar(EnvValue::Float(v))) = self.passed(name) {
            return Numeric::real(*v, line);
        }
        if let Some(Passed::Scalar(EnvValue::Unsigned(v))) = self.passed(name) {
            return Ok(Numeric::unsigned(*v));
        }
        if !self.memory.reals.is_empty() || !self.memory.wide.is_empty() || !self.pending.is_empty()
        {
            let path = self.qualify(name, parent);
            if !self.pending.is_empty() && !self.memory.reals.contains_key(&path) {
                self.field_value(&path, line)?;
            }
            if let Some(&v) = self.memory.reals.get(&path) {
                return Numeric::real(v, line);
            }
            if let Some(&v) = self.memory.wide.get(&path) {
                return Ok(Numeric::unsigned(v));
            }
        }
        self.lookup(name, parent, line).map(Int)
    }

    pub(super) fn numeric_op(&mut self, expr: &Value, parent: &str, at: Place) -> Result<Numeric> {
        match expr {
            Value::Unary(op, x) => {
                let a = self.numeric(x, parent, at)?;
                match (op.as_str(), a) {
                    ("-", Int(v)) => v
                        .checked_neg()
                        .map(Int)
                        .ok_or_else(|| Error::data(at.line, tr("Négation hors limites"))),
                    ("-", Real(v)) => Ok(Real(-v)),
                    ("-", Wide(v)) if v == 1 << 127 => Ok(Int(i128::MIN)),
                    ("-", Wide(_)) => Err(Error::data(at.line, tr("Négation hors limites"))),
                    ("!", _) => Ok(Int((!a.truth()).into())),
                    ("~", Wide(v)) => Ok(Numeric::unsigned(!v)),
                    ("~", _) => Ok(Int(!a.integer(at.line)?)),
                    _ => Ok(a),
                }
            }
            Value::Binary(op, x, y) => {
                let a = self.numeric(x, parent, at)?;
                if op == "&&" && !a.truth() {
                    return Ok(Int(0));
                }
                if op == "||" && a.truth() {
                    return Ok(Int(1));
                }
                let b = self.numeric(y, parent, at)?;
                if self.request.language == Language::Pattern
                    && let (Int(v), Int(shift @ 64..=127)) = (a, b)
                {
                    match op.as_str() {
                        ">>" => return Ok(Int(v >> shift)),
                        "<<" => return Ok(Numeric::unsigned((v as u128) << shift)),
                        _ => {}
                    }
                }
                a.binary(op, b, at.line)
            }
            Value::Conditional(test, yes, no) => {
                let selected = if self.numeric(test, parent, at)?.truth() {
                    yes
                } else {
                    no
                };
                self.numeric(selected, parent, at)
            }
            _ => Err(Error::new(at.line, tr("Opération numérique attendue"))),
        }
    }
}
