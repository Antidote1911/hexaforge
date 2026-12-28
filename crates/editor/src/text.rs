//! Conversion stricte de plages de texte sans dépendre de la taille des pages.
pub mod cleanup;
pub mod expressions;
pub mod filter;
pub mod occurrences;
pub mod rewrite;
pub mod strings;
pub mod table;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::{Snapshot, charset::Page};
use std::{
    io::{self, Write},
    ops::Range,
};

const PAGE: usize = 64 * 1024;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Encoding {
    Ascii,
    Latin1,
    Legacy(Page),
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
}
use Encoding::*;
impl Encoding {
    pub const ALL: [Self; 7 + Page::ALL.len()] = {
        let base = [Utf8, Utf16Le, Utf16Be, Utf32Le, Utf32Be, Ascii, Latin1];
        let mut a = [Utf8; 7 + Page::ALL.len()];
        let mut i = 0;
        while i < a.len() {
            a[i] = if i < base.len() {
                base[i]
            } else {
                Legacy(Page::ALL[i - base.len()])
            };
            i += 1;
        }
        a
    };
    pub fn name(self) -> &'static str {
        match self {
            Legacy(p) => p.name(),
            Ascii => "ASCII",
            Latin1 => "ISO-8859-1",
            Utf8 => "UTF-8",
            Utf16Le => "UTF-16 LE",
            Utf16Be => "UTF-16 BE",
            Utf32Le => "UTF-32 LE",
            Utf32Be => "UTF-32 BE",
        }
    }
    pub fn bom(self) -> &'static [u8] {
        match self {
            Ascii | Latin1 | Legacy(_) => &[],
            Utf8 => b"\xEF\xBB\xBF",
            Utf16Le => b"\xFF\xFE",
            Utf16Be => b"\xFE\xFF",
            Utf32Le => b"\xFF\xFE\x00\x00",
            Utf32Be => b"\x00\x00\xFE\xFF",
        }
    }
    pub fn detect(prefix: &[u8]) -> Option<Self> {
        [Utf32Le, Utf32Be, Utf8, Utf16Le, Utf16Be]
            .into_iter()
            .find(|f| prefix.starts_with(f.bom()))
    }
    pub fn bytes(self, text: &str) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::with_capacity(text.len());
        let mut buf = [0; 4];
        for c in text.chars() {
            let n = self.encode(c, &mut buf).ok_or_else(|| {
                io::Error::other(say!(
                    "U+{:04X} ne peut pas être écrit en {}" => "U+{:04X} cannot be written in {}",
                    c as u32,
                    self.name()
                ))
            })?;
            bytes.extend_from_slice(&buf[..n]);
        }
        Ok(bytes)
    }
    fn encode(self, c: char, buf: &mut [u8; 4]) -> Option<usize> {
        match self {
            Ascii | Latin1 => {
                if c as u32 > if self == Ascii { 127 } else { 255 } {
                    return None;
                }
                buf[0] = c as u8;
                Some(1)
            }
            Legacy(p) => p.encode(c, buf),
            Utf8 => Some(c.encode_utf8(buf).len()),
            Utf16Le | Utf16Be => {
                let mut units = [0; 2];
                let units = c.encode_utf16(&mut units);
                for (u, pair) in units.iter().zip(buf.as_chunks_mut::<2>().0.iter_mut()) {
                    let bytes = if self == Utf16Le {
                        u.to_le_bytes()
                    } else {
                        u.to_be_bytes()
                    };
                    pair.copy_from_slice(&bytes);
                }
                Some(units.len() * 2)
            }
            Utf32Le | Utf32Be => {
                *buf = if self == Utf32Le {
                    (c as u32).to_le_bytes()
                } else {
                    (c as u32).to_be_bytes()
                };
                Some(4)
            }
        }
    }
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Bom {
    #[default]
    Keep,
    Add,
    Remove,
}
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Ending {
    #[default]
    Keep,
    CrLf,
    Cr,
    Lf,
    Nel,
}

