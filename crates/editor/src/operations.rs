//! Opérations numériques par groupes et décalages sur une plage continue.
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use std::{
    io::{self, Write},
    ops::Range,
};

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum Op {
    Assign,
    #[default]
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
    Remainder,
    Minimum,
    Maximum,
    Swap,
    And,
    Or,
    Xor,
    Not,
    Left,
    Right,
    RotateLeft,
    RotateRight,
    BlockLeft,
    BlockRight,
    BlockRotateLeft,
    BlockRotateRight,
}
use Op::*;
impl Op {
    pub fn block(self) -> bool {
        matches!(
            self,
            BlockLeft | BlockRight | BlockRotateLeft | BlockRotateRight
        )
    }
    pub fn takes_operand(self) -> bool {
        !matches!(self, Negate | Swap | Not)
    }
    pub fn shift(self) -> bool {
        self.block() || matches!(self, Left | Right | RotateLeft | RotateRight)
    }
    pub fn arithmetic(self) -> bool {
        matches!(
            self,
            Assign | Add | Subtract | Multiply | Divide | Negate | Remainder | Minimum | Maximum
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Unsigned,
    Signed,
    Float,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub op: Op,
    pub kind: Kind,
    pub width: usize,
    pub big: bool,
    pub radix: u32,
    pub operand: String,
    pub step: String,
    pub skip: u64,
    pub wrap: bool,
    pub keep_tail: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            op: Add,
            kind: Kind::Unsigned,
            width: 1,
            big: false,
            radix: 10,
            operand: "1".into(),
            step: "0".into(),
            skip: 0,
            wrap: false,
            keep_tail: false,
        }
    }
}

fn error(s: &str) -> io::Error {
    io::Error::other(s)
}
fn parse(text: &str, radix: u32) -> io::Result<i128> {
    let v = text.trim().to_ascii_lowercase().replace('_', "");
    let digits = v.strip_prefix(['-', '+']).unwrap_or(&v);
    let (radix, digits) = [("0x", 16), ("0b", 2), ("0o", 8), ("0d", 10)]
        .into_iter()
        .filter(|(p, _)| radix != 16 || !matches!(*p, "0b" | "0d"))
        .find_map(|(p, r)| digits.strip_prefix(p).map(|d| (r, d)))
        .unwrap_or((radix, digits));
    let n = i128::from_str_radix(digits, radix)
        .ok()
        .filter(|n| *n >= 0 && *n <= u64::MAX as i128)
        .ok_or_else(|| error(tr("Entier sur 64 bits attendu")))?;
    Ok(if v.starts_with('-') { -n } else { n })
}
fn float(text: &str) -> io::Result<f64> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
        .ok_or_else(|| error(tr("Nombre flottant fini attendu")))
}
fn cast(raw: i128, bits: u32, signed: bool) -> i128 {
    let shift = 128 - bits;
    if signed {
        raw << shift >> shift
    } else {
        raw & ((1i128 << bits) - 1)
    }
}
#[derive(Clone)]
pub struct Plan {
    settings: Settings,
    range: Range<u64>,
    stride: u64,
    count: u64,
    tail: u64,
    first: i128,
    step: i128,
    float_first: f64,
    float_step: f64,
}

