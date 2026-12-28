//! Numeric expressions for the independent calculator. Parsing and binding are
//! done once for an entire curve. No statement can read or mutate the document.
mod parser;
use super::{Variables, integer, overflow};
use hexaforge_core::language::tr;
use std::io::{Error, Result};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Number {
    Int(i128),
    Real(f64),
}

use Number::*;

impl Number {
    pub fn real(self) -> f64 {
        match self {
            Int(n) => n as f64,
            Real(x) => x,
        }
    }
    fn int(self) -> Result<i128> {
        match self {
            Int(n) => Ok(n),
            Real(x) if x.fract() == 0. && x >= i128::MIN as f64 && x < -(i128::MIN as f64) => {
                Ok(x as i128)
            }
            _ => Err(Error::other(tr("Entier attendu"))),
        }
    }
    fn truth(self) -> bool {
        self.real() != 0.
    }
}

fn finite(x: f64) -> Result<Number> {
    if x.is_finite() {
        Ok(Real(x))
    } else {
        Err(Error::other(tr("Valeur hors du domaine de la fonction")))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Type {
    Auto,
    Integer,
    Real,
    Boolean,
}
impl Type {
    fn cast(self, v: Number) -> Result<Number> {
        Ok(match self {
            Self::Auto => v,
            Self::Real => Real(v.real()),
            Self::Integer => match v {
                Int(_) => v,
                Real(x) => Int(Real(x.trunc()).int()?),
            },
            Self::Boolean => Int(v.truth() as i128),
        })
    }
}

fn binary(op: &str, a: Number, b: Number, exact: bool) -> Result<Number> {
    let (x, y) = (a.real(), b.real());
    let order = match (a, b) {
        (Int(x), Int(y)) => x.cmp(&y),
        _ => x.partial_cmp(&y).ok_or_else(overflow)?,
    };
    match op {
        "==" => Ok(Int(order.is_eq() as i128)),
        "!=" => Ok(Int(order.is_ne() as i128)),
        "<=" => Ok(Int(order.is_le() as i128)),
        ">=" => Ok(Int(order.is_ge() as i128)),
        "<" => Ok(Int(order.is_lt() as i128)),
        ">" => Ok(Int(order.is_gt() as i128)),
        "&&" | "||" => Ok(Int(b.truth() as i128)),
        "&" | "|" | "^" | "<<" | ">>" => integer(op, a.int()?, b.int()?).map(Int),
        "**" => finite(x.powf(y)),
        _ if let (Int(a), Int(b)) = (a, b)
            && (exact || op != "/") =>
        {
            integer(op, a, b).map(Int)
        }
        "/" | "%" if y == 0. => Err(Error::other(tr("Division par zéro"))),
        "+" => finite(x + y),
        "-" => finite(x - y),
        "*" => finite(x * y),
        "/" => finite(x / y),
        "%" => finite(x % y),
        _ => Err(Error::other(tr("Opération inconnue"))),
    }
}

#[derive(Clone, Copy, Debug)]
enum Math {
    Unary(fn(f64) -> f64),
    Binary(fn(f64, f64) -> f64),
}
impl Math {
    fn find(name: &str) -> Option<Self> {
        Some(match name {
            "sin" => Self::Unary(f64::sin),
            "cos" => Self::Unary(f64::cos),
            "tan" => Self::Unary(f64::tan),
            "asin" => Self::Unary(f64::asin),
            "acos" => Self::Unary(f64::acos),
            "atan" => Self::Unary(f64::atan),
            "sinh" => Self::Unary(f64::sinh),
            "cosh" => Self::Unary(f64::cosh),
            "tanh" => Self::Unary(f64::tanh),
            "sqrt" => Self::Unary(f64::sqrt),
            "cbrt" => Self::Unary(f64::cbrt),
            "exp" => Self::Unary(f64::exp),
            "log" | "log10" => Self::Unary(f64::log10),
            "log2" => Self::Unary(f64::log2),
            "ln" => Self::Unary(f64::ln),
            "abs" => Self::Unary(f64::abs),
            "sign" => Self::Unary(|x| if x == 0. { 0. } else { x.signum() }),
            "round" => Self::Unary(f64::round),
            "floor" => Self::Unary(f64::floor),
            "ceil" => Self::Unary(f64::ceil),
            "trunc" => Self::Unary(f64::trunc),
            "deg" => Self::Unary(f64::to_degrees),
            "rad" => Self::Unary(f64::to_radians),
            "min" => Self::Binary(f64::min),
            "max" => Self::Binary(f64::max),
            "pow" => Self::Binary(f64::powf),
            "atan2" => Self::Binary(f64::atan2),
            "hypot" => Self::Binary(f64::hypot),
            _ => return None,
        })
    }
    fn arity(self) -> usize {
        match self {
            Self::Unary(_) => 1,
            Self::Binary(_) => 2,
        }
    }
}

#[derive(Clone, Debug)]
enum Expr {
    Constant(Number),
    X,
    Slot(usize),
    Arg(usize),
    Unary(&'static str, usize),
    Binary(&'static str, usize, usize),
    If(usize, usize, usize),
    Builtin(Math, Vec<usize>),
    Call(usize, Vec<usize>),
}

#[derive(Debug)]
struct Function {
    types: Vec<Type>,
    result: Type,
    body: usize,
}

#[derive(Debug)]
pub struct Formula {
    nodes: Vec<Expr>,
    functions: Vec<Function>,
    variables: Vec<(String, Type, usize)>,
    result: usize,
    exact: bool,
    varies: bool,
}

impl Formula {
    pub fn compile(
        text: &str,
        vars: Variables,
        previous: Option<Number>,
        exact: bool,
    ) -> Result<Self> {
        parser::parse(text, vars, previous, exact)
    }
    pub fn varies(&self) -> bool {
        self.varies
    }
    pub fn sample(&self, x: f64) -> Result<Number> {
        self.run(x, None)
    }
    pub fn inspect(&self, x: f64) -> Result<(Number, Vec<(String, Number)>)> {
        let mut locals = Vec::new();
        let value = self.run(x, Some(&mut locals))?;
        Ok((value, locals))
    }
    fn run(&self, x: f64, mut locals: Option<&mut Vec<(String, Number)>>) -> Result<Number> {
        let mut env = Frame {
            formula: self,
            x: finite(x)?,
            slots: Vec::with_capacity(self.variables.len()),
            left: 2048,
        };
        for (name, ty, expr) in &self.variables {
            let item = ty.cast(env.value(*expr, &[], 0)?)?;
            env.slots.push(item);
            if let Some(list) = locals.as_deref_mut() {
                if let Some((_, v)) = list.iter_mut().find(|(k, _)| k == name) {
                    *v = item;
                } else {
                    list.push((name.clone(), item));
                }
            }
        }
        env.value(self.result, &[], 0)
    }
}

struct Frame<'a> {
    formula: &'a Formula,
    x: Number,
    slots: Vec<Number>,
    left: usize,
}
impl Frame<'_> {
    fn value(&mut self, idx: usize, args: &[Number], depth: usize) -> Result<Number> {
        if self.left == 0 || depth >= 48 {
            return Err(Error::other(tr("Calcul trop complexe")));
        }
        self.left -= 1;
        let formula = self.formula;
        let mut get = |idx| self.value(idx, args, depth + 1);
        Ok(match &formula.nodes[idx] {
            Expr::X => self.x,
            Expr::Constant(v) => *v,
            Expr::Slot(i) => self.slots[*i],
            Expr::Arg(i) => args[*i],
            Expr::If(test, yes, no) => {
                let branch = if get(*test)?.truth() { yes } else { no };
                get(*branch)?
            }
            Expr::Unary(op, i) => {
                let a = get(*i)?;
                match *op {
                    "!" => Int(!a.truth() as i128),
                    "~" => Int(!a.int()?),
                    "-" => match a {
                        Int(n) => Int(n.checked_neg().ok_or_else(overflow)?),
                        Real(x) => Real(-x),
                    },
                    _ => a,
                }
            }
            Expr::Binary(op, a, b) => {
                let a = get(*a)?;
                match *op {
                    "&&" if !a.truth() => Int(0),
                    "||" if a.truth() => Int(1),
                    _ => binary(op, a, get(*b)?, formula.exact)?,
                }
            }
            Expr::Builtin(op, values) => {
                let a = get(values[0])?.real();
                finite(match op {
                    Math::Unary(f) => f(a),
                    Math::Binary(f) => f(a, get(values[1])?.real()),
                })?
            }
            Expr::Call(i, values) => {
                let f = &formula.functions[*i];
                let mut params = [Int(0); 4];
                for (i, &e) in values.iter().enumerate() {
                    params[i] = f.types[i].cast(get(e)?)?;
                }
                f.result.cast(self.value(f.body, &params, depth + 1)?)?
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn compile(s: &str, exact: bool) -> Result<Formula> {
        Formula::compile(
            s,
            Variables {
                length: 32,
                ..Default::default()
            },
            Some(Real(0.5)),
            exact,
        )
    }
    #[test]
    fn decimal_functions_and_exponents_follow_precedence_and_domain_rules() {
        let eval = |s: &str| compile(s, false).unwrap().sample(0.).unwrap().real();
        assert_eq!(eval("1/4 + ans"), 0.75);
        assert_eq!(eval("2 ** 3 ** 2"), 512.);
        assert_eq!(eval("-2**2"), -4.);
        assert_eq!(eval("sin(pi/2)+sqrt(9)"), 4.);
        assert_eq!(eval("0x1e+1 - 1e-2"), 30.99);
        assert_eq!(eval("hypot(3,4)"), 5.);
        assert_eq!(eval("0 && (1 / 0)"), 0.);
        assert_eq!(eval("1 || (1 / 0)"), 1.);
        assert!(compile("sqrt(-1)", false).unwrap().sample(0.).is_err());
        let f = compile("x == 0 ? 1 : sin(x) / x", false).unwrap();
        assert!(f.varies());
        assert_eq!(f.sample(0.).unwrap(), Int(1));
        assert!(f.sample(std::f64::consts::PI).unwrap().real().abs() < 1e-12);
    }
    #[test]
    fn blocks_bind_names_once_and_keep_exact_integer_bits() {
        let p = compile(
            "{ int x=0x4210+512; int y=(x<<16)+x; x=x+1; return y; }",
            true,
        )
        .unwrap();
        let (v, locals) = p.inspect(0.).unwrap();
        assert_eq!(v, Int(0x44104410));
        assert_eq!(locals[0], ("x".into(), Int(0x4411)));
        assert!(!p.varies());
        let p = compile(
            "int f(int a,int b){return a > b ? a : b;} return f(0FFh,013)+(1 << 90);",
            true,
        )
        .unwrap();
        assert_eq!(p.sample(0.).unwrap(), Int(255 + (1 << 90)));
        assert_eq!(compile("7/2", true).unwrap().sample(0.).unwrap(), Int(3));
        assert_eq!(
            compile("7/2", false).unwrap().sample(0.).unwrap(),
            Real(3.5)
        );
        assert_eq!(
            compile("double f(double u){return u * u;} f(taille/2)", true)
                .unwrap()
                .sample(0.)
                .unwrap(),
            Real(256.)
        );
    }
    #[test]
    fn complexity_undefined_variables_and_overflow_have_diagnostics() {
        for expr in [
            "",
            "inconnu",
            "1e999",
            "0x12z",
            "1/0",
            "1<<128",
            "2**2048",
            "double f(double u){return f(u);} f(1)",
            "sqrt(1,2)",
            "int a=3; int a=5; a",
            "return 2; 4",
            "1+☼",
        ] {
            assert!(
                compile(expr, true).and_then(|f| f.sample(0.)).is_err(),
                "{expr}"
            );
        }
        assert!(compile(&"(".repeat(300), true).is_err());
        let mut expr = String::from("int a(int n){return n+n;}");
        for ch in b'b'..=b'o' {
            let last = (ch - 1) as char;
            expr += &format!("int {}(int n){{return {last}(n)+{last}(n);}}", ch as char);
        }
        expr += "o(1)";
        assert!(compile(&expr, true).unwrap().sample(0.).is_err());
    }
}
