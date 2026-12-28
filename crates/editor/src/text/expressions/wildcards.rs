use hexaforge_core::language::tr;
use std::{fmt::Write, io};

pub fn expand(input: &str, limit: u16) -> io::Result<String> {
    if limit == 0 {
        return Err(io::Error::other(tr(
            "La longueur maximale du joker doit être positive",
        )));
    }
    let mut chars = input.chars().peekable();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        match c {
            '?' => result.push_str("(?s:.)"),
            '*' => {
                while chars.next_if_eq(&'*').is_some() {}
                let _ = write!(result, "(?s:.){{0,{limit}}}");
                if chars.peek().is_some() {
                    result.push('?');
                }
            }
            '\\' => {
                let escaped = chars
                    .next()
                    .ok_or_else(|| io::Error::other(tr("Échappement incomplet")))?;
                match escaped {
                    'x' => {
                        result.push_str(r"\x");
                        for _ in 0..2 {
                            result.push(chars.next().filter(char::is_ascii_hexdigit).ok_or_else(
                                || io::Error::other(tr("Deux chiffres hexadécimaux attendus")),
                            )?);
                        }
                    }
                    'n' | 'r' | 't' => {
                        result.push('\\');
                        result.push(escaped);
                    }
                    _ => result.push_str(&regex::escape(&escaped.to_string())),
                }
            }
            _ => result.push_str(&regex::escape(&c.to_string())),
        }
    }
    Ok(result)
}
