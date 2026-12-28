//! Expressions entières compilées pour les règles de couleur de la grille.
use hexaforge_core::language::tr;
use hexaforge_core::say;
use std::io;

const MAX_NODES: usize = 128;
pub struct Predicate {
    nodes: Vec<Node>,
    root: usize,
}
enum Node {
    Literal(i128),
    Value,
    Offset,
    Unary(&'static str, usize),
    Binary(&'static str, usize, usize),
}

impl Predicate {
    pub fn compile(text: &str) -> io::Result<Self> {
        if text.len() > 1024 {
            return Err(io::Error::other(tr("Expression limitée à 1 024 octets")));
        }
        let mut p = Parser {
            rest: text,
            nodes: Vec::new(),
        };
        let root = p.expression(1, 0)?;
        if !p.rest.trim().is_empty() {
            return Err(io::Error::other(tr(
                "Opérateur inattendu dans la condition",
            )));
        }
        Ok(Self {
            nodes: p.nodes,
            root,
        })
    }
    pub fn test(&self, value: u8, offset: u64) -> bool {
        self.eval(self.root, value, offset).is_some_and(|v| v != 0)
    }
    fn eval(&self, id: usize, value: u8, offset: u64) -> Option<i128> {
        let eval = |n| self.eval(n, value, offset);
        match self.nodes[id] {
            Node::Literal(n) => Some(n),
            Node::Value => Some(value.into()),
            Node::Offset => Some(offset.into()),
            Node::Unary(op, r) => {
                let v = eval(r)?;
                match op {
                    "!" => Some(i128::from(v == 0)),
                    "~" => Some(!v),
                    "-" => v.checked_neg(),
                    "+" => Some(v),
                    _ => unreachable!(),
                }
            }
            Node::Binary(op, l, r) => {
                let a = eval(l)?;
                if op == "&&" && a == 0 {
                    return Some(0);
                }
                if op == "||" && a != 0 {
                    return Some(1);
                }
                let b = eval(r)?;
                match op {
                    "&&" | "||" => Some(i128::from(b != 0)),
                    "&" => Some(a & b),
                    "|" => Some(a | b),
                    "^" => Some(a ^ b),
                    "==" => Some(i128::from(a == b)),
                    "!=" => Some(i128::from(a != b)),
                    "<" => Some(i128::from(a < b)),
                    ">" => Some(i128::from(a > b)),
                    "<=" => Some(i128::from(a <= b)),
                    ">=" => Some(i128::from(a >= b)),
                    "+" => a.checked_add(b),
                    "-" => a.checked_sub(b),
                    "*" => a.checked_mul(b),
                    "/" => a.checked_div(b),
                    "%" => a.checked_rem(b),
                    "<<" => {
                        let shift = u32::try_from(b).ok()?;
                        a.checked_shl(shift).filter(|v| *v >> shift == a)
                    }
                    ">>" => a.checked_shr(u32::try_from(b).ok()?),
                    _ => unreachable!(),
                }
            }
        }
    }
}
const BINARY: &[(&str, u8)] = &[
    ("||", 1),
    ("&&", 2),
    ("|", 3),
    ("^", 4),
    ("&", 5),
    ("==", 6),
    ("!=", 6),
    ("<=", 7),
    (">=", 7),
    ("<<", 8),
    (">>", 8),
    ("<", 7),
    (">", 7),
    ("+", 9),
    ("-", 9),
    ("*", 10),
    ("/", 10),
    ("%", 10),
];

struct Parser<'a> {
    rest: &'a str,
    nodes: Vec<Node>,
}
impl Parser<'_> {
    fn push(&mut self, node: Node) -> io::Result<usize> {
        if self.nodes.len() >= MAX_NODES {
            return Err(io::Error::other(tr("Condition trop complexe")));
        }
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }
    fn expression(&mut self, min: u8, depth: usize) -> io::Result<usize> {
        if depth >= 32 {
            return Err(io::Error::other(tr("Condition trop imbriquée")));
        }
        self.rest = self.rest.trim_start();
        let mut left = if let Some(inner) = self.rest.strip_prefix('(') {
            self.rest = inner;
            let l = self.expression(1, depth + 1)?;
            self.rest = self
                .rest
                .trim_start()
                .strip_prefix(')')
                .ok_or_else(|| io::Error::other(tr("Parenthèse fermante attendue")))?;
            l
        } else if let Some(op) = ["!", "~", "-", "+"]
            .into_iter()
            .find(|&op| self.rest.starts_with(op))
        {
            self.rest = &self.rest[op.len()..];
            let right = self.expression(11, depth + 1)?;
            self.push(Node::Unary(op, right))?
        } else {
            let end = self
                .rest
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
                .count();
            let (word, rest) = self.rest.split_at(end);
            self.rest = rest;
            let node = match word {
                "value" => Node::Value,
                "offset" => Node::Offset,
                "" => return Err(io::Error::other(tr("Nombre, value ou offset attendu"))),
                _ => Node::Literal(crate::number(word).map_err(|_| {
                    io::Error::other(say!("Valeur inconnue « {word} »" => "Unknown value “{word}”"))
                })? as i128),
            };
            self.push(node)?
        };
        loop {
            self.rest = self.rest.trim_start();
            let Some(&(op, priority)) = BINARY.iter().find(|(op, _)| self.rest.starts_with(op))
            else {
                break;
            };
            if priority < min {
                break;
            }
            self.rest = &self.rest[op.len()..];
            let right = self.expression(priority + 1, depth + 1)?;
            left = self.push(Node::Binary(op, left, right))?;
        }
        Ok(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn physical_offsets_unsigned_bytes_short_circuit_and_precedence() {
        let test = |s: &str| Predicate::compile(s).unwrap().test(0xB1, 0x1_0000_0004);
        for s in [
            "(value & 0xF0) == 0xB0 && offset % 8 == 4",
            "offset >> 32 == 1",
            "value > 255 || 2 + 3 * 4 == 14",
            "value || 1/0",
            "!0 && ~0 == -1",
            "value >= 128 && value <= 255 && value != 0",
            "offset > 0xFFFFFFFF",
        ] {
            assert!(test(s), "{s}");
        }
        for s in [
            "value / 0",
            "1 << 127",
            "!value",
            "offset < 0xFFFF",
            "(value & 1) == 0",
            "0 && 1/0",
        ] {
            assert!(!test(s), "{s}");
        }
    }
    #[test]
    fn rejects_unknown_variables_unbalanced_expressions_and_excessive_depth() {
        for s in [
            "value = 7",
            "value &&",
            "(",
            "variable",
            "value)",
            "x(3)",
            "offset + * 1",
            "",
        ] {
            assert!(Predicate::compile(s).is_err(), "{s}");
        }
        assert!(Predicate::compile(&"(".repeat(80)).is_err());
        assert!(Predicate::compile(&"0+".repeat(200)).is_err());
    }
}
