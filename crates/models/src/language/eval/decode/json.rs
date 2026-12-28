use super::*;
use hexaforge_core::language::tr;

impl Reader<'_, '_> {
    fn json_string(&mut self) -> Result<String> {
        let start = self.pos;
        if !self.eat(b'"') {
            return Err(self.bad(tr("Chaîne JSON attendue")));
        }
        loop {
            match self.byte()? {
                b'"' => break,
                b'\\' => {
                    self.byte()?;
                }
                _ => {}
            }
            if self.pos - start > 6 * self.budget.limits.value_bytes.min(65536) + 1 {
                return Err(self.limit(tr("Chaîne JSON trop longue")));
            }
        }
        let value: String = serde_json::from_slice(&self.data[start..self.pos])
            .map_err(|_| self.bad(tr("Chaîne JSON invalide")))?;
        self.bound(value.len() as u64)?;
        Ok(value)
    }

    pub(super) fn number(&self, f: &mut Field, raw: &[u8]) -> Result<()> {
        self.bound(raw.len() as u64)?;
        let n: serde_json::Number = serde_json::from_slice(raw)
            .map_err(|_| self.bad(tr("Nombre invalide ou hors limites")))?;
        if let Some(i) = n.as_i64() {
            integer(f, i.into());
        } else if let Some(u) = n.as_u64() {
            integer(f, u.into());
        } else {
            // Preserve the exact decimal spelling, even beyond native integer precision.
            set(f, "double", std::str::from_utf8(raw).unwrap().to_owned());
        }
        Ok(())
    }

    pub(super) fn json(&mut self, f: &mut Field, depth: usize) -> Result<()> {
        match self.peek() {
            Some(b'{' | b'[') => {
                let object = self.byte()? == b'{';
                let close = if object { b'}' } else { b']' };
                self.skip(Wire::Json);
                if !self.eat(close) {
                    loop {
                        let key = if object {
                            let name = self.json_string()?;
                            self.skip(Wire::Json);
                            if !self.eat(b':') {
                                return Err(self.bad(tr("Séparateur de clé manquant")));
                            }
                            self.skip(Wire::Json);
                            Some(name)
                        } else {
                            None
                        };
                        self.child(f, depth, key, Wire::Json)?;
                        self.skip(Wire::Json);
                        if self.eat(close) {
                            break;
                        }
                        if !self.eat(b',') {
                            return Err(self.bad(tr("Virgule ou fin de collection attendue")));
                        }
                        self.skip(Wire::Json);
                    }
                }
                container(f, object);
            }
            Some(b'"') => set(f, "string", self.json_string()?),
            Some(b'-' | b'0'..=b'9') => {
                let start = self.pos;
                while matches!(
                    self.peek(),
                    Some(b'0'..=b'9' | b'-' | b'+' | b'.' | b'E' | b'e')
                ) {
                    self.pos += 1;
                }
                self.number(f, &self.data[start..self.pos])?;
            }
            Some(b't') if self.take(4)? == b"true" => boolean(f, true),
            Some(b'f') if self.take(5)? == b"false" => boolean(f, false),
            Some(b'n') if self.take(4)? == b"null" => set(f, "null", "null"),
            _ => return Err(self.bad(tr("Valeur JSON attendue"))),
        }
        Ok(())
    }
}
