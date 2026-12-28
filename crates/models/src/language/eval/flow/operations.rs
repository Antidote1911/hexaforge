//! Numeric transformations share the editor's typed operation plans.
//! A histogram is a local array, with no mapped address in the source.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::statistics::Statistics;
use hexaforge_editor::operations::{Kind as Operand, Op, Settings};

const OPS: &[(&str, Op)] = &[
    ("ASSIGN", Op::Assign),
    ("ADD", Op::Add),
    ("SUBTRACT", Op::Subtract),
    ("MULTIPLY", Op::Multiply),
    ("DIVIDE", Op::Divide),
    ("NEGATE", Op::Negate),
    ("MODULUS", Op::Remainder),
    ("SET_MINIMUM", Op::Minimum),
    ("SET_MAXIMUM", Op::Maximum),
    ("SWAP_BYTES", Op::Swap),
    ("BINARY_AND", Op::And),
    ("BINARY_OR", Op::Or),
    ("BINARY_XOR", Op::Xor),
    ("BINARY_INVERT", Op::Not),
    ("SHIFT_LEFT", Op::Left),
    ("SHIFT_RIGHT", Op::Right),
    ("SHIFT_BLOCK_LEFT", Op::BlockLeft),
    ("SHIFT_BLOCK_RIGHT", Op::BlockRight),
    ("ROTATE_LEFT", Op::RotateLeft),
    ("ROTATE_RIGHT", Op::RotateRight),
];

pub(in super::super) fn constant(name: &str) -> Option<i128> {
    let name = name.strip_prefix("HEXOP_")?;
    OPS.iter()
        .position(|&(key, _)| key == name)
        .map(|i| i as i128)
}

#[derive(Clone)]
pub(super) struct Integers {
    pub ty: String,
    slot: usize,
    pub data: Vec<i64>,
}

impl Engine<'_, '_> {
    pub(super) fn hex_operation(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        if !(4..=6).contains(&args.len()) {
            return Err(Error::new(
                at.line,
                tr("HexOperation attend de 4 à 6 arguments"),
            ));
        }
        let code = self.value(&args[0], parent, at)?;
        let start = self.value(&args[1], parent, at)?;
        let size = self.value(&args[2], parent, at)?;
        let (ty, value) = self.typed_numeric(&args[3], parent, at, false)?;
        let step = match args.get(4) {
            Some(arg) => self.numeric(arg, parent, at)?,
            None => Numeric::Int(0),
        };
        let skip = match args.get(5) {
            Some(arg) => self.value(arg, parent, at)?,
            None => 0,
        };
        let Some(&(_, op)) = usize::try_from(code).ok().and_then(|i| OPS.get(i)) else {
            return Ok(-1);
        };
        let kind = match ty {
            Kind::Uint(_) => Operand::Unsigned,
            Kind::Int(_) => Operand::Signed,
            Kind::Float(_) => Operand::Float,
            _ => return Ok(-1),
        };
        let text = |n: Numeric| -> Result<String> {
            Ok(if kind == Operand::Float {
                n.float().to_string()
            } else {
                n.integer(at.line)?.to_string()
            })
        };
        let width = ty.width(&[]);
        let settings = Settings {
            op,
            kind,
            width,
            big: at.big,
            operand: text(value)?,
            step: text(step)?,
            skip,
            wrap: true,
            ..Settings::default()
        };
        let Ok(range) = self.tool_range(start, size, at) else {
            return Ok(-1);
        };
        let len = range.end - range.start;
        if len > 65536 {
            return Err(Error::new(
                at.line,
                tr("HexOperation limitée à 64 Kio par appel"),
            ));
        }
        let Ok(plan) = settings.plan(range.clone()) else {
            return Ok(-1);
        };
        self.budget.charge(at.line, len as usize * 2)?;
        let mut bytes = Vec::with_capacity(len as usize);
        self.budget.operation(at.line, |progress| {
            plan.write(&self.source, &mut bytes, progress)
        })?;
        self.script_replace(
            Place {
                pos: range.start,
                ..at
            },
            len,
            bytes,
        )?;
        Ok(if op.block() {
            len
        } else {
            plan.count() * width as u64
        } as i128)
    }