impl Settings {
    pub fn plan(&self, range: Range<u64>) -> io::Result<Plan> {
        if range.is_empty() {
            return Err(error(tr("La plage est vide")));
        }
        if !matches!(self.width, 1 | 2 | 4 | 8) || !matches!(self.radix, 2 | 8 | 10 | 16) {
            return Err(error(tr("Largeur ou base invalide")));
        }
        let len = range.end - range.start;
        let width = self.width as u64;
        let stride = if self.op.block() {
            1
        } else {
            width
                .checked_add(self.skip)
                .ok_or_else(|| error(tr("Pas trop grand")))?
        };
        let remainder = len % stride;
        let tail = if !self.op.block() && remainder < width {
            remainder
        } else {
            0
        };
        if tail != 0 && !self.keep_tail {
            return Err(error(tr(
                "Groupe final incomplet. Ajustez la plage ou conservez les derniers octets.",
            )));
        }
        let count = if self.op.block() {
            1
        } else {
            len / stride + u64::from(remainder >= width)
        };
        if count == 0 {
            return Err(error(tr("Aucun groupe complet dans cette plage")));
        }
        let mut plan = Plan {
            settings: self.clone(),
            range,
            stride,
            count,
            tail,
            first: 0,
            step: 0,
            float_first: 0.,
            float_step: 0.,
        };
        if self.op.block() {
            plan.first = parse(&self.operand, self.radix)?;
            if plan.first < 0 {
                return Err(error(tr("Le décalage doit être positif ou nul")));
            }
        } else if self.kind == Kind::Float && self.op != Swap {
            if !self.op.arithmetic() || self.width == 1 {
                return Err(error(tr("Opération incompatible avec ce type flottant")));
            }
            if self.op.takes_operand() {
                plan.float_first = float(&self.operand)?;
                plan.float_step = float(&self.step)?;
            }
        } else if self.op.takes_operand() {
            let raw = parse(&self.operand, self.radix)?;
            let bits = self.width as u32 * 8;
            let signed = self.kind == Kind::Signed;
            if self.op.shift() {
                if raw < 0 {
                    return Err(error(tr("Le décalage doit être positif ou nul")));
                }
                plan.first = raw;
            } else {
                plan.first = cast(raw, bits, signed);
                let hex_signed = signed
                    && (self.radix != 10
                        || self.operand.trim().to_ascii_lowercase().starts_with("0x"))
                    && (0..(1i128 << bits)).contains(&raw);
                if raw != plan.first && !hex_signed {
                    return Err(error(tr("L’opérande ne tient pas dans le type choisi")));
                }
            }
            plan.step = parse(&self.step, self.radix)?;
        }
        Ok(plan)
    }
}
impl Plan {
    pub fn count(&self) -> u64 {
        self.count
    }
    pub fn tail(&self) -> u64 {
        self.tail
    }
    fn integer(&self, value: i128, i: u64) -> io::Result<u64> {
        let s = &self.settings;
        let bits = s.width as u32 * 8;
        let signed = s.kind == Kind::Signed;
        let x = cast(value, bits, signed);
        let y = if s.wrap {
            self.first.wrapping_add(self.step.wrapping_mul(i as i128))
        } else {
            self.step
                .checked_mul(i as i128)
                .and_then(|v| self.first.checked_add(v))
                .ok_or_else(|| error(tr("Dépassement de l’opérande")))?
        };
        let mask = (1i128 << bits) - 1;
        if s.op.shift() {
            if y < 0 {
                return Err(error(tr("Décalage négatif")));
            }
            let n = (y % bits as i128) as u32;
            return Ok(match s.op {
                Left | Right if y >= bits as i128 => {
                    return Err(error(tr("Décalage supérieur ou égal à la largeur")));
                }
                Left => (value << n) & mask,
                Right => (x >> n) & mask,
                RotateLeft => ((value << n) | (value >> (bits - n))) & mask,
                RotateRight => ((value >> n) | (value << (bits - n))) & mask,
                _ => unreachable!(),
            } as u64);
        }
        if !s.wrap && cast(y, bits, signed) != y {
            return Err(error(tr("Dépassement de l’opérande")));
        }
        let y = cast(y, bits, signed);
        let z = match s.op {
            Assign => y,
            Add => x + y,
            Subtract => x - y,
            Multiply if s.wrap => x.wrapping_mul(y),
            Multiply => x
                .checked_mul(y)
                .ok_or_else(|| error(tr("Dépassement du produit")))?,
            Divide | Remainder if y == 0 => return Err(error(tr("Division par zéro"))),
            Divide => x / y,
            Negate => -x,
            Remainder => x % y,
            Minimum => x.max(y),
            Maximum => x.min(y),
            And => x & y,
            Or => x | y,
            Xor => x ^ y,
            Not => return Ok((!x & mask) as u64),
            _ => unreachable!(),
        };
        if !s.wrap && cast(z, bits, signed) != z {
            return Err(error(tr("Dépassement du résultat")));
        }
        Ok((z & mask) as u64)
    }
    fn floating(&self, raw: u64, i: u64) -> io::Result<u64> {
        let s = &self.settings;
        let x = match s.width {
            2 => half::f16::from_bits(raw as u16).to_f64(),
            4 => f32::from_bits(raw as u32) as f64,
            _ => f64::from_bits(raw),
        };
        let y = self.float_first + self.float_step * i as f64;
        if (!x.is_finite() && s.op != Assign) || !y.is_finite() {
            return Err(error(tr("Valeur non finie")));
        }
        let z = match s.op {
            Assign => y,
            Add => x + y,
            Subtract => x - y,
            Multiply => x * y,
            Divide | Remainder if y == 0. => return Err(error(tr("Division par zéro"))),
            Divide => x / y,
            Negate => -x,
            Remainder => x % y,
            Minimum => x.max(y),
            Maximum => x.min(y),
            _ => unreachable!(),
        };
        match s.width {
            2 if half::f16::from_f64(z).is_finite() => Ok(half::f16::from_f64(z).to_bits() as u64),
            4 if (z as f32).is_finite() => Ok((z as f32).to_bits() as u64),
            8 if z.is_finite() => Ok(z.to_bits()),
            _ => Err(error(tr("Dépassement du résultat flottant"))),
        }
    }
    fn group(&self, bytes: &mut [u8], i: u64) -> io::Result<()> {
        let s = &self.settings;
        if s.op == Swap {
            bytes.reverse();
            return Ok(());
        }
        let mut raw = [0; 8];
        if s.big {
            bytes.reverse();
        }
        raw[..bytes.len()].copy_from_slice(bytes);
        let val = u64::from_le_bytes(raw);
        let result = if s.kind == Kind::Float {
            self.floating(val, i)?
        } else {
            self.integer(val as i128, i)?
        };
        bytes.copy_from_slice(&result.to_le_bytes()[..bytes.len()]);
        if s.big {
            bytes.reverse();
        }
        Ok(())
    }

