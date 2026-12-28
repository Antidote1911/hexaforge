use super::*;
use hexaforge_core::language::tr;
use unicode_width::UnicodeWidthChar;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Upper,
    Lower,
    Title,
    Trim,
    RemoveBlank,
    Indent,
    Unindent,
    Spaces,
    Tabify,
    Comment,
    Uncomment,
}
use Change::*;

pub struct Rewrite {
    pub change: Change,
    pub encoding: Encoding,
    pub range: Range<u64>,
    pub tab: u64,
}
impl Rewrite {
    pub fn run(
        &self,
        source: &Snapshot,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<u64> {
        if !(1..=64).contains(&self.tab) {
            return Err(io::Error::other(tr("Taille de tabulation invalide")));
        }
        let mut rd = Decoder::new(source, self.range.clone(), self.encoding)?;
        let mut w = Writer {
            out,
            settings: Conversion {
                to: self.encoding,
                ..Default::default()
            },
            stats: Stats::default(),
            buf: Vec::with_capacity(PAGE + 4),
        };
        let mut new_line = true;
        let mut empty = true;
        let mut was_cr = false;
        let mut skip_lf = false;
        let mut word = false;
        let mut col = 0;
        let mut indent = 0;
        let mut spaces = 0;
        let mut slash = 0;
        let mut pending = None;
        let mut check = self.range.start;
        let len = self.range.end - self.range.start;
        let op = self.change;
        loop {
            let at = rd.position();
            if at >= check || at == self.range.end {
                if !progress(at - self.range.start, len) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Transformation annulée"),
                    ));
                }
                check = at.saturating_add(PAGE as u64);
            }
            let ch = rd.character()?;
            if op == Tabify && ch != Some(' ') {
                for _ in 0..spaces {
                    w.put(' ', at)?;
                }
                spaces = 0;
            }
            if op == Uncomment && slash == 1 && ch != Some('/') {
                w.put('/', at)?;
                slash = 3;
            }
            let Some(c) = ch else {
                break;
            };
            if was_cr && c == '\n' {
                if !skip_lf {
                    w.put(c, at)?;
                }
                was_cr = false;
                continue;
            }
            was_cr = c == '\r';
            if matches!(c, '\r' | '\n' | '\u{85}') {
                skip_lf = op == RemoveBlank && empty;
                if !skip_lf {
                    w.put(c, at)?;
                }
                col = 0;
                indent = 0;
                slash = 0;
                pending = None;
                new_line = true;
                empty = true;
                word = false;
                continue;
            }
            if new_line {
                match op {
                    Indent => w.put('\t', at)?,
                    Comment => {
                        w.put('/', at)?;
                        w.put('/', at)?;
                        w.put(' ', at)?;
                    }
                    _ => {}
                }
                new_line = false;
            }
            let blank = matches!(c, ' ' | '\t');
            if (op == Trim || (op == RemoveBlank && empty)) && blank {
                pending.get_or_insert(at);
                continue;
            }
            if let Some(mut begin) = pending.take() {
                while begin < at {
                    if !progress(at - self.range.start, len) {
                        return Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            tr("Transformation annulée"),
                        ));
                    }
                    let end = at.min(begin.saturating_add(PAGE as u64));
                    w.emit(&source.slice(begin..end)?)?;
                    begin = end;
                }
            }
            empty &= blank;
            match op {
                Upper => {
                    for value in c.to_uppercase() {
                        w.put(value, at)?;
                    }
                }
                Lower => {
                    for value in c.to_lowercase() {
                        w.put(value, at)?;
                    }
                }
                Title => {
                    if word {
                        for value in c.to_lowercase() {
                            w.put(value, at)?;
                        }
                    } else {
                        for value in c.to_uppercase() {
                            w.put(value, at)?;
                        }
                    }
                    word = c.is_alphanumeric() || c == '_';
                }
                Unindent if indent < self.tab => {
                    if c == ' ' {
                        indent += 1;
                    } else {
                        indent = self.tab;
                        if c != '\t' {
                            w.put(c, at)?;
                        }
                    }
                }
                Uncomment if slash < 3 => {
                    if slash < 2 && c == '/' {
                        slash += 1;
                    } else if slash == 0 && blank {
                        w.put(c, at)?;
                    } else {
                        if slash != 2 || c != ' ' {
                            w.put(c, at)?;
                        }
                        slash = 3;
                    }
                }
                Spaces | Tabify => {
                    let width = if c == '\t' {
                        self.tab - col % self.tab
                    } else {
                        c.width().unwrap_or(1).max(1) as u64
                    };
                    col += width;
                    if op == Spaces && c == '\t' {
                        for _ in 0..width {
                            w.put(' ', at)?;
                        }
                    } else if op == Tabify && c == ' ' {
                        spaces += 1;
                        if col.is_multiple_of(self.tab) {
                            w.put(if spaces > 1 { '\t' } else { ' ' }, at)?;
                            spaces = 0;
                        }
                    } else {
                        w.put(c, at)?;
                    }
                }
                _ => w.put(c, at)?,
            }
        }
        w.out.write_all(&w.buf)?;
        Ok(w.stats.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check(change: Change, input: &str, want: &str) -> io::Result<()> {
        for encoding in [Utf8, Utf16Be, Utf32Le] {
            let source = Snapshot::bytes(encoding.bytes(input)?);
            let plan = Rewrite {
                change,
                range: 0..source.len(),
                encoding,
                tab: 4,
            };
            let mut out = vec![];
            let n = plan.run(&source, &mut out, &mut |_, _| true)?;
            assert_eq!(out, encoding.bytes(want)?, "{change:?}");
            assert_eq!(n, out.len() as u64);
        }
        Ok(())
    }
    #[test]
    fn unicode_expansion_and_case_mapping() -> io::Result<()> {
        check(Upper, "straße", "STRASSE")?;
        check(Lower, "ÉTÉ — À", "été — à")?;
        check(
            Title,
            "éLÈVE du NORD\r\nau revoir",
            "Élève Du Nord\r\nAu Revoir",
        )?;
        Ok(())
    }
    #[test]
    fn mixed_line_endings_no_unbounded_pending_whitespace() -> io::Result<()> {
        check(RemoveBlank, "\r\n \t\r\n a  \n\rb\u{85}\t", " a  \nb\u{85}")?;
        check(Trim, " \tA B \r\n \n c\t", " \tA B\r\n\n c")?;
        check(
            Trim,
            &format!("A{}b{}", " ".repeat(PAGE + 2), "\t".repeat(PAGE)),
            &format!("A{}b", " ".repeat(PAGE + 2)),
        )?;
        Ok(())
    }
    #[test]
    fn indentation_tab_stops_and_comments() -> io::Result<()> {
        check(Spaces, "界\tA\tB", "界  A   B")?;
        check(Tabify, "界  A   B", "界\tA\tB")?;
        check(Indent, "a\r\n\nb", "\ta\r\n\n\tb")?;
        check(Unindent, "\t a\r\n     b\nc", " a\r\n b\nc")?;
        check(Comment, "a\r\n\rb", "// a\r\n\r// b")?;
        check(Uncomment, "// a\n  //b\r/c\r/", "a\n  b\r/c\r/")?;
        Ok(())
    }
}
