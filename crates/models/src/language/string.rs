//! Binary Template strings keep their original code units, even if a UTF-8
//! sequence or a UTF-16 surrogate pair is invalid. Only the preview is lossy.
use super::{Error, Result};
use hexaforge_core::language::tr;

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Units {
    pub wide: bool,
    pub data: Vec<u16>,
}

impl Units {
    pub fn from_str(text: &str, wide: bool) -> Self {
        Self {
            wide,
            data: if wide {
                text.encode_utf16().collect()
            } else {
                text.bytes().map(u16::from).collect()
            },
        }
    }

    pub fn len(&self) -> usize {
        self.data
            .iter()
            .position(|&n| n == 0)
            .unwrap_or(self.data.len())
    }

    pub fn width(&self) -> usize {
        if self.wide { 2 } else { 1 }
    }

    pub fn string(&self) -> String {
        let data = &self.data[..self.len()];
        if self.wide {
            String::from_utf16_lossy(data)
        } else {
            let bytes = data.iter().map(|&v| v as u8).collect::<Vec<_>>();
            String::from_utf8_lossy(&bytes).into_owned()
        }
    }

    pub fn convert(mut self, wide: bool) -> Self {
        if self.wide != wide {
            return Self::from_str(&self.string(), wide);
        }
        self.data.truncate(self.len());
        self
    }

    pub fn literal(raw: &str, wide: bool, line: usize) -> Result<Self> {
        let mut chars = raw[1..raw.len() - 1].chars().peekable();
        let mut data = Vec::new();
        while let Some(c) = chars.next() {
            if c != '\\' {
                if wide {
                    data.extend_from_slice(c.encode_utf16(&mut [0; 2]));
                } else {
                    data.extend(c.encode_utf8(&mut [0; 4]).bytes().map(u16::from));
                }
                continue;
            }
            let unit = match chars.next() {
                Some('a') => 7,
                Some('b') => 8,
                Some('f') => 12,
                Some('n') => 10,
                Some('r') => 13,
                Some('t') => 9,
                Some('v') => 11,
                Some(c @ ('\\' | '\'' | '"' | '?')) => c as u16,
                Some(c @ ('0'..='7' | 'x')) => {
                    let hex = c == 'x';
                    let base = if hex { 16 } else { 8 };
                    let mut n = c.to_digit(base).unwrap_or(0);
                    if hex && !chars.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                        return Err(Error::new(
                            line,
                            tr("Chiffre hexadécimal attendu après \\x"),
                        ));
                    }
                    for _ in 0..2 {
                        let Some(d) = chars.peek().and_then(|c| c.to_digit(base)) else {
                            break;
                        };
                        n = base * n + d;
                        chars.next();
                    }
                    if !wide && n > 255 {
                        return Err(Error::new(
                            line,
                            tr("Échappement hors de la plage d’un octet"),
                        ));
                    }
                    n as u16
                }
                _ => return Err(Error::new(line, tr("Échappement de chaîne inconnu"))),
            };
            data.push(unit);
        }
        Ok(Self { wide, data })
    }
}
