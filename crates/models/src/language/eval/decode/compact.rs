//! CBOR and MessagePack use big endian words and byte-prefixed lengths.
use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;

impl Reader<'_, '_> {
    fn argument(&mut self, n: u8) -> Result<u64> {
        match n {
            0..=23 => Ok(n.into()),
            24..=27 => self.uint(1 << (n - 24), false),
            _ => Err(self.bad(tr("Argument CBOR réservé ou taille indéfinie interdite"))),
        }
    }
    fn cbor_string(&mut self, tag: u8) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        let indefinite = tag & 31 == 31;
        let mut count = 0u64;
        loop {
            let code = if indefinite {
                if self.eat(0xff) {
                    break;
                }
                let code = self.byte()?;
                if code >> 5 != tag >> 5 {
                    return Err(self.bad(tr("Type de fragment CBOR incorrect")));
                }
                code
            } else {
                tag
            };
            let n = self.argument(code & 31)?;
            self.bound((data.len() as u64).saturating_add(n))?;
            let part = self.take(n)?;
            if tag >> 5 == 3 && std::str::from_utf8(part).is_err() {
                return Err(self.bad(tr("Texte CBOR non UTF-8")));
            }
            data.extend_from_slice(part);
            if !indefinite {
                break;
            }
            count += 1;
            if count.is_multiple_of(1024) {
                self.budget.check(self.at.line, self.pos as u64)?;
            }
        }
        Ok(data)
    }
    fn cbor_text(&mut self, tag: u8) -> Result<String> {
        if tag >> 5 != 3 {
            return Err(self.bad(tr("Clé CBOR textuelle attendue")));
        }
        String::from_utf8(self.cbor_string(tag)?).map_err(|_| self.bad(tr("Texte CBOR non UTF-8")))
    }
    fn msgpack_text(&mut self, tag: u8) -> Result<&str> {
        let n = match tag {
            0xa0..=0xbf => (tag & 31).into(),
            0xd9..=0xdb => self.uint(1 << (tag - 0xd9), false)?,
            _ => return Err(self.bad(tr("Clé MessagePack textuelle attendue"))),
        };
        self.text(n)
    }
    fn compact_group(
        &mut self,
        f: &mut Field,
        depth: usize,
        object: bool,
        n: Option<u64>,
        kind: Wire,
    ) -> Result<()> {
        loop {
            if let Some(size) = n {
                if f.children.len() as u64 == size {
                    break;
                }
            } else if self.eat(0xff) {
                break;
            }
            let key = if object {
                let tag = self.byte()?;
                Some(if matches!(kind, Wire::Cbor) {
                    self.cbor_text(tag)?
                } else {
                    self.msgpack_text(tag)?.into()
                })
            } else {
                None
            };
            self.child(f, depth, key, kind)?;
        }
        container(f, object);
        Ok(())
    }
    pub(super) fn cbor(&mut self, f: &mut Field, depth: usize) -> Result<()> {
        let mut tag = self.byte()?;
        let mut tags = vec![];
        while tag >> 5 == 6 {
            if tags.len() >= 16 {
                return Err(self.limit(tr("Plus de 16 étiquettes CBOR")));
            }
            tags.push(self.argument(tag & 31)?.to_string());
            tag = self.byte()?;
        }
        if !tags.is_empty() {
            f.comment = format!("CBOR · {}", tags.join(", "));
        }
        let info = tag & 31;
        match tag >> 5 {
            0 => integer(f, self.argument(info)?.into()),
            1 => integer(f, -1 - i128::from(self.argument(info)?)),
            2 => binary(f, &self.cbor_string(tag)?),
            3 => set(f, "string", self.cbor_text(tag)?),
            4 | 5 => {
                let len = if info == 31 {
                    None
                } else {
                    Some(self.argument(info)?)
                };
                self.compact_group(f, depth, tag >> 5 == 5, len, Wire::Cbor)?;
            }
            _ => match info {
                20 | 21 => boolean(f, info == 21),
                22 => set(f, "null", "null"),
                23 => set(f, "undefined", "undefined"),
                25..=27 => self.float(f, 1 << (info - 24), false)?,
                0..=19 => set(f, "simple", info.to_string()),
                24 => {
                    let n = self.byte()?;
                    if n < 32 {
                        return Err(self.bad(tr("Valeur simple CBOR invalide")));
                    }
                    set(f, "simple", n.to_string());
                }
                _ => return Err(self.bad(tr("Valeur CBOR réservée ou fin inattendue"))),
            },
        }
        Ok(())
    }
    pub(super) fn msgpack(&mut self, f: &mut Field, depth: usize) -> Result<()> {
        let tag = self.byte()?;
        match tag {
            0..=0x7f => integer(f, tag.into()),
            0x80..=0x9f | 0xdc..=0xdf => {
                let len = if tag < 0xa0 {
                    (tag & 15).into()
                } else {
                    self.uint(2 << (tag & 1), false)?
                };
                let object = !(0x90..0xde).contains(&tag);
                self.compact_group(f, depth, object, Some(len), Wire::Msgpack)?;
            }
            0xa0..=0xbf | 0xd9..=0xdb => set(f, "string", self.msgpack_text(tag)?),
            0xc0 => set(f, "null", "null"),
            0xc1 => return Err(self.bad(tr("Marqueur MessagePack réservé"))),
            0xc2..=0xc3 => boolean(f, tag == 0xc3),
            0xc4..=0xc9 | 0xd4..=0xd8 => {
                let n = if tag >= 0xd4 {
                    1 << (tag - 0xd4)
                } else {
                    self.uint(1 << ((tag - 0xc4) % 3), false)?
                };
                if tag >= 0xc7 {
                    f.comment = say!("Extension MessagePack · {}" => "MessagePack extension · {}", self.byte()? as i8);
                }
                binary(f, self.take(n)?);
            }
            0xca..=0xcb => self.float(f, 4 << (tag & 1), false)?,
            0xcc..=0xcf => integer(f, self.uint(1 << (tag - 0xcc), false)?.into()),
            0xd0..=0xd3 => integer(f, self.int(1 << (tag - 0xd0), false)?),
            0xe0..=0xff => integer(f, (tag as i8).into()),
        }
        Ok(())
    }
}