    // Chaque octet destination dépend de deux octets voisins du flux source.
    // Les indices signés couvrent aussi le remplissage et le retour en début de plage.
    fn block(&self, source: &Snapshot, at: u64, out: &mut [u8]) -> io::Result<()> {
        let op = self.settings.op;
        let rotate = matches!(op, BlockRotateLeft | BlockRotateRight);
        let delta = if matches!(op, BlockRight | BlockRotateRight) {
            -self.first
        } else {
            self.first
        };
        let len = (self.range.end - self.range.start) as i128;
        let mut pos = at as i128 + delta.div_euclid(8);
        let shift = delta.rem_euclid(8) as u32;
        let mut input = vec![0; out.len() + 1];
        let mut done = 0;
        while done < input.len() {
            if rotate {
                pos = pos.rem_euclid(len);
            }
            if pos >= len {
                break;
            }
            let left = (input.len() - done) as i128;
            if pos < 0 {
                let n = left.min(-pos);
                done += n as usize;
                pos += n;
            } else {
                let n = left.min(len - pos) as usize;
                source.read(self.range.start + pos as u64, &mut input[done..done + n])?;
                done += n;
                pos += n as i128;
            }
        }
        for (byte, pair) in out.iter_mut().zip(input.windows(2)) {
            *byte = (u16::from_be_bytes([pair[0], pair[1]]) >> (8 - shift)) as u8;
        }
        Ok(())
    }
    fn process(&self, source: &Snapshot, at: u64, buf: &mut [u8]) -> io::Result<()> {
        if self.settings.op.block() {
            return self.block(source, at, buf);
        }
        source.read(self.range.start + at, buf)?;
        let mut i = at.div_ceil(self.stride);
        while i < self.count {
            let offset = i * self.stride;
            let delta = offset - at;
            if delta >= buf.len() as u64 {
                break;
            }
            let start = delta as usize;
            let Some(group) = buf.get_mut(start..start + self.settings.width) else {
                break;
            };
            self.group(group, i)
                .map_err(|e| error(&format!("0x{:X} — {e}", self.range.start + offset)))?;
            i += 1;
        }
        Ok(())
    }
    fn chunk(&self, at: u64, max: usize) -> usize {
        let len = self.range.end - self.range.start;
        let mut n = (len - at).min(max as u64);
        if !self.settings.op.block() && at + n < len {
            let rem = (at + n) % self.stride;
            if rem < self.settings.width as u64 {
                n -= rem;
            }
        }
        n as usize
    }
    pub fn preview(&self, source: &Snapshot) -> io::Result<(Vec<u8>, Vec<u8>)> {
        let n = self.chunk(0, 64);
        let before = source.slice(self.range.start..self.range.start + n as u64)?;
        let mut after = vec![0; n];
        self.process(source, 0, &mut after)?;
        Ok((before, after))
    }
    pub fn write(
        &self,
        source: &Snapshot,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        let len = self.range.end - self.range.start;
        if source.len() < self.range.end {
            return Err(error(tr("Plage hors du document")));
        }
        let mut buf = vec![0; len.min(256 * 1024) as usize];
        let mut at = 0;
        loop {
            if !progress(at, len) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Transformation annulée"),
                ));
            }
            if at == len {
                return Ok(());
            }
            let n = self.chunk(at, buf.len());
            self.process(source, at, &mut buf[..n])?;
            out.write_all(&buf[..n])?;
            at += n as u64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(s: &Settings, input: &[u8]) -> io::Result<Vec<u8>> {
        let data = Snapshot::bytes(input.to_vec());
        let plan = s.plan(0..data.len())?;
        let mut buf = vec![];
        plan.write(&data, &mut buf, &mut |_, _| true)?;
        let (old, new) = plan.preview(&data)?;
        assert_eq!(old, input[..new.len()]);
        assert_eq!(new, buf[..new.len()]);
        Ok(buf)
    }
    #[test]
    fn arithmetic_bits_and_limits() -> io::Result<()> {
        for (op, want) in [
            (Add, 15),
            (Assign, 3),
            (Subtract, 9),
            (Multiply, 36),
            (Divide, 4),
            (Negate, 244),
            (Not, 243),
            (Remainder, 0),
            (Minimum, 12),
            (Maximum, 3),
            (And, 0),
            (Or, 15),
            (Xor, 15),
            (Left, 96),
            (Right, 1),
            (RotateLeft, 96),
            (RotateRight, 129),
        ] {
            let s = Settings {
                op,
                operand: "3".into(),
                wrap: true,
                ..Default::default()
            };
            assert_eq!(run(&s, &[12])?, [want], "{op:?}");
        }
        let mut s = Settings::default();
        assert!(run(&s, &[255]).is_err());
        s.wrap = true;
        assert_eq!(run(&s, &[255])?, [0]);
        s.kind = Kind::Signed;
        s.wrap = false;
        s.op = Right;
        assert_eq!(run(&s, &[0xFC])?, [0xFE]);
        s.op = Divide;
        s.operand = "-1".into();
        assert!(run(&s, &[128]).is_err());
        s.wrap = true;
        assert_eq!(run(&s, &[128])?, [128]);
        s.operand = "0".into();
        assert!(run(&s, &[5]).is_err());
        s.operand = "99".into();
        s.op = Left;
        assert!(run(&s, &[0x43]).is_err());
        Ok(())
    }
    #[test]
    fn full_unsigned_width_and_two_complement_hex() -> io::Result<()> {
        let mut s = Settings {
            width: 8,
            operand: "FFFFFFFFFFFFFFFF".into(),
            radix: 16,
            op: Multiply,
            ..Default::default()
        };
        assert!(run(&s, &[255; 8]).is_err());
        s.wrap = true;
        assert_eq!(run(&s, &[255; 8])?, 1u64.to_le_bytes());
        s.op = Assign;
        s.kind = Kind::Signed;
        s.width = 1;
        s.operand = "FF".into();
        assert_eq!(run(&s, &[0])?, [255]);
        s.operand = "0D".into();
        assert_eq!(run(&s, &[0])?, [13]);
        Ok(())
    }
    #[test]
    fn incomplete_groups_and_skip_are_separate() -> io::Result<()> {
        let mut s = Settings {
            op: Assign,
            operand: "0xAB00".into(),
            width: 2,
            skip: 1,
            step: "1".into(),
            big: true,
            ..Default::default()
        };
        assert_eq!(run(&s, &[0, 0, 9, 0, 0])?, [0xAB, 0, 9, 0xAB, 1]);
        assert!(run(&s, &[0; 7]).is_err());
        s.keep_tail = true;
        assert_eq!(
            run(&s, &[0, 0, 9, 0, 0, 5, 4])?,
            [0xAB, 0, 9, 0xAB, 1, 5, 4]
        );
        s.big = false;
        assert_eq!(run(&s, &[0, 0, 9, 0, 0])?, [0, 0xAB, 9, 1, 0xAB]);
        s.op = Swap;
        assert_eq!(run(&s, &[1, 2, 3, 4, 5])?, [2, 1, 3, 5, 4]);
        Ok(())
    }
    #[test]
    fn float_and_overflow() -> io::Result<()> {
        let mut s = Settings {
            kind: Kind::Float,
            op: Multiply,
            width: 4,
            big: true,
            operand: "1,5".into(),
            ..Default::default()
        };
        assert_eq!(run(&s, &2f32.to_be_bytes())?, 3f32.to_be_bytes());
        assert!(run(&s, &f32::MAX.to_be_bytes()).is_err());
        s.width = 2;
        assert_eq!(run(&s, &[0x40, 0])?, [0x42, 0]);
        s.width = 8;
        assert_eq!(run(&s, &2f64.to_be_bytes())?, 3f64.to_be_bytes());
        s.op = And;
        assert!(run(&s, &[0; 8]).is_err());
        Ok(())
    }
    #[test]
    fn whole_blocks_match_scalar_shifts_at_all_bit_boundaries() -> io::Result<()> {
        let value = 0x9acf3945u32;
        for shift in 0..=70 {
            for (op, want) in [
                (BlockLeft, value.checked_shl(shift).unwrap_or(0)),
                (BlockRight, value.checked_shr(shift).unwrap_or(0)),
                (BlockRotateLeft, value.rotate_left(shift)),
                (BlockRotateRight, value.rotate_right(shift)),
            ] {
                let s = Settings {
                    op,
                    operand: shift.to_string(),
                    ..Default::default()
                };
                assert_eq!(run(&s, &value.to_be_bytes())?, want.to_be_bytes());
            }
        }
        Ok(())
    }
    #[test]
    fn stride_carries_and_late_errors_across_slab_edges() -> io::Result<()> {
        let n = 262_144;
        let mut data = vec![0; n + 97];
        data[n - 1] = 1;
        data[n] = 128;
        let s = Settings {
            op: BlockLeft,
            ..Default::default()
        };
        assert_eq!(run(&s, &data)?[n - 1], 3);
        let s = Settings {
            op: BlockRight,
            ..Default::default()
        };
        assert_eq!(run(&s, &data)?[n], 192);
        let s = Settings {
            op: Assign,
            width: 8,
            skip: 3,
            step: "1".into(),
            keep_tail: true,
            ..Default::default()
        };
        for (i, p) in run(&s, &data)?.chunks(11).enumerate() {
            if p.len() >= 8 {
                assert_eq!(p[..8], (i as u64 + 1).to_le_bytes());
            }
        }
        data[n + 1] = 255;
        let plan = Settings::default().plan(0..data.len() as u64)?;
        let src = Snapshot::bytes(data);
        assert!(plan.preview(&src).is_ok());
        let err = plan
            .write(&src, &mut io::sink(), &mut |_, _| true)
            .unwrap_err();
        assert!(err.to_string().contains("0x40001"));
        assert_eq!(
            plan.write(&src, &mut io::sink(), &mut |n, _| n == 0)
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
        Ok(())
    }
}
