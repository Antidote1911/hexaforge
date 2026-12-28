use super::{Options, Pattern, Program, Style};
use hexaforge_core::Snapshot;
use hexaforge_core::language::tr;
use hexaforge_editor::text::{Decoder, Encoding};
use std::io;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: u32,
    pub end: u32,
    pub style: Style,
}
struct Line {
    chars: Vec<char>,
    offsets: Vec<u32>,
    colors: Vec<Option<Style>>,
}
struct Scan {
    remaining: usize,
    active: Option<usize>,
    spans: Vec<Span>,
}
impl Scan {
    fn tick(&mut self) -> io::Result<()> {
        self.remaining = self.remaining.checked_sub(1).ok_or_else(|| {
            io::Error::other(tr("Limite de calcul des règles de coloration atteinte"))
        })?;
        Ok(())
    }
}
fn apply_style(cells: &mut [Option<Style>], style: Style) {
    for cell in cells {
        *cell = Some(Style {
            foreground: style.foreground.or_else(|| cell.and_then(|s| s.foreground)),
            background: style.background.or_else(|| cell.and_then(|s| s.background)),
        });
    }
}
fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
impl Line {
    fn new() -> Self {
        Self {
            chars: vec![],
            offsets: vec![],
            colors: vec![],
        }
    }
    fn matches(
        &self,
        pos: usize,
        needle: &[char],
        flags: Options,
        scan: &mut Scan,
    ) -> io::Result<bool> {
        scan.tick()?;
        let Some(text) = self.chars.get(pos..pos + needle.len()) else {
            return Ok(false);
        };
        if flags.word
            && ((pos > 0 && word(self.chars[pos - 1]))
                || self.chars.get(pos + needle.len()).is_some_and(|&c| word(c)))
        {
            return Ok(false);
        }
        for (&a, &b) in text.iter().zip(needle) {
            scan.tick()?;
            if a != b && !(flags.ignore_case && a.to_lowercase().eq(b.to_lowercase())) {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn paint(&mut self, program: &Program, number: u64, scan: &mut Scan) -> io::Result<()> {
        let n = self.chars.len();
        if n == 0 {
            return Ok(());
        }
        self.colors.clear();
        self.colors.resize(n, None);
        for apply in &program.apply {
            if apply.line.is_some_and(|line| line != number) {
                continue;
            }
            let start = apply.start.min(n as u64) as usize;
            let end = apply
                .start
                .saturating_add(apply.count.unwrap_or(n as u64))
                .min(n as u64) as usize;
            apply_style(&mut self.colors[start..end], apply.style);
        }
        let mut pos = 0;
        'scan: while pos < n && !program.rules.is_empty() {
            for (i, rule) in program.rules.iter().enumerate() {
                if scan.active.is_some_and(|j| j != i) {
                    continue;
                }
                let end = match &rule.pattern {
                    Pattern::Words(list) => {
                        let mut len = 0;
                        for term in &list.terms {
                            if !term.is_empty() && self.matches(pos, term, rule.options, scan)? {
                                len = term.len();
                                break;
                            }
                        }
                        if len == 0 {
                            continue;
                        }
                        pos + len
                    }
                    Pattern::Comment(open) => {
                        if !self.matches(pos, open, rule.options, scan)? {
                            continue;
                        }
                        n
                    }
                    Pattern::Pair { open, close, multi } => {
                        let mut next = pos;
                        if scan.active.is_none() {
                            if !self.matches(pos, open, rule.options, scan)? {
                                continue;
                            }
                            next += open.len();
                            if *multi {
                                scan.active = Some(i);
                            }
                        }
                        while next < n {
                            if rule.options.escaped && self.chars[next] == '\\' {
                                next = (next + 2).min(n);
                            } else if self.matches(next, close, rule.options, scan)? {
                                next += close.len();
                                scan.active = None;
                                break;
                            } else {
                                next += 1;
                            }
                        }
                        next
                    }
                };
                apply_style(&mut self.colors[pos..end], rule.style);
                pos = end;
                continue 'scan;
            }
            pos += 1;
        }
        let mut i = 0;
        while i < n {
            let from = i;
            let style = self.colors[i];
            i += 1;
            while i < n && self.colors[i] == style {
                i += 1;
            }
            if let Some(style) = style {
                if scan.spans.len() >= 100_000 {
                    return Err(io::Error::other(tr("Coloration limitée à 100 000 plages")));
                }
                scan.spans.push(Span {
                    start: self.offsets[from],
                    end: self.offsets[i],
                    style,
                });
            }
        }
        self.chars.clear();
        self.offsets.clear();
        Ok(())
    }
}
impl Program {
    pub fn paint(
        &self,
        source: &Snapshot,
        encoding: Encoding,
        start: u64,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Vec<Span>> {
        if source.len() > 1 << 20 {
            return Err(io::Error::other(tr(
                "Coloration par modèle limitée à 1 Mio",
            )));
        }
        let mut rd = Decoder::new(source, start..source.len(), encoding)?;
        let mut scan = Scan {
            remaining: 64_000_000,
            active: None,
            spans: vec![],
        };
        let mut line = Line::new();
        let mut number = 0;
        let mut cr = false;
        let mut next = 0;
        loop {
            let at = rd.position();
            if at >= next {
                if !progress(at, source.len()) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Coloration annulée"),
                    ));
                }
                next = at + 8192;
            }
            let Some(c) = rd.display_char()? else {
                break;
            };
            if c == '\n' && cr {
                cr = false;
                continue;
            }
            cr = c == '\r';
            if matches!(c, '\r' | '\n' | '\u{85}') {
                line.paint(self, number, &mut scan)?;
                number += 1;
            } else {
                if line.offsets.is_empty() {
                    line.offsets.push(at as u32);
                }
                line.offsets.push(rd.position() as u32);
                line.chars.push(c);
            }
        }
        line.paint(self, number, &mut scan)?;
        if !progress(source.len(), source.len()) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Coloration annulée"),
            ));
        }
        Ok(scan.spans)
    }
}
