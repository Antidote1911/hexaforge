use super::{code::Language, uu};
use crate::interface::say;
use crate::interface::tr;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hexaforge_core::Snapshot;
use serde::{Deserialize, Serialize};
use std::{
    fmt::Write as _,
    io::{self, Write},
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    #[default]
    Hex,
    Decimal,
    Binary,
    Address,
    Ascii,
    Utf8,
    Utf16Le,
    Utf16Be,
    Latin1,
    Escaped,
    Base64,
    Uu,
    Dump,
    Html,
    Rtf,
    Code(Language),
}
use Format::*;

impl Format {
    pub const DATA: [Self; 12] = [
        Hex, Decimal, Binary, Address, Ascii, Utf8, Utf16Le, Utf16Be, Latin1, Escaped, Base64, Uu,
    ];
    pub const VIEWS: [Self; 3] = [Dump, Html, Rtf];
    pub const INPUT: [Self; 8] = [
        Hex,
        Decimal,
        Binary,
        Utf8,
        Base64,
        Uu,
        Code(Language::C),
        Code(Language::Java),
    ];
    /// Also the key of the saved styles: translate it only when displaying it.
    pub fn label(self) -> &'static str {
        match self {
            Hex => "Hexadécimal",
            Decimal => "Décimal",
            Binary => "Binaire",
            Address => "Adresse",
            Ascii => "ASCII imprimable",
            Utf8 => "Texte UTF-8",
            Utf16Le => "Texte UTF-16 LE",
            Utf16Be => "Texte UTF-16 BE",
            Latin1 => "Texte Latin-1",
            Escaped => "Chaîne échappée",
            Base64 => "Base64",
            Uu => "UUencode",
            Dump => "Vue texte",
            Html => "Vue HTML",
            Rtf => "Vue RTF",
            Code(l) => l.label(),
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Html => "html",
            Rtf => "rtf",
            Base64 => "b64",
            Uu => "uu",
            Code(l) => l.ext(),
            _ => "txt",
        }
    }
    pub fn address(self) -> bool {
        matches!(self, Address | Dump | Html | Rtf)
    }
    pub fn rows(self) -> bool {
        matches!(self, Hex | Decimal | Binary | Dump | Html | Rtf | Code(_))
    }
    pub fn decode(self, text: &str) -> io::Result<Vec<u8>> {
        let invalid = || {
            io::Error::other(say!("Données {} invalides" => "Invalid {} data", tr(self.label())))
        };
        match self {
            Utf8 => Ok(text.as_bytes().to_vec()),
            Base64 => STANDARD
                .decode(
                    text.bytes()
                        .filter(|b| !b.is_ascii_whitespace())
                        .collect::<Vec<_>>(),
                )
                .map_err(|_| invalid()),
            Uu => uu::decode(text),
            Code(lang @ (Language::C | Language::Java)) => super::arrays::decode(text, lang),
            Hex | Binary | Decimal => {
                let mut out = Vec::new();
                let (radix, width) = match self {
                    Hex => (16, 2),
                    Binary => (2, 8),
                    _ => (10, 3),
                };
                for token in text
                    .split(|c: char| c.is_whitespace() || c == ',')
                    .filter(|s| !s.is_empty())
                {
                    let token = match self {
                        Hex => token
                            .strip_prefix("0x")
                            .or_else(|| token.strip_prefix("0X"))
                            .unwrap_or(token),
                        Binary => token.strip_prefix("0b").unwrap_or(token),
                        _ => token,
                    };
                    if !token.is_ascii()
                        || token.is_empty()
                        || token.starts_with('+')
                        || (!token.len().is_multiple_of(width)
                            && (self != Decimal || token.len() > width))
                    {
                        return Err(invalid());
                    }
                    for chunk in token.as_bytes().chunks(width) {
                        out.push(
                            u8::from_str_radix(std::str::from_utf8(chunk).unwrap(), radix)
                                .map_err(|_| invalid())?,
                        );
                    }
                }
                Ok(out)
            }
            _ => Err(invalid()),
        }
    }
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub width: usize,
    pub spaces: u8,
    pub crlf: bool,
    pub upper: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            width: 16,
            spaces: 1,
            crlf: false,
            upper: true,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Render {
    pub format: Format,
    pub style: Style,
    pub start: u64,
}
fn ascii(v: u8) -> char {
    if (32..=126).contains(&v) {
        v as char
    } else {
        '.'
    }
}

