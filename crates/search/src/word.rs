/// A word comprises Unicode letters and numbers and the underscore. An
/// incomplete or invalid encoding at a boundary is treated as a separator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8,
    Latin1,
    Legacy(hexaforge_core::charset::Page),
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    fn adjacent(self, bytes: &[u8], before: bool) -> Option<char> {
        match self {
            Self::Legacy(page) => {
                if before {
                    (1..=bytes.len().min(4))
                        .rev()
                        .find_map(|n| page.decode(&bytes[bytes.len() - n..]))
                } else {
                    page.decode(bytes.get(..page.width(*bytes.first()?, bytes.get(1).copied()))?)
                }
            }
            Self::Latin1 => Some(char::from(*if before {
                bytes.last()?
            } else {
                bytes.first()?
            })),
            Self::Utf8 => {
                for n in 1..=4.min(bytes.len()) {
                    let chars = if before {
                        &bytes[bytes.len() - n..]
                    } else {
                        &bytes[..n]
                    };
                    if let Ok(s) = std::str::from_utf8(chars) {
                        return s.chars().next();
                    }
                }
                None
            }
            Self::Utf16Le | Self::Utf16Be => {
                let read = |b: &[u8]| {
                    if self == Self::Utf16Le {
                        u16::from_le_bytes([b[0], b[1]])
                    } else {
                        u16::from_be_bytes([b[0], b[1]])
                    }
                };
                if before {
                    let mut iter = bytes.rchunks_exact(2).map(read);
                    let end = iter.next()?;
                    if (0xdc00..=0xdfff).contains(&end) {
                        char::decode_utf16([iter.next()?, end]).next()?.ok()
                    } else {
                        char::from_u32(end.into())
                    }
                } else {
                    char::decode_utf16(bytes.as_chunks::<2>().0.iter().map(|b| read(b)))
                        .next()?
                        .ok()
                }
            }
        }
    }
    pub(super) fn boundaries(self, left: &[u8], right: &[u8]) -> bool {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        !self.adjacent(left, true).is_some_and(word)
            && !self.adjacent(right, false).is_some_and(word)
    }
}
