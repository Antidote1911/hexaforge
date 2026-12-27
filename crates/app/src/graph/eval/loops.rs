//! Compile the integer path from the accumulator to its return port once.
//! Ordinary inputs remain dependencies of the sheet and are evaluated only once.
use super::*;
use std::collections::BTreeSet;

const MAX_ITERATIONS: i128 = 100_000;
pub(super) const MAX_OPERATIONS: usize = 2_000_000;

#[derive(Clone, Copy)]
enum Operand {
    Argument(usize),
    Register(usize),
}

struct Step {
    key: Key,
    op: Kind,
    a: Operand,
    b: Operand,
}

pub(super) struct Plan {
    pub arguments: Vec<Pin>,
    steps: Vec<Step>,
    result: Operand,
}

struct Builder<'a> {
    sheet: &'a Sheet,
    incoming: &'a BTreeMap<Pin, Pin>,
    dynamic: BTreeSet<Key>,
    registers: BTreeMap<Key, usize>,
    arguments: Vec<Pin>,
    steps: Vec<Step>,
}

impl Builder<'_> {
    fn operand(&mut self, pin: Pin) -> Result<Operand, String> {
        if let Some(&slot) = self.registers.get(&pin.key) {
            return Ok(Operand::Register(slot));
        }
        if !self.dynamic.contains(&pin.key) {
            self.arguments.push(pin);
            return Ok(Operand::Argument(2 + self.arguments.len()));
        }
        use Kind::*;
        let key = pin.key;
        let op = self.sheet.nodes[&key].kind;
        if !matches!(
            op,
            Add | Sub | Mul | Div | Mod | Equal | Greater | Less | LogicAnd | LogicOr | LogicNot
        ) {
            return Err(format!(
                "#{key} · {}",
                tr("Opération entière attendue dans la boucle.")
            ));
        }
        let source = |port| {
            self.incoming
                .get(&Pin::input(key, port))
                .copied()
                .ok_or_else(|| format!("#{key} · {}", tr("Entrée à relier")))
        };
        let left = source(0)?;
        let right = if op == LogicNot { left } else { source(1)? };
        let a = self.operand(left)?;
        let b = self.operand(right)?;
        self.steps.push(Step { key, op, a, b });
        let reg = self.steps.len();
        self.registers.insert(key, reg);
        Ok(Operand::Register(reg))
    }
}

impl Plan {
    pub fn build(sheet: &Sheet, key: Key, incoming: &BTreeMap<Pin, Pin>) -> Result<Self, String> {
        let &end = incoming
            .get(&Pin::input(key, 3))
            .ok_or_else(|| format!("{} · {}", tr("Entrée à relier"), tr("Retour")))?;
        let mut dynamic = BTreeSet::new();
        let mut stack = vec![key];
        while let Some(k) = stack.pop() {
            if dynamic.insert(k) {
                stack.extend(
                    sheet
                        .wires
                        .iter()
                        .filter(|w| {
                            w.from.key == k
                                && !(sheet.nodes[&w.to.key].kind == Kind::Loop && w.to.port == 3)
                        })
                        .map(|w| w.to.key),
                );
            }
        }
        let mut b = Builder {
            sheet,
            incoming,
            dynamic,
            registers: BTreeMap::from([(key, 0)]),
            arguments: vec![],
            steps: vec![],
        };
        let result = b.operand(end)?;
        Ok(Self {
            arguments: b.arguments,
            steps: b.steps,
            result,
        })
    }

    pub fn run(
        &self,
        args: &[Value],
        remaining: &mut usize,
        mut proceed: impl FnMut() -> bool,
    ) -> Result<Output, String> {
        let values = args
            .iter()
            .map(Value::number)
            .collect::<Result<Vec<_>, _>>()?;
        let (start, end, init) = (values[0], values[1], values[2]);
        let count = end.saturating_sub(start).max(0);
        if count > MAX_ITERATIONS {
            return Err(tr("Limite de 100 000 tours par boucle.").into());
        }
        let cost = (count as usize) * (1 + self.steps.len());
        *remaining = remaining
            .checked_sub(cost)
            .ok_or(tr("Limite de deux millions d’opérations de boucle."))?;
        let mut regs = vec![0; self.steps.len() + 1];
        regs[0] = init;
        let read = |r: Operand, v: &[i128]| match r {
            Operand::Argument(i) => values[i],
            Operand::Register(i) => v[i],
        };
        for index in 0..count {
            if index % 128 == 0 && !proceed() {
                return Err(tr("Calcul annulé.").into());
            }
            for (i, s) in self.steps.iter().enumerate() {
                regs[i + 1] = math::scalar(s.op, read(s.a, &regs), read(s.b, &regs))
                    .map_err(|e| format!("#{} · {} {} · {e}", s.key, tr("Tour"), index + 1))?;
            }
            regs[0] = read(self.result, &regs);
        }
        let mut out = Output::one(Value::Num(regs[0]));
        // A zero-trip loop skips the body. Otherwise show the final iteration
        // without evaluating the body once more on the returned accumulator.
        out.steps = self
            .steps
            .iter()
            .zip(&regs[1..])
            .map(|(s, &v)| (s.key, (count > 0).then_some(v)))
            .collect();
        Ok(out)
    }
}