impl Render {
    pub fn text(&self, source: &Snapshot) -> io::Result<String> {
        let mut bytes = Vec::new();
        self.write(source, &mut bytes, &mut |_, _| true)?;
        String::from_utf8(bytes).map_err(io::Error::other)
    }
    pub fn write(
        &self,
        source: &Snapshot,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        let n = source.len();
        if self.format == Address {
            return write!(out, "0x{:08X}", self.start);
        }
        if source.has_gaps() {
            return Err(io::Error::other(tr(
                "Choisissez une plage sans trou d’adressage",
            )));
        }
        if n == 0 && matches!(self.format, Code(_)) {
            return Err(io::Error::other(tr("Sélectionnez au moins un octet")));
        }
        let nl = if self.style.crlf { "\r\n" } else { "\n" };
        let wrap=match self.format{
            Escaped=>("\"".into(),"\""),
            Code(l)=>l.wrapper(n),
            Uu=>("begin 644 data.bin".into(),"end"),
            Html=>(r#"<!doctype html><html lang="fr"><meta charset="utf-8"><title>HexaForge</title><style>body{background:#101319;color:#dce3ee}pre{line-height:1.55}b{color:#66c4ff}i{color:#6cd7c1;font-style:normal}</style><body><pre>"#.into(),"</pre></body></html>"),
            Rtf=>(r"{\rtf1\ansi\deff0{\fonttbl{\f0\fmodern Courier New;}}{\colortbl;\red35\green88\blue143;\red18\green117\blue96;}\f0\fs20 ".into(),"}"),
            _=>(String::new(),""),
        };
        write!(out, "{}", wrap.0)?;
        if matches!(self.format, Code(_) | Uu) {
            write!(out, "{nl}")?;
        }
        let width = match self.format {
            Uu => 45,
            Base64 => 3 * 16384,
            fmt if fmt.rows() => self.style.width.clamp(1, 256),
            _ => 65536,
        };
        let space = " ".repeat(self.style.spaces.min(8) as usize);
        let count = (65536 / width) * width;
        let mut buf = vec![0; count.min(usize::try_from(n).unwrap_or(usize::MAX))];
        let mut line = String::with_capacity(3 * buf.len() + 32);
        let mut decoder = match self.format {
            Utf8 => Some(encoding_rs::UTF_8),
            Utf16Le => Some(encoding_rs::UTF_16LE),
            Utf16Be => Some(encoding_rs::UTF_16BE),
            _ => None,
        }
        .map(|e| e.new_decoder_without_bom_handling());
        let mut offset = 0;
        while offset < n {
            if !progress(offset, n) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export annulé"),
                ));
            }
            let amount = (n - offset).min(count as u64) as usize;
            source.read(offset, &mut buf[..amount])?;
            for row in buf[..amount].chunks(width) {
                let end = offset + row.len() as u64;
                line.clear();
                match self.format {
                    Ascii => line.extend(row.iter().copied().map(ascii)),
                    Latin1 => line.extend(row.iter().copied().map(char::from)),
                    Utf8 | Utf16Le | Utf16Be => {
                        let (result, read, _) =
                            decoder
                                .as_mut()
                                .unwrap()
                                .decode_to_string(row, &mut line, end == n);
                        if read != row.len() || result != encoding_rs::CoderResult::InputEmpty {
                            return Err(io::Error::other(tr("Décodage de texte incomplet")));
                        }
                    }
                    Escaped => {
                        for b in row {
                            write!(line, "\\x{b:02X}").unwrap();
                        }
                    }
                    Base64 => STANDARD.encode_string(row, &mut line),
                    Uu => {
                        uu::encode(row, &mut line);
                        line.push_str(nl);
                    }
                    Dump | Html | Rtf => self.dump(
                        &mut line,
                        row,
                        width,
                        self.start.wrapping_add(offset),
                        &space,
                    ),
                    Hex | Decimal | Binary | Code(_) => {
                        let lang = if let Code(l) = self.format {
                            Some(l)
                        } else {
                            None
                        };
                        if lang.is_some() {
                            line.push_str("    ");
                        }
                        for (i, &v) in row.iter().enumerate() {
                            if i > 0 {
                                line.push_str(&space);
                            }
                            if let Some(l) = lang {
                                line.push_str(l.prefix());
                            }
                            match self.format {
                                Binary => write!(line, "{v:08b}"),
                                Decimal => write!(line, "{v:03}"),
                                _ if self.style.upper => write!(line, "{v:02X}"),
                                _ => write!(line, "{v:02x}"),
                            }
                            .unwrap();
                            if let Some(l) = lang {
                                line.push_str(l.suffix());
                                if l == Language::Go || offset + i as u64 + 1 < n {
                                    line.push(',');
                                }
                            }
                        }
                    }
                    Address => unreachable!(),
                }
                if self.format.rows() && (end < n || matches!(self.format, Code(_))) {
                    if self.format == Rtf {
                        line.push_str(r"\line ");
                    }
                    line.push_str(nl);
                }
                out.write_all(line.as_bytes())?;
                offset = end;
            }
        }
        if self.format == Uu {
            write!(out, "`{nl}")?;
        }
        write!(out, "{}", wrap.1)?;
        if matches!(self.format, Uu | Code(_)) {
            write!(out, "{nl}")?;
        }
        Ok(())
    }
    fn dump(&self, out: &mut String, row: &[u8], width: usize, addr: u64, spaces: &str) {
        let (a, b, c, d) = match self.format {
            Html => ("<b>", "</b>", "<i>", "</i>"),
            Rtf => (r"\cf1 ", r"\cf0 ", r"\cf2 ", r"\cf0 "),
            _ => ("", "", "", ""),
        };
        write!(out, "{a}{addr:08X}{b}  ").unwrap();
        for i in 0..width {
            if i > 0 {
                out.push_str(spaces);
            }
            if let Some(v) = row.get(i) {
                if self.style.upper {
                    write!(out, "{v:02X}").unwrap();
                } else {
                    write!(out, "{v:02x}").unwrap();
                }
            } else {
                out.push_str("  ");
            }
        }
        write!(out, "  {c}|").unwrap();
        for v in row.iter().copied().map(ascii) {
            match (self.format, v) {
                (Html, '<') => out.push_str("&lt;"),
                (Html, '>') => out.push_str("&gt;"),
                (Html, '&') => out.push_str("&amp;"),
                (Rtf, '{' | '}' | '\\') => {
                    out.push('\\');
                    out.push(v);
                }
                _ => out.push(v),
            }
        }
        out.push('|');
        out.push_str(d);
    }
}
