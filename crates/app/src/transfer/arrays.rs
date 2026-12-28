use super::code::Language::{self, C, Java};
use crate::interface::say;
use crate::interface::tr;
use std::io;

#[derive(Clone, Copy)]
struct Reader<'a> {
    text: &'a str,
    rest: &'a str,
}
impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            rest: text.trim_start_matches('\u{feff}'),
        }
    }
    fn error(self, detail: &str) -> io::Error {
        let read = &self.text[..self.text.len() - self.rest.len()];
        let line = 1 + read.bytes().filter(|&b| b == b'\n').count();
        let col = 1 + read.rsplit('\n').next().unwrap_or("").chars().count();
        io::Error::other(
            say!("Ligne {line}, colonne {col} · {detail}" => "Line {line}, column {col} · {detail}"),
        )
    }
    fn skip(&mut self) -> io::Result<()> {
        loop {
            self.rest = self.rest.trim_start();
            if let Some(line) = self.rest.strip_prefix("//") {
                self.rest = line.split_once('\n').map_or("", |(_, tail)| tail);
            } else if let Some(block) = self.rest.strip_prefix("/*") {
                self.rest = block
                    .split_once("*/")
                    .ok_or_else(|| self.error(tr("Commentaire non terminé")))?
                    .1;
            } else {
                return Ok(());
            }
        }
    }
    fn consume(&mut self, token: &str) -> io::Result<bool> {
        self.skip()?;
        if let Some(rest) = self.rest.strip_prefix(token) {
            self.rest = rest;
            return Ok(true);
        }
        Ok(false)
    }
    fn require(&mut self, token: &str) -> io::Result<()> {
        if self.consume(token)? {
            return Ok(());
        }
        Err(self.error(&say!("« {token} » attendu" => "Expected “{token}”")))
    }
    fn word(&mut self) -> io::Result<&'a str> {
        self.skip()?;
        let n = self
            .rest
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        let (word, rest) = self.rest.split_at(n);
        if word.is_empty() {
            return Err(self.error(tr("Identifiant ou valeur attendu")));
        }
        self.rest = rest;
        Ok(word)
    }
    fn name(&mut self) -> io::Result<()> {
        let name = self.word()?;
        if name.as_bytes()[0].is_ascii_digit() {
            return Err(self.error(tr("Nom de tableau invalide")));
        }
        Ok(())
    }
    fn kind(&mut self) -> io::Result<Language> {
        loop {
            match self.word()? {
                "const" | "static" | "final" | "private" | "public" | "protected" | "volatile"
                | "extern" => {}
                "unsigned" | "signed" if self.word()? == "char" => return Ok(C),
                "char" | "uint8_t" | "int8_t" | "BYTE" => return Ok(C),
                "byte" => return Ok(Java),
                _ => return Err(self.error(tr("Déclaration de tableau d’octets attendue"))),
            }
        }
    }
    fn header(&mut self, lang: Language) -> io::Result<Option<u64>> {
        if self.consume("{")? {
            return Ok(None);
        }
        if self.kind()? != lang {
            return Err(self.error(tr("Langage différent du format choisi")));
        }
        let mut size = None;
        if lang == Java && self.consume("[")? {
            self.require("]")?;
            self.name()?;
        } else {
            self.name()?;
            self.require("[")?;
            if !self.consume("]")? {
                if lang == Java {
                    return Err(self.error(tr("Crochets vides attendus")));
                }
                let dim = self.word()?;
                size = Some(
                    integer(dim, C).ok_or_else(|| self.error(tr("Taille de tableau invalide")))?,
                );
                self.require("]")?;
            }
        }
        self.require("=")?;
        if lang == Java && !self.consume("{")? {
            if self.word()? != "new" || self.word()? != "byte" {
                return Err(self.error(tr("new byte[] attendu")));
            }
            self.require("[")?;
            self.require("]")?;
            self.require("{")?;
        } else if lang == C {
            self.require("{")?;
        }
        Ok(size)
    }
    fn character(&mut self, lang: Language) -> io::Result<u8> {
        let c = self
            .rest
            .chars()
            .next()
            .ok_or_else(|| self.error(tr("Caractère attendu")))?;
        self.rest = &self.rest[c.len_utf8()..];
        let value = match c {
            '\\' => {
                let b = self
                    .rest
                    .bytes()
                    .next()
                    .filter(u8::is_ascii)
                    .ok_or_else(|| self.error(tr("Échappement invalide")))?;
                self.rest = &self.rest[1..];
                match b {
                    b'n' => 10,
                    b't' => 9,
                    b'r' => 13,
                    b'b' => 8,
                    b'f' => 12,
                    b'\\' | b'\'' | b'"' => b,
                    b'x' if lang == C => self.escaped(16, 1, 2)?,
                    b'u' if lang == Java => self.escaped(16, 4, 4)?,
                    b'0'..=b'7' => {
                        let at = self.text.len() - self.rest.len() - 1;
                        self.rest = &self.text[at..];
                        self.escaped(8, 1, 3)?
                    }
                    _ => return Err(self.error(tr("Échappement non pris en charge"))),
                }
            }
            '\'' | '\n' | '\r' => return Err(self.error(tr("Caractère invalide"))),
            c if c.is_ascii() => c as u8,
            _ => {
                return Err(self.error(tr(
                    "Caractère non ASCII ambigu, utilisez sa valeur numérique",
                )));
            }
        };
        if !self.rest.starts_with('\'') {
            return Err(self.error(tr("Un seul caractère est attendu")));
        }
        self.rest = &self.rest[1..];
        Ok(value)
    }
    fn escaped(&mut self, radix: u32, min: usize, max: usize) -> io::Result<u8> {
        let n = self
            .rest
            .chars()
            .take(max)
            .take_while(|c| c.is_digit(radix))
            .count();
        if n < min {
            return Err(self.error(tr("Échappement incomplet")));
        }
        let v = u8::from_str_radix(&self.rest[..n], radix)
            .map_err(|_| self.error(tr("Échappement hors d’un octet")))?;
        self.rest = &self.rest[n..];
        Ok(v)
    }
    fn value(&mut self, lang: Language) -> io::Result<u8> {
        if self.consume("(")? {
            if self.kind()? != lang {
                return Err(self.error(tr("Conversion de type invalide")));
            }
            self.require(")")?;
        }
        if self.consume("'")? {
            return self.character(lang);
        }
        let negative = self.consume("-")?;
        if !negative {
            self.consume("+")?;
        }
        self.skip()?;
        let start = *self;
        let number = integer(self.word()?, lang)
            .filter(|n| *n <= if negative { 128 } else { 255 })
            .ok_or_else(|| start.error(tr("Octet attendu, de −128 à 255")))?
            as u8;
        Ok(if negative {
            number.wrapping_neg()
        } else {
            number
        })
    }
}
fn integer(token: &str, lang: Language) -> Option<u64> {
    let literal = if lang == C {
        let value = token.trim_end_matches(['u', 'U', 'l', 'L']);
        let suffix = &token[value.len()..];
        if suffix.len() > 3
            || !matches!(
                suffix.to_ascii_lowercase().as_str(),
                "" | "u" | "l" | "ul" | "lu" | "ll" | "ull" | "llu"
            )
        {
            return None;
        }
        value
    } else {
        token
    };
    let (radix, digits) = if let Some(d) = literal
        .strip_prefix("0x")
        .or_else(|| literal.strip_prefix("0X"))
    {
        (16, d)
    } else if let Some(d) = literal
        .strip_prefix("0b")
        .or_else(|| literal.strip_prefix("0B"))
    {
        (2, d)
    } else if literal.len() > 1 && literal.starts_with('0') {
        (8, literal)
    } else {
        (10, literal)
    };
    if digits.is_empty() || digits.starts_with('_') || digits.ends_with('_') {
        return None;
    }
    let mut value = 0u64;
    for c in digits.chars() {
        if c == '_' && lang == Java {
            continue;
        }
        value = value
            .checked_mul(radix as u64)?
            .checked_add(c.to_digit(radix)? as u64)?;
    }
    Some(value)
}

