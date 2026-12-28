use super::*;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::text::Encoding;

pub(in crate::language) struct Pragmas {
    pub endian: Option<bool>,
    pub bit_order: Option<bool>,
    pub encoding: Option<Encoding>,
    pub depth: usize,
    pub fields: usize,
    pub array: u64,
    pub loops: u64,
}
impl Default for Pragmas {
    fn default() -> Self {
        Self {
            endian: None,
            bit_order: None,
            encoding: None,
            depth: usize::MAX,
            fields: usize::MAX,
            array: u64::MAX,
            loops: u64::MAX,
        }
    }
}

pub(in crate::language) struct BitOrder {
    pub most_first: bool,
    pub size: usize,
}

fn encoding(label: &str) -> Option<Encoding> {
    use hexaforge_core::charset::Page;
    fn key(s: &str) -> String {
        s.chars()
            .filter(|c| !matches!(c, '-' | '_' | ' '))
            .map(|c| c.to_ascii_lowercase())
            .collect()
    }
    let label = key(label);
    match label.as_str() {
        "latin1" => Some(Encoding::Latin1),
        "usascii" => Some(Encoding::Ascii),
        "ebcdic" | "ibm037" | "cp037" => Some(Encoding::Legacy(Page::Ebcdic)),
        "cp437" => Some(Encoding::Legacy(Page::Dos)),
        "cp850" => Some(Encoding::Legacy(Page::DosLatin)),
        _ => Encoding::ALL.into_iter().find(|e| {
            e.name().split(" · ").any(|name| {
                let name = key(name);
                name == label
                    || name
                        .strip_prefix("windows")
                        .is_some_and(|n| label.strip_prefix("cp") == Some(n))
            })
        }),
    }
}

impl Parser<'_> {
    pub(super) fn pragma(&mut self, settings: &mut Pragmas) -> Result<()> {
        let line = self.token().line;
        self.expect("#")?;
        self.expect("pragma")?;
        let kind = self.identifier()?;
        if self.token().line != line || self.peek().is_empty() {
            return Err(Error::new(
                line,
                say!("Valeur manquante pour #pragma {kind}" => "Missing value for #pragma {kind}"),
            ));
        }
        let invalid = || {
            Error::new(
                line,
                say!("Valeur invalide pour #pragma {kind}" => "Invalid value for #pragma {kind}"),
            )
        };
        match kind.as_str() {
            "endian" => {
                settings.endian = Some(match self.peek() {
                    "big" => true,
                    "little" => false,
                    "native" => cfg!(target_endian = "big"),
                    _ => return Err(invalid()),
                });
                self.i += 1;
            }
            "bitfield_order" => {
                settings.bit_order = Some(match self.peek() {
                    "left_to_right" | "most_to_least_significant" => true,
                    "right_to_left" | "least_to_most_significant" => false,
                    _ => return Err(invalid()),
                });
                self.i += 1;
            }
            "encoding" => {
                let mut name = String::new();
                while self.token().line == line && !self.peek().is_empty() {
                    name.push_str(self.peek());
                    if name.len() > 128 {
                        return Err(invalid());
                    }
                    self.i += 1;
                }
                let name = name
                    .strip_prefix('"')
                    .and_then(|n| n.strip_suffix('"'))
                    .unwrap_or(&name);
                settings.encoding = Some(encoding(name).ok_or_else(|| {
                    Error::new(
                        line,
                        say!("Encodage inconnu · {name}" => "Unknown encoding · {name}"),
                    )
                })?);
            }
            "eval_depth" | "array_limit" | "pattern_limit" | "loop_limit" => {
                let n = self.number().map_err(|_| invalid())?;
                // Zero removes the model's limit. The host still applies its own budgets.
                let n = if n == 0 { u64::MAX } else { n };
                let bound = usize::try_from(n).unwrap_or(usize::MAX);
                match kind.as_str() {
                    "eval_depth" => settings.depth = bound,
                    "array_limit" => settings.array = n,
                    "pattern_limit" => settings.fields = bound,
                    _ => settings.loops = n,
                }
            }
            _ => {
                return Err(Error::new(
                    line,
                    say!("Directive #pragma inconnue · {kind}" => "Unknown #pragma directive · {kind}"),
                ));
            }
        }
        if self.token().line == line && !self.peek().is_empty() {
            return Err(invalid());
        }
        Ok(())
    }

    pub(super) fn bit_order(&mut self, bits: &[Bit]) -> Result<Option<BitOrder>> {
        if !self.eat("[") {
            return Ok(None);
        }
        let line = self.token().line;
        self.expect("[")?;
        self.expect("bitfield_order")?;
        self.expect("(")?;
        let most_first = match self.number()? {
            0 => true,
            1 => false,
            _ => return Err(Error::new(line, tr("Ordre des bits attendu · 0 ou 1"))),
        };
        self.expect(",")?;
        let size = usize::try_from(self.number()?)
            .map_err(|_| Error::new(line, tr("Taille du champ de bits excessive")))?;
        if size < bits.iter().map(|b| b.width).sum() {
            return Err(Error::new(line, tr("Taille du champ de bits insuffisante")));
        }
        self.expect(")")?;
        self.expect("]")?;
        self.expect("]")?;
        Ok(Some(BitOrder { most_first, size }))
    }
}
