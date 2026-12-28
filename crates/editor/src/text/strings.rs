//! Extraction de chaînes sur les régions lisibles, sans joindre deux régions disjointes.
use super::{Decoder, Encoding};
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use regex::{Regex, RegexBuilder};
use std::{io, ops::Range};
use unicode_general_category::get_general_category;

const FILTER_LIMIT: usize = 1 << 20;
const PREVIEW: usize = 160;
pub const MAX_ROWS: usize = 100_000;
pub const COPY_LIMIT: u64 = 16 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Classes {
    pub letters: bool,
    pub digits: bool,
    pub punctuation: bool,
    pub symbols: bool,
    pub spaces: bool,
    pub newlines: bool,
    pub tabs: bool,
}
impl Default for Classes {
    fn default() -> Self {
        Self {
            letters: true,
            digits: true,
            punctuation: true,
            symbols: true,
            spaces: true,
            newlines: false,
            tabs: false,
        }
    }
}
impl Classes {
    pub fn accepts(self, c: char) -> bool {
        match c {
            '\r' | '\n' | '\u{85}' | '\u{2028}' | '\u{2029}' => self.newlines,
            '\t' => self.tabs,
            'a'..='z' | 'A'..='Z' => self.letters,
            '0'..='9' => self.digits,
            ' ' => self.spaces,
            '\0' | '\u{fffd}' => false,
            _ => match get_general_category(c).abbreviation().as_bytes()[0] {
                b'L' | b'M' => self.letters,
                b'N' => self.digits,
                b'P' => self.punctuation,
                b'S' => self.symbols,
                b'Z' => self.spaces,
                _ => false,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    pub encoding: Encoding,
    pub min: u64,
    pub nul: bool,
    pub classes: Classes,
    pub pattern: String,
    pub ignore_case: bool,
    pub limit: usize,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            encoding: Encoding::Utf8,
            min: 4,
            nul: false,
            classes: Classes::default(),
            pattern: String::new(),
            ignore_case: false,
            limit: 10_000,
        }
    }
}

#[derive(Debug)]
pub struct Entry {
    pub range: Range<u64>,
    pub chars: u64,
    pub terminated: bool,
    pub preview: String,
}
impl Entry {
    pub fn text(&self, source: &Snapshot, encoding: Encoding) -> io::Result<String> {
        if self.range.end - self.range.start > COPY_LIMIT {
            return Err(io::Error::other(tr("Copie limitée à 16 Mio par chaîne")));
        }
        let mut reader = Decoder::new(source, self.range.clone(), encoding)?;
        let mut value = String::new();
        while let Some(c) = reader.character()? {
            value.push(c);
            if value.len() as u64 > COPY_LIMIT {
                return Err(io::Error::other(tr("Le texte converti dépasse 16 Mio")));
            }
        }
        Ok(value)
    }
}
#[derive(Default, Debug)]
pub struct List {
    pub entries: Vec<Entry>,
    pub total: u64,
    pub excluded: u64,
}
#[derive(Default)]
struct Candidate {
    start: u64,
    chars: u64,
    text: String,
    truncated: bool,
}
impl Candidate {
    fn push(&mut self, at: u64, c: char, filter: bool) {
        if self.chars == 0 {
            self.start = at;
        }
        self.chars += 1;
        if self.text.len() + c.len_utf8() <= if filter { FILTER_LIMIT } else { PREVIEW }
            && !self.truncated
        {
            self.text.push(c);
        } else {
            self.truncated = true;
        }
    }
    fn finish(
        &mut self,
        end: u64,
        nul: bool,
        settings: &Options,
        re: Option<&Regex>,
        list: &mut List,
    ) {
        if self.chars == 0 {
            return;
        }
        if self.chars >= settings.min && (nul || !settings.nul) {
            if re.is_some() && self.truncated {
                list.excluded += 1;
            } else if re.is_none_or(|filter| filter.is_match(&self.text)) {
                list.total += 1;
                if list.entries.len() < settings.limit {
                    let n = self.text.floor_char_boundary(PREVIEW.min(self.text.len()));
                    let mut preview = self.text[..n]
                        .replace('\n', "↵")
                        .replace('\r', "␍")
                        .replace('\t', "⇥");
                    if self.truncated || n < self.text.len() {
                        preview.push('…');
                    }
                    list.entries.push(Entry {
                        range: self.start..end,
                        chars: self.chars,
                        terminated: nul,
                        preview,
                    });
                }
            }
        }
        self.chars = 0;
        self.truncated = false;
        self.text.clear();
    }
}
impl Options {
    pub fn scan(
        &self,
        source: &Snapshot,
        range: Range<u64>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<List> {
        if !(1..=MAX_ROWS).contains(&self.limit) || self.min == 0 {
            return Err(io::Error::other(tr(
                "Longueur minimale ou limite incorrecte",
            )));
        }
        let filter = if self.pattern.is_empty() {
            None
        } else {
            Some(
                RegexBuilder::new(&format!(r"\A(?:{})\z", self.pattern))
                    .case_insensitive(self.ignore_case)
                    .size_limit(8 << 20)
                    .build()
                    .map_err(io::Error::other)?,
            )
        };
        let runs = source.mapped_ranges(range)?;
        let total = runs.iter().map(|r| r.end - r.start).sum::<u64>();
        let mut list = List::default();
        let mut part = Candidate::default();
        let mut done = 0;
        let mut checkpoint = 0;
        let ascii = self.encoding == Encoding::Ascii;
        let encoding = if ascii {
            Encoding::Latin1
        } else {
            self.encoding
        };
        for r in runs {
            let mut reader = Decoder::new(source, r.clone(), encoding)?;
            loop {
                let at = reader.position();
                let consumed = done + (at - r.start);
                if consumed >= checkpoint {
                    if !progress(consumed, total) {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            tr("Extraction annulée"),
                        ));
                    }
                    checkpoint = consumed.saturating_add(32 << 10);
                }
                let Some(c) = reader.display_char()? else {
                    break;
                };
                if (!ascii || c.is_ascii()) && self.classes.accepts(c) {
                    part.push(at, c, filter.is_some());
                } else {
                    part.finish(at, c == '\0', self, filter.as_ref(), &mut list);
                }
            }
            part.finish(r.end, false, self, filter.as_ref(), &mut list);
            done += r.end - r.start;
        }
        if !progress(done, total) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Extraction annulée"),
            ));
        }
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scan(config: &Options, bytes: Vec<u8>) -> io::Result<List> {
        let source = Snapshot::bytes(bytes);
        config.scan(&source, 0..source.len(), &mut |_, _| true)
    }
    #[test]
    fn embedded_text_and_null_terminators_across_a_read_boundary() -> io::Result<()> {
        for encoding in Encoding::ALL {
            let label = if matches!(
                encoding,
                Encoding::Ascii | Encoding::Latin1 | Encoding::Legacy(_)
            ) {
                "Result"
            } else {
                "Été 東京 🛰"
            };
            let start = if matches!(encoding, Encoding::Utf32Le | Encoding::Utf32Be) {
                65532
            } else {
                65534
            };
            let mut data = vec![0; start];
            let encoded = encoding.bytes(label)?;
            data.extend(&encoded);
            data.extend(encoding.bytes("\0unfinished")?);
            let config = Options {
                encoding,
                nul: true,
                ..Default::default()
            };
            let source = Snapshot::bytes(data);
            let hits = config.scan(&source, 0..source.len(), &mut |_, _| true)?;
            assert_eq!(hits.total, 1);
            let entry = &hits.entries[0];
            assert_eq!(entry.chars, label.chars().count() as u64);
            assert_eq!(entry.range, start as u64..(start + encoded.len()) as u64);
            assert!(entry.terminated);
            assert_eq!(entry.text(&source, encoding)?, label);
        }
        Ok(())
    }
    #[test]
    fn gaps_invalid_sequences_and_control_classes_are_boundaries() -> io::Result<()> {
        let source = Snapshot::from_regions(vec![
            (0, b"start".to_vec()),
            (16, b"second\xffalpha\nLine\tend\0".to_vec()),
        ])?;
        let mut config = Options::default();
        let hits = config.scan(&source, 0..source.len(), &mut |_, _| true)?;
        assert_eq!(hits.total, 4);
        assert_eq!(hits.entries[1].range, 16..22);
        config.classes.newlines = true;
        config.classes.tabs = true;
        config.nul = true;
        let hits = config.scan(&source, 0..source.len(), &mut |_, _| true)?;
        assert_eq!(hits.total, 1);
        assert_eq!(
            hits.entries[0].text(&source, config.encoding)?,
            "alpha\nLine\tend"
        );
        Ok(())
    }
    #[test]
    fn complete_regex_includes_decoded_text_beyond_preview_and_counts_all() -> io::Result<()> {
        let config = Options {
            ignore_case: true,
            pattern: r"capteur\s+[0-9]+".into(),
            limit: 1,
            ..Default::default()
        };
        let data = "xCapteur 1\0Capteur 2\0Capteur 3xyz\0capteur 456\0";
        let hits = scan(&config, data.as_bytes().to_vec())?;
        assert_eq!(hits.total, 2);
        assert_eq!(hits.entries.len(), 1);
        assert_eq!(hits.entries[0].preview, "Capteur 2");
        assert_eq!(
            scan(
                &config,
                format!("CAPTEUR {}", "1".repeat(4096)).into_bytes()
            )?
            .total,
            1
        );
        assert_eq!(scan(&config, vec![65; FILTER_LIMIT + 1])?.excluded, 1);
        assert!(
            scan(
                &Options {
                    pattern: "(".into(),
                    ..config
                },
                vec![]
            )
            .is_err()
        );
        Ok(())
    }
    #[test]
    fn classes_boundaries_and_cancellation() -> io::Result<()> {
        let config = Options {
            min: 2,
            classes: Classes {
                digits: false,
                spaces: false,
                symbols: false,
                punctuation: false,
                ..Default::default()
            },
            ..Default::default()
        };
        let hits = scan(&config, "Été!42㎏東京 ab。CD".as_bytes().to_vec())?;
        assert_eq!(
            hits.entries
                .iter()
                .map(|e| e.preview.as_str())
                .collect::<Vec<_>>(),
            ["Été", "東京", "ab", "CD"]
        );
        let source = Snapshot::bytes(vec![0; 100_000]);
        let result = config.scan(&source, 0..source.len(), &mut |n, _| n < 20_000);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::Interrupted);
        Ok(())
    }
}
