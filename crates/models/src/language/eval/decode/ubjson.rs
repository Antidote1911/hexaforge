//! UBJSON uses network order. BJData adds unsigned widths and matrices,
//! and encodes the multi-byte words in little endian order.
use super::*;
use hexaforge_core::language::tr;

impl Reader<'_, '_> {
    fn ub_integer(&mut self, tag: u8, bj: bool) -> Result<i128> {
        match tag {
            b'i' => self.int(1, bj),
            b'I' => self.int(2, bj),
            b'l' => self.int(4, bj),
            b'L' => self.int(8, bj),
            b'U' => Ok(self.byte()?.into()),
            b'B' if bj => Ok(self.byte()?.into()),
            b'u' if bj => Ok(self.uint(2, true)?.into()),
            b'm' if bj => Ok(self.uint(4, true)?.into()),
            b'M' if bj => Ok(self.uint(8, true)?.into()),
            _ => Err(self.bad(tr("Entier UBJSON ou BJData attendu"))),
        }
    }
    fn ub_size(&mut self, bj: bool, tag: Option<u8>) -> Result<u64> {
        let marker = match tag {
            Some(t) => t,
            None => self.byte()?,
        };
        u64::try_from(self.ub_integer(marker, bj)?).map_err(|_| self.bad(tr("Taille négative")))
    }
    fn ub_kind(&mut self, bj: bool) -> Result<Option<u8>> {
        while self.eat(b'N') {}
        if !self.eat(b'$') {
            return Ok(None);
        }
        let marker = self.byte()?;
        let valid = if bj {
            b"BiUIlLumMhdDC".contains(&marker)
        } else {
            b"iUIlLdDCHSTFZ[{".contains(&marker)
        };
        if !valid {
            return Err(self.bad(tr("Type de collection incorrect")));
        }
        while self.eat(b'N') {}
        if self.peek() != Some(b'#') {
            return Err(self.bad(tr("Nombre d’éléments obligatoire après le type")));
        }
        Ok(Some(marker))
    }
    fn dimensions(&mut self, f: &mut Field) -> Result<u64> {
        let tag = self.ub_kind(true)?;
        let count = if self.eat(b'#') {
            Some(self.ub_size(true, None)?)
        } else {
            None
        };
        let mut dims = vec![];
        let mut size = 1u64;
        loop {
            if let Some(n) = count {
                if n == dims.len() as u64 {
                    break;
                }
            } else if self.eat(b']') {
                break;
            }
            if dims.len() >= 16 {
                return Err(self.limit(tr("Plus de 16 dimensions BJData")));
            }
            let n = self.ub_size(true, tag)?;
            size = size
                .checked_mul(n)
                .ok_or_else(|| self.limit(tr("Dimensions BJData trop grandes")))?;
            dims.push(n.to_string());
        }
        if dims.is_empty() {
            return Err(self.bad(tr("Dimensions BJData absentes")));
        }
        f.comment = format!("Dimensions · {}", dims.join(" × "));
        Ok(size)
    }
    fn ub_group(&mut self, f: &mut Field, depth: usize, object: bool, bj: bool) -> Result<()> {
        let tag = self.ub_kind(bj)?;
        let len = if !self.eat(b'#') {
            None
        } else if bj && !object && tag.is_some() && self.eat(b'[') {
            Some(self.dimensions(f)?)
        } else {
            Some(self.ub_size(bj, None)?)
        };
        let close = if object { b'}' } else { b']' };
        let wire = Wire::Ubjson { bj, tag };
        loop {
            if let Some(n) = len {
                if n == f.children.len() as u64 {
                    break;
                }
            } else {
                while self.eat(b'N') {}
                if self.eat(close) {
                    break;
                }
            }
            let key = if object {
                while self.eat(b'N') {}
                let n = self.ub_size(bj, None)?;
                Some(self.text(n)?.to_owned())
            } else {
                None
            };
            self.skip(wire);
            self.child(f, depth, key, wire)?;
        }
        container(f, object);
        Ok(())
    }
    pub(super) fn ubjson(
        &mut self,
        f: &mut Field,
        depth: usize,
        bj: bool,
        tag: Option<u8>,
    ) -> Result<()> {
        let marker = match tag {
            Some(t) => t,
            None => self.byte()?,
        };
        match marker {
            b'T' | b'F' => boolean(f, marker == b'T'),
            b'Z' => set(f, "null", "null"),
            b'h' if bj => self.float(f, 2, true)?,
            b'd' => self.float(f, 4, bj)?,
            b'D' => self.float(f, 8, bj)?,
            b'C' => {
                let b = self.byte()?;
                if !b.is_ascii() {
                    return Err(self.bad(tr("Caractère ASCII attendu")));
                }
                set(f, "string", char::from(b).to_string());
            }
            b'S' => {
                let n = self.ub_size(bj, None)?;
                set(f, "string", self.text(n)?);
            }
            b'H' => {
                let n = self.ub_size(bj, None)?;
                let raw = self.take(n)?;
                self.number(f, raw)?;
            }
            b'[' | b'{' => self.ub_group(f, depth, marker == b'{', bj)?,
            _ => integer(f, self.ub_integer(marker, bj)?),
        }
        Ok(())
    }
}
