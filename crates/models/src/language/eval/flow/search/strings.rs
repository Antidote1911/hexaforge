use super::*;
use hexaforge_core::language::tr;
use hexaforge_editor::text::{Decoder, Encoding};

const ASCII: u8 = 0;
const UNICODE: u8 = 1;
const BOTH: u8 = 2;
const LETTERS: u64 = 1;
const LETTERS_ALL: u64 = 2;
const NUMBERS: u64 = 4;
const NUMBERS_ALL: u64 = 8;
const SYMBOLS: u64 = 16;
const UNDERSCORE: u64 = 32;
const SPACES: u64 = 64;
const LINEFEEDS: u64 = 128;
const CUSTOM: u64 = 256;

pub(super) fn constant(name: &str) -> Option<i128> {
    let flag = match name.strip_prefix("FINDSTRING_")? {
        "ASCII" => ASCII as u64,
        "UNICODE" => UNICODE as u64,
        "BOTH" => BOTH as u64,
        "LETTERS" => LETTERS,
        "LETTERS_ALL" => LETTERS_ALL,
        "NUMBERS" => NUMBERS,
        "NUMBERS_ALL" => NUMBERS_ALL,
        "SYMBOLS" => SYMBOLS,
        "UNDERSCORE" => UNDERSCORE,
        "SPACES" => SPACES,
        "LINEFEEDS" => LINEFEEDS,
        "CUSTOM" => CUSTOM,
        _ => return None,
    };
    Some(flag.into())
}

fn accepts(c: char, mask: u64, custom: &str) -> bool {
    if c == '\0' || c == char::REPLACEMENT_CHARACTER {
        return false;
    }
    if mask & CUSTOM != 0 && custom.contains(c) {
        return true;
    }
    let flags = match c {
        'A'..='Z' | 'a'..='z' => LETTERS | LETTERS_ALL,
        '0'..='9' => NUMBERS | NUMBERS_ALL,
        '_' => UNDERSCORE,
        '\r' | '\n' => LINEFEEDS,
        _ if c.is_alphabetic() => LETTERS_ALL,
        _ if c.is_numeric() => NUMBERS_ALL,
        _ if c.is_whitespace() => SPACES,
        _ if !c.is_control() => SYMBOLS,
        _ => 0,
    };
    flags & mask != 0
}

impl Engine<'_, '_> {
    pub(super) fn find_strings(
        &mut self,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<Arc<[Hit]>> {
        let bad = || Error::new(at.line, tr("Arguments incorrects pour FindStrings"));
        if !(3..=7).contains(&args.len()) {
            return Err(bad());
        }
        let mut options = [0; 7];
        let mut custom = String::new();
        for (i, arg) in args.iter().enumerate() {
            if i == 3 {
                custom = self.string_value(arg, parent, at)?.string();
            } else {
                options[i] = self.value(arg, parent, at)?;
            }
        }
        let [min, ty, mask, _, start, size, nul] = options;
        if min == 0 || ty > BOTH as u64 || mask == 0 || mask >= 512 {
            return Err(bad());
        }
        let range = self.tool_range(start, size, at)?;
        let mut hits = vec![];
        let wide = if at.big {
            Encoding::Utf16Be
        } else {
            Encoding::Utf16Le
        };
        let io = |e: std::io::Error| Error::new(at.line, e.to_string());
        for (kind, encoding) in [(ASCII, Encoding::Ascii), (UNICODE, wide)] {
            if ty != BOTH as u64 && ty != kind as u64 {
                continue;
            }
            let mut reader = Decoder::new(&self.source, range.clone(), encoding).map_err(io)?;
            let mut begin = range.start;
            let mut count = 0u64;
            let mut check = begin;
            loop {
                let pos = reader.position();
                if pos >= check {
                    self.budget.check(at.line, pos - range.start)?;
                    check = pos.saturating_add(16384);
                }
                let c = reader.display_char().map_err(io)?;
                if c.is_some_and(|c| accepts(c, mask, &custom)) {
                    count += 1;
                    continue;
                }
                if count >= min && (nul == 0 || c == Some('\0')) {
                    push(
                        &mut hits,
                        Hit {
                            start: begin - self.request.range.start,
                            size: pos - begin,
                            kind,
                        },
                        self.budget,
                        at.line,
                    )?;
                }
                if c.is_none() {
                    break;
                }
                count = 0;
                begin = reader.position();
            }
        }
        if ty == BOTH as u64 {
            hits.sort_unstable_by_key(|h| (h.start, h.kind));
        }
        Ok(hits.into())
    }
}
