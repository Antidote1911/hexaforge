use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl<'a> Reader<'a, '_> {
    fn bson_len(&mut self) -> Result<usize> {
        usize::try_from(self.int(4, true)?).map_err(|_| self.bad(tr("Longueur BSON négative")))
    }
    fn cstring(&mut self) -> Result<&'a str> {
        let len = self.data[self.pos..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| self.bad(tr("Nom BSON non terminé")))?;
        let text = self.text(len as u64)?;
        self.pos += 1;
        Ok(text)
    }
    fn bson_string(&mut self) -> Result<&'a str> {
        let n = self
            .bson_len()?
            .checked_sub(1)
            .ok_or_else(|| self.bad(tr("Longueur BSON nulle")))?;
        let text = self.text(n as u64)?;
        if !self.eat(0) {
            return Err(self.bad(tr("Chaîne BSON non terminée")));
        }
        Ok(text)
    }
    pub(super) fn bson(&mut self, f: &mut Field, depth: usize, tag: u8) -> Result<()> {
        match tag {
            1 => self.float(f, 8, true)?,
            2 | 13 | 14 => set(f, "string", self.bson_string()?),
            3 | 4 => {
                let start = self.pos;
                let len = self.bson_len()?;
                if len < 5 || len > self.data.len() - start {
                    return Err(self.bad(tr("Taille de document BSON incorrecte")));
                }
                let outer = self.data;
                self.data = &outer[..start + len];
                loop {
                    let child = self.byte()?;
                    if child == 0 {
                        break;
                    }
                    let name = self.cstring()?;
                    let key = if tag == 4 {
                        if name != f.children.len().to_string() {
                            return Err(self.bad(tr("Indice BSON incorrect")));
                        }
                        None
                    } else {
                        Some(name.to_owned())
                    };
                    self.child(f, depth, key, Wire::Bson(child))?;
                }
                if self.pos != self.data.len() {
                    return Err(self.bad(tr("Fin de document BSON prématurée")));
                }
                self.data = outer;
                container(f, tag == 3);
            }
            5 => {
                let mut len = self.bson_len()?;
                let subtype = self.byte()?;
                if subtype == 2 {
                    let inner = self.bson_len()?;
                    if len.checked_sub(4) != Some(inner) {
                        return Err(self.bad(tr("Longueurs de bloc BSON incohérentes")));
                    }
                    len = inner;
                }
                binary(f, self.take(len as u64)?);
                f.comment =
                    say!("Sous-type BSON · 0x{subtype:02X}" => "BSON subtype · 0x{subtype:02X}");
            }
            6 => set(f, "undefined", "undefined"),
            7 | 19 => {
                binary(f, self.take(if tag == 7 { 12 } else { 16 })?);
                f.type_name = if tag == 7 { "ObjectId" } else { "Decimal128" }.into();
            }
            8 => match self.byte()? {
                b @ 0..=1 => boolean(f, b == 1),
                _ => return Err(self.bad(tr("Booléen BSON invalide"))),
            },
            9 | 18 => {
                integer(f, self.int(8, true)?);
                if tag == 9 {
                    f.type_name = "UTC (ms)".into();
                }
            }
            10 => set(f, "null", "null"),
            11 => {
                let pattern = self.cstring()?;
                let flags = self.cstring()?;
                set(f, "regex", format!("/{pattern}/{flags}"));
            }
            12 => {
                let namespace = self.bson_string()?;
                binary(f, self.take(12)?);
                f.type_name = "DBPointer".into();
                f.comment = namespace.to_owned();
            }
            15 => {
                let start = self.pos;
                let len = self.bson_len()?;
                if len > self.data.len() - start {
                    return Err(self.bad(tr("Bloc de code BSON tronqué")));
                }
                self.child(f, depth, Some("code".into()), Wire::Bson(13))?;
                self.child(f, depth, Some("scope".into()), Wire::Bson(3))?;
                if self.pos != start + len {
                    return Err(self.bad(tr("Longueur de code BSON incorrecte")));
                }
                container(f, true);
            }
            16 => integer(f, self.int(4, true)?),
            17 => integer(f, self.uint(8, true)?.into()),
            127 => set(f, "MaxKey", "MaxKey"),
            255 => set(f, "MinKey", "MinKey"),
            _ => return Err(self.bad(tr("Type BSON inconnu"))),
        }
        Ok(())
    }
}