    pub(super) fn declare_integers(
        &mut self,
        control: &Control,
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let Control::Local {
            ty,
            name,
            capacity: Some(capacity),
            init: None,
            fixed,
        } = control
        else {
            return Err(Error::new(
                at.line,
                tr("Tableau local int64 sans initialiseur attendu"),
            ));
        };
        let n = self.value(capacity, parent, at)?;
        let max = self.budget.limits.value_bytes.min(65536) / 8;
        if n == 0 || n > max as u64 {
            return Err(Error::new(
                at.line,
                say!("Taille du tableau int64 attendue entre 1 et {max}" => "Expected an int64 array size between 1 and {max}"),
            ));
        }
        let slot = self.record_local(ty, name, n.into(), *fixed, at.line, parent)?;
        self.budget.charge(at.line, n as usize * 8)?;
        self.recorded[slot].text = Some(format!("int64[{n}]"));
        self.locals.last_mut().unwrap().integers.insert(
            name.clone(),
            Integers {
                ty: ty.clone(),
                slot,
                data: vec![0; n as usize],
            },
        );
        Ok(())
    }

    fn integers(&self, key: &str) -> Option<&Integers> {
        self.locals[self.visible_scope(key)?].integers.get(key)
    }

    pub(super) fn integer_element(&self, key: &str) -> Option<(&str, usize)> {
        let (name, index) = key.strip_suffix(']')?.rsplit_once('[')?;
        let (name, _) = self.locals[self.visible_scope(name)?]
            .integers
            .get_key_value(name)?;
        Some((name.as_str(), index.parse().ok()?))
    }

    pub(in super::super) fn integer_size(&self, key: &str) -> Option<usize> {
        if let Some((name, i)) = self.integer_element(key) {
            self.integers(name)?.data.get(i)?;
            return Some(8);
        }
        Some(self.integers(key)?.data.len() * 8)
    }

    pub(super) fn read_integer_element(&self, key: &str, line: usize) -> Option<Result<i128>> {
        let (name, index) = self.integer_element(key)?;
        Some(
            self.integers(name)?
                .data
                .get(index)
                .map(|&v| v.into())
                .ok_or_else(|| Error::new(line, tr("Indice du tableau int64 hors limites"))),
        )
    }

    fn writable_integers(&mut self, key: &str, line: usize) -> Result<&mut [i64]> {
        if let Some(i) = self.visible_scope(key)
            && let Some(array) = self.locals[i].integers.get_mut(key)
            && i >= self.protected_scopes
            && !self.recorded[array.slot].fixed
        {
            return Ok(&mut array.data);
        }
        Err(Error::new(
            line,
            tr("Tableau int64 local modifiable attendu"),
        ))
    }

    pub(super) fn assign_integer_element(&mut self, key: &str, n: i128, line: usize) -> Result<()> {
        let (name, index) = self.integer_element(key).unwrap();
        let name = name.to_owned();
        *self
            .writable_integers(&name, line)?
            .get_mut(index)
            .ok_or_else(|| Error::new(line, tr("Indice du tableau int64 hors limites")))? =
            n as i64;
        Ok(())
    }

    pub(super) fn histogram(&mut self, args: &[Value], parent: &str, at: Place) -> Result<i128> {
        let [start, size, Value::Name(dest)] = args else {
            return Err(Error::new(
                at.line,
                tr("Histogram attend une position, une taille et un tableau int64[256]"),
            ));
        };
        let start = self.value(start, parent, at)?;
        let size = self.value(size, parent, at)?;
        let range = self.local_range(start, size, at)?;
        if self.writable_integers(dest, at.line)?.len() < 256 {
            return Err(Error::new(
                at.line,
                tr("Histogram requiert au moins 256 compteurs"),
            ));
        }
        let (total, counts) = if size == 0 {
            (0, [0; 256])
        } else {
            self.budget
                .charge(at.line, size.min(1 << 20) as usize + 16384)?;
            let stats = self.budget.operation(at.line, |progress| {
                Statistics::read(&self.source, range, size, 256, progress)
            })?;
            (stats.total, stats.counts)
        };
        for (out, count) in self
            .writable_integers(dest, at.line)?
            .iter_mut()
            .zip(counts)
        {
            *out = count as i64;
        }
        Ok(total.into())
    }
}