fn invalid(at: u64, description: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("0x{at:X} — {description}"),
    )
}

pub struct Decoder<'a> {
    source: &'a Snapshot,
    encoding: Encoding,
    end: u64,
    pos: u64,
    buf: Vec<u8>,
    index: usize,
}
impl<'a> Decoder<'a> {
    pub fn new(source: &'a Snapshot, range: Range<u64>, encoding: Encoding) -> io::Result<Self> {
        if range.start > range.end || range.end > source.len() {
            return Err(io::Error::other(tr("Plage de texte invalide")));
        }
        Ok(Self {
            source,
            encoding,
            end: range.end,
            pos: range.start,
            buf: Vec::new(),
            index: 0,
        })
    }
    pub fn position(&self) -> u64 {
        self.pos
    }
    fn byte(&mut self, at: u64) -> io::Result<u8> {
        if self.index == self.buf.len() {
            let n = (self.end - self.pos).min(PAGE as u64) as usize;
            if n == 0 {
                return Err(invalid(at, tr("Caractère tronqué en fin de plage")));
            }
            self.buf.resize(n, 0);
            self.source.read(self.pos, &mut self.buf)?;
            self.index = 0;
        }
        let b = self.buf[self.index];
        self.index += 1;
        self.pos += 1;
        Ok(b)
    }
    fn unit(&mut self, at: u64) -> io::Result<u16> {
        let pair = [self.byte(at)?, self.byte(at)?];
        Ok(if self.encoding == Utf16Le {
            u16::from_le_bytes(pair)
        } else {
            u16::from_be_bytes(pair)
        })
    }
    /// En affichage, une séquence invalide occupe une seule unité de code.
    /// Les opérations de conversion utilisent la méthode stricte.
    pub fn display_char(&mut self) -> io::Result<Option<char>> {
        let at = self.pos;
        match self.character() {
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                let width = match self.encoding {
                    Utf16Le | Utf16Be => 2,
                    Utf32Le | Utf32Be => 4,
                    _ => 1,
                };
                let next = at.saturating_add(width).min(self.end);
                let back = (self.pos - next) as usize;
                if back <= self.index {
                    self.index -= back;
                } else {
                    self.buf.clear();
                    self.index = 0;
                }
                self.pos = next;
                Ok(Some(char::REPLACEMENT_CHARACTER))
            }
            result => result,
        }
    }
    pub fn character(&mut self) -> io::Result<Option<char>> {
        let at = self.pos;
        if at == self.end {
            return Ok(None);
        }
        let c = match self.encoding {
            Legacy(page) => {
                let mut bytes = [0; 4];
                bytes[0] = self.byte(at)?;
                let initial = page.width(bytes[0], None);
                for b in &mut bytes[1..initial] {
                    *b = self.byte(at)?;
                }
                let width = page.width(bytes[0], Some(bytes[1]));
                for b in &mut bytes[initial..width] {
                    *b = self.byte(at)?;
                }
                page.decode(&bytes[..width]).ok_or_else(|| {
                    invalid(
                        at,
                        &say!("Suite invalide en {}" => "Invalid {} sequence", page.name()),
                    )
                })?
            }
            Ascii | Latin1 => {
                let b = self.byte(at)?;
                if self.encoding == Ascii && b >= 128 {
                    return Err(invalid(at, tr("Octet hors ASCII")));
                }
                b as char
            }
            Utf8 => {
                let first = self.byte(at)?;
                if first < 128 {
                    return Ok(Some(first as char));
                }
                let bad = || invalid(at, tr("Suite UTF-8 invalide"));
                let n = match first {
                    0xC2..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF4 => 4,
                    _ => return Err(bad()),
                };
                let mut buf = [first; 4];
                for b in &mut buf[1..n] {
                    *b = self.byte(at)?;
                }
                std::str::from_utf8(&buf[..n])
                    .ok()
                    .and_then(|v| v.chars().next())
                    .ok_or_else(bad)?
            }
            Utf16Le | Utf16Be => {
                let first = self.unit(at)?;
                let second = if (0xd800..=0xdbff).contains(&first) {
                    Some(self.unit(at)?)
                } else {
                    None
                };
                char::decode_utf16(std::iter::once(first).chain(second))
                    .next()
                    .unwrap()
                    .map_err(|_| invalid(at, tr("Suite UTF-16 invalide")))?
            }
            Utf32Le | Utf32Be => {
                let bytes = [
                    self.byte(at)?,
                    self.byte(at)?,
                    self.byte(at)?,
                    self.byte(at)?,
                ];
                let code = if self.encoding == Utf32Le {
                    u32::from_le_bytes(bytes)
                } else {
                    u32::from_be_bytes(bytes)
                };
                char::from_u32(code)
                    .ok_or_else(|| invalid(at, tr("Point de code UTF-32 invalide")))?
            }
        };
        Ok(Some(c))
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conversion {
    pub from: Encoding,
    pub to: Encoding,
    pub bom: Bom,
    pub ending: Ending,
    pub replace: Option<char>,
}
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Stats {
    pub before: String,
    pub after: String,
    pub crlf: u64,
    pub cr: u64,
    pub lf: u64,
    pub nel: u64,
    pub replacements: u64,
    pub input_bom: bool,
    pub output_bom: bool,
    pub bytes: u64,
    pub sample: Vec<u8>,
}

struct Writer<'a> {
    out: &'a mut dyn Write,
    settings: Conversion,
    stats: Stats,
    buf: Vec<u8>,
}
fn sample(s: &mut String, c: char) {
    if s.len() < 210 {
        match c {
            '\r' => s.push_str("\\r"),
            '\n' => s.push_str("\\n"),
            '\u{85}' => s.push_str("\\u0085"),
            '\t' => s.push_str("\\t"),
            '\0' => s.push_str("\\0"),
            _ if c.is_control() => s.extend(c.escape_unicode()),
            _ => s.push(c),
        }
    }
}
impl Writer<'_> {
    fn emit(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stats.bytes = self
            .stats
            .bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| io::Error::other(tr("Texte converti trop grand")))?;
        if self.stats.sample.len() < 32 {
            self.stats
                .sample
                .extend_from_slice(&bytes[..bytes.len().min(32 - self.stats.sample.len())]);
        }
        self.buf.extend_from_slice(bytes);
        if self.buf.len() >= PAGE {
            self.out.write_all(&self.buf)?;
            self.buf.clear();
        }
        Ok(())
    }
    fn put(&mut self, mut c: char, at: u64) -> io::Result<()> {
        let mut buf = [0; 4];
        let to = self.settings.to;
        let n = if let Some(n) = to.encode(c, &mut buf) {
            n
        } else {
            let Some(replacement) = self.settings.replace else {
                return Err(invalid(
                    at,
                    &say!("U+{:04X} ne peut pas être écrit en {}" => "U+{:04X} cannot be written in {}", c as u32, to.name()),
                ));
            };
            c = replacement;
            self.stats.replacements += 1;
            to.encode(c, &mut buf)
                .ok_or_else(|| invalid(at, tr("Caractère de remplacement incompatible")))?
        };
        sample(&mut self.stats.after, c);
        self.emit(&buf[..n])
    }
    fn line(&mut self, ending: Ending, at: u64) -> io::Result<()> {
        match ending {
            Ending::CrLf => self.stats.crlf += 1,
            Ending::Cr => self.stats.cr += 1,
            Ending::Lf => self.stats.lf += 1,
            Ending::Nel => self.stats.nel += 1,
            Ending::Keep => unreachable!(),
        }
        match if self.settings.ending == Ending::Keep {
            ending
        } else {
            self.settings.ending
        } {
            Ending::CrLf => {
                self.put('\r', at)?;
                self.put('\n', at)
            }
            Ending::Cr => self.put('\r', at),
            Ending::Lf => self.put('\n', at),
            Ending::Nel => self.put('\u{85}', at),
            Ending::Keep => unreachable!(),
        }
    }
}
impl Conversion {
    pub fn run(
        self,
        source: &Snapshot,
        range: Range<u64>,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Stats> {
        let mut decoder = Decoder::new(source, range.clone(), self.from)?;
        let size = range.end - range.start;
        let prefix = source.slice(range.start..range.start + size.min(4))?;
        let input_bom = !self.from.bom().is_empty() && prefix.starts_with(self.from.bom());
        if input_bom {
            decoder.pos += self.from.bom().len() as u64;
        }
        let output_bom = match self.bom {
            Bom::Keep => input_bom,
            Bom::Add => true,
            Bom::Remove => false,
        };
        if output_bom && self.to.bom().is_empty() {
            return Err(io::Error::other(tr(
                "La destination ne gère pas le BOM. Choisissez Retirer.",
            )));
        }
        if self
            .replace
            .is_some_and(|c| self.to.encode(c, &mut [0; 4]).is_none())
        {
            return Err(io::Error::other(tr(
                "Le caractère de remplacement est incompatible avec la destination",
            )));
        }
        let mut w = Writer {
            out,
            settings: self,
            stats: Stats {
                input_bom,
                output_bom,
                ..Default::default()
            },
            buf: Vec::with_capacity(PAGE + 4),
        };
        if output_bom {
            w.emit(self.to.bom())?;
        }
        let mut pending_cr = None;
        let mut next = range.start;
        loop {
            let at = decoder.position();
            if at >= next || at == range.end {
                if !progress(at - range.start, size) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Conversion annulée"),
                    ));
                }
                next = at.saturating_add(PAGE as u64);
            }
            let Some(c) = decoder.character()? else {
                break;
            };
            sample(&mut w.stats.before, c);
            if let Some(pos) = pending_cr.take() {
                if c == '\n' {
                    w.line(Ending::CrLf, pos)?;
                    continue;
                }
                w.line(Ending::Cr, pos)?;
            }
            match c {
                '\r' => pending_cr = Some(at),
                '\n' => w.line(Ending::Lf, at)?,
                '\u{85}' => w.line(Ending::Nel, at)?,
                _ => w.put(c, at)?,
            }
        }
        if let Some(pos) = pending_cr {
            w.line(Ending::Cr, pos)?;
        }
        w.out.write_all(&w.buf)?;
        Ok(w.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn convert(c: Conversion, input: &[u8]) -> io::Result<(Vec<u8>, Stats)> {
        let data = Snapshot::bytes(input.to_vec());
        let mut bytes = Vec::new();
        let stats = c.run(&data, 0..data.len(), &mut bytes, &mut |_, _| true)?;
        assert_eq!(bytes.len() as u64, stats.bytes);
        assert!(bytes.starts_with(&stats.sample));
        Ok((bytes, stats))
    }
    #[test]
    fn unicode_roundtrip_with_bom_and_supplementary_characters() -> io::Result<()> {
        let text = "Montréal · 東京 🐟\0\r\n";
        for enc in [Utf8, Utf16Le, Utf16Be, Utf32Le, Utf32Be] {
            let (encoded, info) = convert(
                Conversion {
                    to: enc,
                    bom: Bom::Add,
                    ..Default::default()
                },
                text.as_bytes(),
            )?;
            assert_eq!(Encoding::detect(&encoded), Some(enc));
            assert!(info.output_bom && !info.input_bom);
            let (back, info) = convert(
                Conversion {
                    from: enc,
                    bom: Bom::Remove,
                    ..Default::default()
                },
                &encoded,
            )?;
            assert!(info.input_bom && !info.output_bom);
            assert_eq!(back, text.as_bytes());
        }
        Ok(())
    }
    #[test]
    fn normalizes_crlf_split_across_pages_and_final_cr() -> io::Result<()> {
        let mut input = vec![b'a'; PAGE - 1];
        input.extend_from_slice(b"\r\n");
        input.extend_from_slice("b\u{85}c\nd\re\r".as_bytes());
        let (bytes, stats) = convert(
            Conversion {
                ending: Ending::Lf,
                ..Default::default()
            },
            &input,
        )?;
        assert_eq!((stats.lf, stats.crlf, stats.cr, stats.nel), (1, 1, 2, 1));
        assert_eq!(&bytes[PAGE - 1..], b"\nb\nc\nd\ne\n");
        assert_eq!(convert(Conversion::default(), &input)?.0, input);
        Ok(())
    }
    #[test]
    fn legacy_sequences_cross_refills_and_invalid_trails_stay_visible() -> io::Result<()> {
        for page in [
            Page::ShiftJis,
            Page::EucJp,
            Page::Korean,
            Page::Gbk,
            Page::Big5,
        ] {
            let enc = Legacy(page);
            let mut bytes = vec![b'a'; PAGE - 1];
            bytes.extend(enc.bytes("文字")?);
            let output = convert(
                Conversion {
                    from: enc,
                    ..Default::default()
                },
                &bytes,
            )?
            .0;
            assert_eq!(&output[PAGE - 1..], "文字".as_bytes());
            let mut bytes = vec![b'a'; PAGE - 1];
            bytes.extend([0xE2, 0x20]);
            let source = Snapshot::bytes(bytes);
            let mut reader = Decoder::new(&source, 0..source.len(), enc)?;
            for _ in 0..PAGE - 1 {
                reader.character()?;
            }
            assert_eq!(reader.display_char()?, Some(char::REPLACEMENT_CHARACTER));
            assert_eq!(reader.position(), PAGE as u64);
            assert_eq!(reader.display_char()?, Some(' '));
        }
        Ok(())
    }
    #[test]
    fn multi_byte_characters_cross_refills() -> io::Result<()> {
        for enc in [Utf8, Utf16Be] {
            let mut input = vec![b'a'; if enc == Utf8 { PAGE - 1 } else { PAGE / 2 - 1 }];
            input.extend_from_slice("🌙".as_bytes());
            let (raw, _) = convert(
                Conversion {
                    to: enc,
                    ..Default::default()
                },
                &input,
            )?;
            assert_eq!(
                convert(
                    Conversion {
                        from: enc,
                        ..Default::default()
                    },
                    &raw
                )?
                .0,
                input
            );
        }
        Ok(())
    }
    #[test]
    fn strict_input_validated_replacements_and_cancellation() -> io::Result<()> {
        for (enc, data) in [
            (Utf8, &b"\xED\xA0\x80"[..]),
            (Utf8, b"\xF0\x9F"),
            (Utf16Le, b"x"),
            (Utf16Be, b"\xD8\0\x01\xFF"),
            (Utf32Le, b"\0\0\x11\0"),
            (Ascii, b"\x82"),
        ] {
            assert!(
                convert(
                    Conversion {
                        from: enc,
                        ..Default::default()
                    },
                    data
                )
                .is_err()
            );
        }
        let mut c = Conversion {
            to: Latin1,
            ..Default::default()
        };
        assert!(convert(c, "aé€".as_bytes()).is_err());
        c.replace = Some('?');
        let (bytes, stats) = convert(c, "aé€".as_bytes())?;
        assert_eq!(bytes, b"a\xE9?");
        assert_eq!(stats.replacements, 1);
        c.replace = Some('€');
        assert!(convert(c, b"abc").is_err());
        assert!(
            convert(
                Conversion {
                    to: Ascii,
                    bom: Bom::Add,
                    ..Default::default()
                },
                b"abc"
            )
            .is_err()
        );
        let source = Snapshot::bytes(vec![0; PAGE * 3]);
        assert_eq!(
            Conversion::default()
                .run(&source, 0..source.len(), &mut io::sink(), &mut |n, _| n
                    == 0)
                .unwrap_err()
                .kind(),
            io::ErrorKind::Interrupted
        );
        Ok(())
    }
}
