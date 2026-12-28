//! Symbolic 010 identifiers. The numeric values are private to this profile,
//! independent of both a system code page and the order in the editor menu.
use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::{charset::Page::*, ebcdic};
use hexaforge_editor::{
    lines::Layout,
    text::{
        Decoder,
        Encoding::{self, *},
    },
};

const CHARSETS: &[(&str, Option<Encoding>)] = &[
    ("ASCII", Some(Ascii)),
    ("ANSI", Some(Legacy(Ansi))),
    ("OEM", Some(Legacy(Dos))),
    ("EBCDIC", Some(Legacy(Ebcdic))),
    ("UNICODE", None),
    ("MAC", Some(Legacy(Mac))),
    ("ARABIC", Some(Legacy(Arabic))),
    ("BALTIC", Some(Legacy(Baltic))),
    ("CHINESE_S", Some(Legacy(Gbk))),
    ("CHINESE_T", Some(Legacy(Big5))),
    ("CYRILLIC", Some(Legacy(Cyrillic))),
    ("EASTEUROPE", Some(Legacy(Central))),
    ("GREEK", Some(Legacy(Greek))),
    ("HEBREW", Some(Legacy(Hebrew))),
    ("JAPANESE", Some(Legacy(ShiftJis))),
    ("KOREAN_J", None),
    ("KOREAN_W", Some(Legacy(Korean))),
    ("THAI", Some(Legacy(Thai))),
    ("TURKISH", Some(Legacy(TurkishWin))),
    ("VIETNAMESE", Some(Legacy(Vietnamese))),
    ("UTF8", Some(Utf8)),
    ("ARABIC_ISO", Some(Legacy(ArabicIso))),
    ("BALTIC_ISO", Some(Legacy(BalticIso))),
    ("CYRILLIC_KOI8R", Some(Legacy(Koi8R))),
    ("CYRILLIC_KOI8U", Some(Legacy(Koi8U))),
    ("CYRILLIC_ISO", Some(Legacy(CyrillicIso))),
    ("EASTEUROPE_ISO", Some(Legacy(CentralIso))),
    ("GREEK_ISO", Some(Legacy(GreekIso))),
    ("HEBREW_ISO", Some(Legacy(HebrewIso))),
    ("JAPANESE_EUCJP", Some(Legacy(EucJp))),
    ("TURKISH_ISO", Some(Legacy(TurkishIso))),
    ("LATIN1", Some(Latin1)),
    ("IBM850", Some(Legacy(DosLatin))),
    ("GB18030", Some(Legacy(Gb18030))),
    ("TIS620", Some(Legacy(Tis620))),
    ("BALTIC4", Some(Legacy(Baltic4))),
];

pub(in super::super) fn constant(name: &str) -> Option<i128> {
    let name = name.strip_prefix("CHARSET_")?;
    CHARSETS
        .iter()
        .position(|(id, _)| name == *id)
        .map(|id| id as i128)
}

pub(super) fn current(layout: Option<Layout>) -> i128 {
    let enc = layout.map_or(Ascii, |l| l.encoding);
    match enc {
        Utf16Le | Utf16Be | Utf32Le | Utf32Be => constant("CHARSET_UNICODE").unwrap(),
        _ => CHARSETS
            .iter()
            .position(|(_, e)| *e == Some(enc))
            .map_or(-1, |id| id as i128),
    }
}

pub(super) fn interface(layout: Option<Layout>) -> &'static str {
    match layout.map(|l| l.encoding) {
        None => "Hex",
        Some(Utf16Le | Utf16Be | Utf32Le | Utf32Be) => "Unicode",
        Some(_) => "Text",
    }
}

pub(super) fn byte_encoding(id: i128, big: bool, line: usize) -> Result<Encoding> {
    if Some(id) == constant("CHARSET_UNICODE") {
        return Ok(if big { Utf16Be } else { Utf16Le });
    }
    encoding(id, line)
}