pub fn detect(text: &str) -> Option<Language> {
    if !text.contains('[') {
        return None;
    }
    let mut r = Reader::new(text);
    let lang = r.kind().ok()?;
    r.header_tail_candidate().then_some(lang)
}
impl Reader<'_> {
    fn header_tail_candidate(mut self) -> bool {
        self.skip().is_ok()
            && (self.rest.starts_with('[')
                || self.name().is_ok() && self.consume("[").unwrap_or(false))
    }
}
pub fn decode(text: &str, lang: Language) -> io::Result<Vec<u8>> {
    let mut r = Reader::new(text);
    let size = r.header(lang)?;
    let mut bytes = Vec::new();
    while !r.consume("}")? {
        bytes.push(r.value(lang)?);
        if r.consume("}")? {
            break;
        }
        r.require(",")?;
    }
    r.consume(";")?;
    r.skip()?;
    if !r.rest.is_empty() {
        return Err(r.error(tr("Un seul tableau est accepté")));
    }
    if let Some(n) = size
        && n != bytes.len() as u64
    {
        return Err(r.error(&say!(
            "Taille déclarée de {n} octets, {} valeurs fournies" => "Declared size of {n} bytes, {} values provided",
            bytes.len()
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transfer::{Format, Import, Preferences};
    #[test]
    fn auto_select_signed_java_and_unsigned_c_with_comments() -> io::Result<()> {
        for (src, lang) in [
            (
                r#"/* bloc [46] */ static const unsigned char buf[6] = {0xFFu, 000, '\n', 0101, 0b11000000, '\x80',};"#,
                C,
            ),
            (
                "\u{FEFF} // valeurs\n public static final byte[] b=new byte[]{-1,0,10,'A',(byte) 0b1100_0000, -128};",
                Java,
            ),
        ] {
            let form = Import::new(src.into(), &Preferences::default(), true);
            assert_eq!(form.detected, Some(lang));
            assert_eq!(form.format, Format::Code(lang));
            assert_eq!(form.decoded?, [255, 0, 10, 65, 192, 128]);
        }
        assert_eq!(
            decode("byte b[] = { '\\u00ff', -100, (byte)0x80 };", Java)?,
            [255, 156, 128]
        );
        assert_eq!(
            decode("{' ', '\\047', ',', '}', '\\\\'}", C)?,
            [32, 39, 44, 125, 92]
        );
        assert_eq!(detect("de ad be ef"), None);
        assert_eq!(detect("byte d'un texte"), None);
        Ok(())
    }
    #[test]
    fn malformed_or_ambiguous_code_never_yields_partial_bytes() {
        for src in [
            "uint8_t test[99]={0,1};",
            "unsigned char a[] = {1 2};",
            "{256}",
            "{-129}",
            "{0x1bc}",
            "{-}",
            "{,2}",
            "{1,,2}",
            "{1+1}",
            "{x}",
            "{1};alert();",
            "{4,5};{6,7};",
            "{0}; /*",
            "byte[] a={3};",
            "{1, '☂'}",
            "{1, '\\x234'}",
            "{1,/* unfinished",
            "{(long)0x1}",
            "{1,0xF_F}",
            "{1ULUL}",
            "{0b2}",
            "{1, 0x}",
            "{0x1234567890ffffffffff}",
        ] {
            assert!(decode(src, C).is_err(), "{src}");
        }
        assert!(
            decode("byte[] a={1,\n 257}", Java)
                .unwrap_err()
                .to_string()
                .contains("Ligne 2")
        );
        assert!(decode("byte[] a = new byte[8] {0};", Java).is_err());
    }
}
