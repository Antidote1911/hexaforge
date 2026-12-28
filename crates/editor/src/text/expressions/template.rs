use hexaforge_core::language::tr;
use hexaforge_core::say;
use regex::bytes::{Captures, Regex};
use std::io;

#[derive(Clone, Copy)]
enum Case {
    Upper,
    Lower,
}
enum Part {
    Literal(Vec<u8>),
    Group(usize),
    Toggle(Option<Case>),
    Next(Case),
}
pub struct Template(Vec<Part>);

fn group(re: &Regex, name: &str) -> io::Result<Part> {
    let id = if name.bytes().all(|c| c.is_ascii_digit()) {
        name.parse::<usize>()
            .ok()
            .filter(|n| *n < re.captures_len())
    } else {
        re.capture_names().position(|v| v == Some(name))
    };
    id.map(Part::Group).ok_or_else(|| {
        io::Error::other(say!("Capture inconnue — {name}" => "Unknown capture — {name}"))
    })
}
impl Template {
    pub fn parse(re: &Regex, template: &str, unicode: bool) -> io::Result<Self> {
        let mut iter = template.chars().peekable();
        let mut parts = Vec::new();
        let mut literal = Vec::new();
        while let Some(c) = iter.next() {
            let part = match c {
                '$' => {
                    if iter.next_if_eq(&'$').is_some() {
                        literal.push(b'$');
                        continue;
                    }
                    let mut name = String::new();
                    if iter.next_if_eq(&'{').is_some() {
                        let mut closed = false;
                        for c in iter.by_ref() {
                            if c == '}' {
                                closed = true;
                                break;
                            }
                            name.push(c);
                        }
                        if !closed {
                            return Err(io::Error::other(tr("Accolade fermante manquante")));
                        }
                    } else {
                        let numeric = iter.peek().is_some_and(char::is_ascii_digit);
                        while let Some(c) = iter.next_if(|v| {
                            if numeric {
                                v.is_ascii_digit()
                            } else {
                                v.is_alphanumeric() || *v == '_'
                            }
                        }) {
                            name.push(c);
                        }
                    }
                    group(re, &name)?
                }
                '\\' => match iter
                    .next()
                    .ok_or_else(|| io::Error::other(tr("Échappement incomplet")))?
                {
                    'U' => Part::Toggle(Some(Case::Upper)),
                    'L' => Part::Toggle(Some(Case::Lower)),
                    'E' => Part::Toggle(None),
                    'u' => Part::Next(Case::Upper),
                    'l' => Part::Next(Case::Lower),
                    digit @ '0'..='9' => {
                        let mut name = digit.to_string();
                        while let Some(n) = iter.next_if(char::is_ascii_digit) {
                            name.push(n);
                        }
                        group(re, &name)?
                    }
                    'x' => {
                        let mut value = 0u8;
                        for _ in 0..2 {
                            let n = iter.next().and_then(|c| c.to_digit(16)).ok_or_else(|| {
                                io::Error::other(tr("Deux chiffres hexadécimaux attendus"))
                            })?;
                            value = (value << 4) | n as u8;
                        }
                        if unicode {
                            literal.extend_from_slice(
                                (value as char).encode_utf8(&mut [0; 4]).as_bytes(),
                            );
                        } else {
                            literal.push(value);
                        }
                        continue;
                    }
                    c => {
                        let b = match c {
                            'n' => b'\n',
                            'r' => b'\r',
                            't' => b'\t',
                            '\\' => b'\\',
                            '$' => b'$',
                            _ => {
                                return Err(io::Error::other(say!(
                                    "Échappement inconnu — \\{c}" => "Unknown escape — \\{c}"
                                )));
                            }
                        };
                        literal.push(b);
                        continue;
                    }
                },
                _ => {
                    literal.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
                    continue;
                }
            };
            if !literal.is_empty() {
                parts.push(Part::Literal(std::mem::take(&mut literal)));
            }
            parts.push(part);
        }
        if !literal.is_empty() {
            parts.push(Part::Literal(literal));
        }
        Ok(Self(parts))
    }
    pub fn expand(
        &self,
        captures: &Captures<'_>,
        unicode: bool,
        limit: usize,
    ) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut current = None;
        let mut next = None;
        for part in &self.0 {
            let bytes = match part {
                Part::Toggle(case) => {
                    current = *case;
                    next = None;
                    continue;
                }
                Part::Next(case) => {
                    next = Some(*case);
                    continue;
                }
                Part::Literal(b) => b.as_slice(),
                Part::Group(i) => captures.get(*i).map_or(&[][..], |c| c.as_bytes()),
            };
            if bytes.len() > limit.saturating_sub(out.len()) {
                return Err(super::large_output());
            }
            if current.is_none() && next.is_none() {
                out.extend_from_slice(bytes);
            } else if unicode {
                for c in std::str::from_utf8(bytes)
                    .map_err(io::Error::other)?
                    .chars()
                {
                    let mut buf = [0; 4];
                    let mut put =
                        |c: char| out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
                    match next.take().or(current) {
                        Some(Case::Upper) => c.to_uppercase().for_each(put),
                        Some(Case::Lower) => c.to_lowercase().for_each(put),
                        None => put(c),
                    }
                    if out.len() > limit {
                        return Err(super::large_output());
                    }
                }
            } else {
                for &b in bytes {
                    out.push(match next.take().or(current) {
                        Some(Case::Upper) => b.to_ascii_uppercase(),
                        Some(Case::Lower) => b.to_ascii_lowercase(),
                        None => b,
                    });
                }
            }
        }
        Ok(out)
    }
}
