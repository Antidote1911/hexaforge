use super::{
    Encoding, Key, MAX_KEY, MAX_ROWS, Progress, Range, Rows, Snapshot, check, io, number::Number,
};
use crate::text::Decoder;
use hexaforge_core::language::tr;
use hexaforge_core::say;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Delimited {
    pub separator: String,
    pub field: usize,
    pub quotes: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    pub encoding: Encoding,
    pub column: usize,
    pub csv: Option<Delimited>,
    pub header: bool,
    pub trim: bool,
    pub match_case: bool,
    pub numeric: bool,
    pub dedup: bool,
    pub skip_empty: bool,
}
impl Default for Lines {
    fn default() -> Self {
        Self {
            encoding: Encoding::Utf8,
            column: 1,
            csv: None,
            header: false,
            trim: false,
            match_case: true,
            numeric: false,
            dedup: false,
            skip_empty: false,
        }
    }
}
#[derive(Default)]
struct Record {
    body: String,
    selected: Option<String>,
    index: usize,
    quoted: bool,
    closed: bool,
    after_quote: usize,
    bytes: usize,
    nonspace: bool,
}
impl Record {
    fn next_field(&mut self, csv: &Delimited) {
        self.index += 1;
        if self.index == csv.field {
            self.selected = Some(std::mem::take(&mut self.body));
        } else {
            self.body.clear()
        }
        self.closed = false;
        self.after_quote = 0;
    }
    fn put(&mut self, c: char, csv: Option<&Delimited>, at: u64) -> io::Result<()> {
        self.nonspace |= !c.is_whitespace();
        self.bytes += c.len_utf8();
        if self.bytes > MAX_KEY {
            return Err(io::Error::other(tr(
                "Ligne ou enregistrement CSV supérieur à 4 Mio après décodage",
            )));
        }
        let Some(csv) = csv else {
            self.body.push(c);
            return Ok(());
        };
        if self.quoted {
            if c == '"' {
                self.quoted = false;
                self.closed = true;
            } else {
                self.body.push(c)
            }
        } else if self.closed {
            if self.after_quote == 0 && c == '"' {
                self.quoted = true;
                self.closed = false;
                self.body.push('"');
            } else if csv.separator[self.after_quote..].starts_with(c) {
                self.after_quote += c.len_utf8();
                if self.after_quote == csv.separator.len() {
                    self.next_field(csv)
                }
            } else {
                return Err(io::Error::other(say!(
                    "Séparateur attendu après les guillemets à 0x{at:X}" => "Expected a separator after the quotation marks at 0x{at:X}"
                )));
            }
        } else if csv.quotes && c == '"' {
            if !self.body.is_empty() {
                return Err(io::Error::other(
                    say!("Guillemet inattendu à 0x{at:X}" => "Unexpected quotation mark at 0x{at:X}"),
                ));
            }
            self.quoted = true;
        } else {
            self.body.push(c);
            if self.body.ends_with(&csv.separator) {
                self.body.truncate(self.body.len() - csv.separator.len());
                self.next_field(csv);
            }
        }
        Ok(())
    }
    fn finish(mut self, settings: &Lines, at: u64) -> io::Result<Key> {
        if self.quoted || self.after_quote != 0 {
            return Err(io::Error::other(say!(
                "Champ CSV incomplet dans l’enregistrement à 0x{at:X}" => "Incomplete CSV field in the record at 0x{at:X}"
            )));
        }
        if let Some(csv) = &settings.csv {
            self.next_field(csv);
            self.body = self.selected.unwrap_or_default();
        }
        let start = if settings.column == 1 {
            0
        } else {
            self.body
                .char_indices()
                .nth(settings.column - 1)
                .map_or(self.body.len(), |(i, _)| i)
        };
        let text = &self.body[start..];
        let key = if settings.trim {
            text.trim_start()
        } else {
            text
        };
        Ok(if settings.numeric {
            Key::Number(Number::parse(key))
        } else if settings.match_case {
            Key::Text(key.into())
        } else {
            Key::Text(key.to_lowercase())
        })
    }
}
impl Lines {
    pub(super) fn collect(
        &self,
        source: &Snapshot,
        scope: &mut Range<u64>,
        progress: Progress<'_>,
    ) -> io::Result<Rows> {
        if self.column == 0 {
            return Err(io::Error::other(tr(
                "La première colonne porte le numéro 1",
            )));
        }
        if let Some(csv) = &self.csv
            && (csv.field == 0
                || csv.separator.is_empty()
                || csv.separator.len() > 64
                || csv.separator.contains(['\n', '\r', '\u{85}'])
                || (csv.quotes && csv.separator.contains('"')))
        {
            return Err(io::Error::other(tr(
                "Choisissez un champ à partir de 1 et un séparateur valide de 1 à 64 octets",
            )));
        }
        let bom = self.encoding.bom();
        if scope.start == 0
            && scope.end >= bom.len() as u64
            && source.slice(0..bom.len() as u64)? == bom
        {
            scope.start = bom.len() as u64;
        }
        let mut reader = Decoder::new(source, scope.clone(), self.encoding)?;
        let mut rows = Rows::default();
        let mut start = scope.start;
        let mut line = start;
        let end = scope.end;
        let mut header = self.header;
        let mut finish = |r: Record, body_end: u64, next: u64| -> io::Result<()> {
            if rows.endings.len() >= MAX_ROWS {
                return Err(io::Error::other(tr("Limite de 500 000 lignes par tri")));
            }
            let empty = r.bytes == 0 || (self.trim && !r.nonspace);
            let key = r.finish(self, line)?;
            if header {
                header = false;
                scope.start = next;
            } else {
                if !self.skip_empty || !empty {
                    rows.push(line..body_end, key)?
                }
                rows.endings.push(body_end..next);
            }
            line = next;
            Ok(())
        };
        let mut current = Record::default();
        let mut cr = None;
        let mut probe = start;
        let origin = start;
        loop {
            let at = reader.position();
            if at >= probe || at == end {
                check(progress, at - origin, end - origin)?;
                probe = at.saturating_add(64 << 10);
            }
            let ch = reader.character()?;
            if let Some(stop) = cr.take() {
                start = if ch == Some('\n') {
                    reader.position()
                } else {
                    at
                };
                finish(std::mem::take(&mut current), stop, start)?;
                if ch == Some('\n') {
                    continue;
                }
            }
            match ch {
                None => {
                    if at > start {
                        finish(current, at, at)?
                    }
                    break;
                }
                Some('\r') if !current.quoted => cr = Some(at),
                Some('\n' | '\u{85}') if !current.quoted => {
                    start = reader.position();
                    finish(std::mem::take(&mut current), at, start)?;
                }
                Some(c) => current.put(c, self.csv.as_ref(), at)?,
            }
        }
        Ok(rows)
    }
}