fn encoding(id: i128, line: usize) -> Result<Encoding> {
    match usize::try_from(id).ok().and_then(|i| CHARSETS.get(i)) {
        Some((_, Some(enc))) => Ok(*enc),
        Some(("UNICODE", _)) => Err(Error::new(
            line,
            tr("Utilisez StringToWString ou WStringToString pour UTF-16"),
        )),
        _ => Err(Error::new(
            line,
            tr("Jeu de caractères indisponible pour ConvertString"),
        )),
    }
}

impl Engine<'_, '_> {
    pub(super) fn convert_string(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Units> {
        let [source, from, to] = args else {
            return Err(Error::new(
                at.line,
                tr("ConvertString attend une chaîne et deux jeux de caractères"),
            ));
        };
        let source = self.string_value(source, parent, at)?;
        if source.wide {
            return Err(Error::new(
                at.line,
                tr("Chaîne d’octets attendue pour ConvertString"),
            ));
        }
        let from = encoding(self.calculate(from, parent, at)?, at.line)?;
        let to = encoding(self.calculate(to, parent, at)?, at.line)?;
        let n = source.len();
        self.budget.charge(at.line, n * 9)?;
        let bytes = Snapshot::bytes(source.data.into_iter().take(n).map(|b| b as u8).collect());
        let error = |e: std::io::Error| Error::data(at.line, format!("ConvertString · {e}"));
        let mut reader = Decoder::new(&bytes, 0..n as u64, from).map_err(error)?;
        let mut text = String::new();
        while let Some(c) = reader.character().map_err(error)? {
            if text.len().is_multiple_of(256) {
                self.tick(at)?;
            }
            text.push(c);
        }
        let bytes = to.bytes(&text).map_err(error)?;
        Ok(Units {
            wide: false,
            data: bytes.into_iter().map(u16::from).collect(),
        })
    }

    pub(super) fn convert_characters(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        if matches!(name, "ConvertASCIIToEBCDIC" | "ConvertEBCDICToASCII") {
            let [value] = args else {
                return Err(bad());
            };
            let b = u8::try_from(self.calculate(value, parent, at)?).map_err(|_| bad())?;
            return Ok(if name == "ConvertASCIIToEBCDIC" {
                ebcdic::encode(b.into()).ok_or_else(bad)?.into()
            } else {
                u32::from(ebcdic::decode(b)).into()
            });
        }
        let [len, source, dest, options @ ..] = args else {
            return Err(bad());
        };
        let words = name.ends_with('W');
        let encode = name.starts_with("ConvertASCII");
        let n = usize::try_from(self.calculate(len, parent, at)?)
            .ok()
            .filter(|&n| n <= self.budget.limits.value_bytes.min(65536) / 2)
            .ok_or_else(bad)?;
        self.budget.charge(at.line, n * 8)?;
        let mut input = if words && !encode {
            let mut input = self.string_value(source, parent, at)?;
            if !input.wide || input.data.len() < n {
                return Err(bad());
            }
            input.data.truncate(n);
            input.data
        } else {
            let count = if encode { n } else { n * 2 };
            self.byte_buffer(source, parent, at)?
                .prefix(count, at)?
                .into_iter()
                .map(u16::from)
                .collect()
        };
        let big = match options {
            [] => false,
            [value] if !words => self.calculate(value, parent, at)? != 0,
            _ => return Err(bad()),
        };
        if !words {
            if encode {
                input = input
                    .into_iter()
                    .flat_map(|u| if big { [0, u] } else { [u, 0] })
                    .collect();
            } else {
                input = input
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|p| {
                        if big {
                            p[0] << 8 | p[1]
                        } else {
                            p[1] << 8 | p[0]
                        }
                    })
                    .collect();
            }
        }
        if !encode && input.iter().any(|&v| v > 255) {
            return Err(Error::data(at.line, tr("Caractère sur plus d’un octet")));
        }
        self.write_prefix(
            dest,
            Units {
                wide: words && encode,
                data: input,
            },
            at,
        )?;
        Ok(0)
    }
}
