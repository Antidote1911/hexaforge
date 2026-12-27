use super::Index;
use crate::theme::*;
use eframe::egui::Color32;
use hexaforge_editor::{
    lines::{Glyph, Row},
    text::Ending,
};
use std::{io, sync::Arc};
mod catalog;
mod markup;
mod rules;
pub(crate) use catalog::{Detection, Syntax};
#[cfg(test)]
use std::path::Path;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Keyword,
    Type,
    Literal,
    Name,
    Function,
    Text,
    Comment,
    Key,
    Heading,
    Strong,
    Link,
    Url,
    Attribute,
}
impl Class {
    fn color(self) -> Color32 {
        let c = colors();
        match self {
            Self::Keyword => c.accent,
            Self::Type | Self::Strong => c.value,
            Self::Literal => c.warning,
            Self::Name => c.text,
            Self::Comment => c.muted,
            Self::Text => readable(189, 216, 139),
            Self::Function => readable(206, 173, 255),
            Self::Key => readable(172, 209, 248),
            Self::Heading => readable(236, 214, 120),
            Self::Link => readable(255, 138, 160),
            Self::Url => readable(137, 196, 250),
            Self::Attribute => readable(249, 202, 157),
        }
    }
}

impl Syntax {
    pub fn model(self) -> bool {
        matches!(self, Self::Pattern | Self::Template)
    }
    /// Words of the two template languages. Other languages use `rules`.
    pub(super) fn classify(self, s: &str) -> Class {
        let keyword = match self {
            Self::Template => matches!(
                s,
                "local"
                    | "LittleEndian"
                    | "BigEndian"
                    | "FSeek"
                    | "FTell"
                    | "FEof"
                    | "FileSize"
                    | "Printf"
                    | "ReadBytes"
                    | "ReadUInt"
                    | "ReadUByte"
            ),
            Self::Pattern => matches!(
                s,
                "fn" | "le"
                    | "be"
                    | "bitfield"
                    | "import"
                    | "in"
                    | "out"
                    | "parent"
                    | "this"
                    | "addressof"
                    | "sizeof"
                    | "padding"
                    | "match"
                    | "try"
                    | "catch"
            ),
            _ => false,
        };
        if keyword
            || matches!(
                s,
                "return"
                    | "if"
                    | "else"
                    | "while"
                    | "for"
                    | "in"
                    | "break"
                    | "continue"
                    | "try"
                    | "throw"
                    | "switch"
                    | "case"
                    | "default"
                    | "do"
                    | "static"
                    | "const"
                    | "struct"
                    | "enum"
                    | "union"
                    | "typedef"
                    | "using"
                    | "namespace"
                    | "template"
                    | "class"
                    | "public"
                    | "private"
                    | "virtual"
                    | "new"
                    | "include"
                    | "define"
                    | "true"
                    | "false"
                    | "nullptr"
            )
        {
            Class::Keyword
        } else if matches!(
            s,
            "char"
                | "unsigned"
                | "signed"
                | "int"
                | "uint"
                | "short"
                | "ushort"
                | "long"
                | "ulong"
                | "byte"
                | "ubyte"
                | "bool"
                | "void"
                | "double"
                | "float"
                | "str"
                | "string"
                | "String"
                | "usize"
                | "isize"
                | "wchar_t"
                | "BYTE"
                | "WORD"
                | "DWORD"
        ) || s.strip_prefix(['i', 'u', 's', 'f']).is_some_and(|width| {
            matches!(width, "8" | "16" | "24" | "32" | "48" | "64" | "96" | "128")
        }) {
            Class::Type
        } else {
            Class::Name
        }
    }
}

/// What a line leaves open for the next one.
#[derive(Clone, Copy, Default, PartialEq)]
enum State {
    #[default]
    Normal,
    Line,
    /// Comment closed by this mark.
    Block(&'static str),
    Quote(char, bool),
    /// String that may span lines, closed by this many quotes.
    Long(char, usize),
    Heading,
    Fence(char, usize),
    Tag(Option<&'static str>),
    TagQuote(char, Option<&'static str>),
    /// Content of an HTML element that holds no tags.
    Embedded(&'static str),
}

/// Lexer position between two lines, kept while the view does not move.
#[derive(Clone, Copy)]
pub(super) struct Position {
    state: State,
    /// At the beginning of a logical line, not of a wrapped segment.
    fresh: bool,
}

pub(crate) struct Lexer {
    at: Position,
    colors: Vec<Color32>,
}
impl Default for Lexer {
    fn default() -> Self {
        Self::resume(Position {
            state: State::Normal,
            fresh: true,
        })
    }
}

fn starts(cells: &[Glyph], i: usize, mark: &str) -> bool {
    let mut n = i;
    mark.chars().all(|c| {
        n += 1;
        cells.get(n - 1).is_some_and(|g| g.c == c)
    })
}
fn find(cells: &[Glyph], from: usize, mark: &str) -> Option<usize> {
    (from..cells.len()).find(|&i| starts(cells, i, mark))
}
fn run(cells: &[Glyph], i: usize, test: impl Fn(char) -> bool) -> usize {
    cells[i..].iter().take_while(|g| test(g.c)).count()
}
fn next_visible(cells: &[Glyph], i: usize) -> Option<char> {
    cells[i.min(cells.len())..]
        .iter()
        .map(|g| g.c)
        .find(|c| !c.is_whitespace())
}
fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

impl Lexer {
    pub(super) fn resume(at: Position) -> Self {
        Self { at, colors: vec![] }
    }
    pub(super) fn position(&self) -> Position {
        self.at
    }
    /// For a page whose first row continues a wrapped line.
    pub(super) fn inside_line(&mut self) {
        self.at.fresh = false;
    }

    pub fn preview(&mut self, syntax: Syntax, line: &str) -> &[Color32] {
        let cells: Vec<_> = line
            .char_indices()
            .map(|(i, c)| Glyph {
                c,
                begin: i as u64,
                end: (i + c.len_utf8()) as u64,
                col: i as u64,
                width: 1,
            })
            .collect();
        self.paint(syntax, &cells, Ending::Lf)
    }

    /// Colours whole logical lines, so that a link or a word cut by the visual
    /// wrap keeps its colour, then gives each row its part.
    pub(super) fn rows(&mut self, syntax: Syntax, rows: &[Row]) -> Vec<Vec<Color32>> {
        let mut out = Vec::with_capacity(rows.len());
        let mut cells: Vec<Glyph> = vec![];
        for line in rows.split_inclusive(|r| r.ending != Ending::Keep) {
            cells.clear();
            for row in line {
                cells.extend_from_slice(&row.cells);
            }
            let ending = line.last().map_or(Ending::Keep, |r| r.ending);
            let mut colors = self.paint(syntax, &cells, ending);
            for row in line {
                let (own, rest) = colors.split_at(row.cells.len().min(colors.len()));
                out.push(own.to_vec());
                colors = rest;
            }
        }
        out
    }

    pub fn paint(&mut self, syntax: Syntax, cells: &[Glyph], ending: Ending) -> &[Color32] {
        self.colors.clear();
        if syntax == Syntax::Plain {
            return &self.colors;
        }
        self.colors.resize(cells.len(), colors().text);
        match syntax {
            Syntax::Markdown => self.markdown(cells),
            Syntax::Html | Syntax::Xml => self.markup(cells),
            Syntax::Css => self.css(cells),
            Syntax::Yaml => self.yaml(cells),
            _ => self.code(syntax, cells),
        }
        self.at.fresh = ending != Ending::Keep;
        if self.at.fresh {
            self.at.state = match self.at.state {
                // A final backslash continues the string.
                State::Quote(q, true) => State::Quote(q, false),
                State::Line | State::Quote(..) | State::Heading => State::Normal,
                state => state,
            };
        }
        &self.colors
    }
    fn fill(&mut self, range: std::ops::Range<usize>, class: Class) {
        let end = range.end.min(self.colors.len());
        self.colors[range.start.min(end)..end].fill(class.color());
    }
    /// Continues a comment or a string. Returns where normal text resumes.
    fn continued(&mut self, cells: &[Glyph], i: usize, raw: bool) -> Option<usize> {
        let (end, class) = match self.at.state {
            State::Line => (None, Class::Comment),
            State::Block(close) => (
                find(cells, i, close).map(|n| n + close.chars().count()),
                Class::Comment,
            ),
            State::Long(q, count) => {
                let mut n = i;
                let end = loop {
                    if n >= cells.len() {
                        break None;
                    }
                    if cells[n].c == '\\' && !raw {
                        n += 2;
                    } else if cells[n..].len() >= count
                        && cells[n..n + count].iter().all(|g| g.c == q)
                    {
                        break Some(n + count);
                    } else {
                        n += 1;
                    }
                };
                (end, Class::Text)
            }
            State::Quote(q, mut escaped) => {
                let mut end = None;
                for (n, g) in cells.iter().enumerate().skip(i) {
                    if !escaped && g.c == q {
                        end = Some(n + 1);
                        break;
                    }
                    escaped = !escaped && !raw && g.c == '\\';
                }
                self.at.state = State::Quote(q, escaped);
                (end, Class::Text)
            }
            _ => return Some(i),
        };
        self.fill(i..end.unwrap_or(cells.len()), class);
        if end.is_some() {
            self.at.state = State::Normal;
        }
        end
    }

    fn code(&mut self, syntax: Syntax, cells: &[Glyph]) {
        let rules = rules::of(syntax);
        let json = matches!(syntax, Syntax::Json | Syntax::Json5);
        let mut word = String::new();
        let mut declared = None;
        let mut i = 0;
        while i < cells.len() {
            if self.at.state != State::Normal {
                let raw = match self.at.state {
                    State::Quote('\'', _) => rules.raw_quote,
                    State::Long('`', _) => syntax == Syntax::Go,
                    _ => false,
                };
                match self.continued(cells, i, raw) {
                    Some(next) => i = next,
                    None => return,
                }
                continue;
            }
            let c = cells[i].c;
            let next = cells.get(i + 1).map(|g| g.c);
            let spaced = i == 0 && self.at.fresh || i > 0 && cells[i - 1].c.is_whitespace();
            let first = self.at.fresh && cells[..i].iter().all(|g| g.c.is_whitespace());
            if let Some((open, close)) = rules.block.filter(|b| starts(cells, i, b.0)) {
                let n = open.chars().count();
                self.fill(i..i + n, Class::Comment);
                self.at.state = State::Block(close);
                i += n;
            } else if rules.line.iter().any(|m| starts(cells, i, m))
                && (syntax != Syntax::Bash || spaced)
            {
                self.at.state = State::Line;
            } else if c == '#' && rules.directive && first {
                let start = i;
                i += 1;
                i += run(cells, i, |c| c == ' ' || c == '\t');
                let name = i;
                i += run(cells, i, word_char);
                self.fill(start..i, Class::Keyword);
                let include = starts(cells, name, "include") || starts(cells, name, "import");
                if include
                    && let Some(open) = find(cells, i, "<")
                    && let Some(close) = find(cells, open, ">")
                {
                    self.fill(open..close + 1, Class::Text);
                    i = close + 1;
                }
            } else if c == '#' && syntax == Syntax::Rust && matches!(next, Some('[' | '!')) {
                let end = find(cells, i, "]").map_or(cells.len(), |n| n + 1);
                self.fill(i..end, Class::Attribute);
                i = end;
            } else if rules.quotes.contains(c) {
                if json
                    && let Some(end) = closing(cells, i)
                    && next_visible(cells, end) == Some(':')
                {
                    self.fill(i..end, Class::Key);
                    i = end;
                    continue;
                }
                let triple = rules.triple && run(cells, i, |x| x == c) >= 3;
                let n = if triple { 3 } else { 1 };
                self.at.state = if triple {
                    State::Long(c, 3)
                } else {
                    State::Quote(c, false)
                };
                self.fill(i..i + n, Class::Text);
                i += n;
            } else if c == '`' && rules.tick {
                self.fill(i..i + 1, Class::Text);
                self.at.state = State::Long('`', 1);
                i += 1;
            } else if c == '\'' {
                // Character literal, not a lifetime, a prime or a quoted symbol.
                let end = if next == Some('\\') {
                    find(cells, i + 3, "'").filter(|n| n - i <= 12)
                } else {
                    (cells.get(i + 2).map(|g| g.c) == Some('\'')).then_some(i + 2)
                };
                if let Some(end) = end {
                    self.fill(i..end + 1, Class::Text);
                    i = end + 1;
                } else {
                    let n = 1 + run(cells, i + 1, word_char);
                    if syntax == Syntax::Rust {
                        self.fill(i..i + n, Class::Type);
                    }
                    i += n;
                }
            } else if c == '$' && rules.dollar {
                let n = match next {
                    Some('{') => find(cells, i, "}").map_or(cells.len(), |n| n + 1) - i,
                    Some('(') if syntax == Syntax::Make => {
                        find(cells, i, ")").map_or(cells.len(), |n| n + 1) - i
                    }
                    Some(c) if word_char(c) => 1 + run(cells, i + 1, word_char),
                    Some('@' | '#' | '?' | '*' | '<' | '^') => 2,
                    _ => 1,
                };
                if n > 1 {
                    self.fill(i..i + n, Class::Key);
                }
                i += n;
            } else if c == '\\' && syntax == Syntax::Latex {
                let n = 1 + run(cells, i + 1, char::is_alphabetic).max(1);
                self.fill(i..i + n, Class::Keyword);
                i += n;
            } else if c == '@' && next.is_some_and(word_char) {
                let n = 1 + run(cells, i + 1, word_char);
                self.fill(i..i + n, Class::Attribute);
                i += n;
            } else if c.is_ascii_digit() {
                let start = i;
                while i < cells.len()
                    && (word_char(cells[i].c)
                        || cells[i].c == '.' && cells.get(i + 1).is_some_and(|g| g.c != '.')
                        || cells[i].c == '\''
                            && syntax == Syntax::Cpp
                            && cells.get(i + 1).is_some_and(|g| g.c.is_ascii_hexdigit()))
                {
                    i += 1;
                }
                self.fill(start..i.max(start + 1), Class::Literal);
                i = i.max(start + 1);
            } else if c.is_alphabetic() || c == '_' {
                let start = i;
                i += run(cells, i, word_char);
                word.clear();
                word.extend(cells[start..i].iter().map(|g| g.c));
                let after = next_visible(cells, i);
                let class = if json && after == Some(':') {
                    Class::Key
                } else if syntax == Syntax::Make && first && after == Some(':') {
                    Class::Function
                } else {
                    let found = if syntax.model() {
                        syntax.classify(&word)
                    } else {
                        rules.class(&word)
                    };
                    let called = cells.get(i).is_some_and(|g| g.c == '(')
                        || syntax == Syntax::Rust && starts(cells, i, "!");
                    match (found, declared) {
                        (Class::Name, Some(class)) => class,
                        (Class::Name, _) if called && !starts(cells, i, "!=") => Class::Function,
                        (Class::Name, _) if rules.names => rules::named(&word),
                        (class, _) => class,
                    }
                };
                declared = match word.as_str() {
                    _ if class != Class::Keyword => None,
                    "fn" | "def" | "func" | "function" | "fun" | "defun" => Some(Class::Function),
                    "struct" | "class" | "enum" | "union" | "trait" | "interface" => {
                        Some(Class::Type)
                    }
                    _ => None,
                };
                self.fill(start..i, class);
            } else {
                i += 1;
            }
        }
    }
}
/// Lexer position at the first visible row. It is computed again only when the
/// view moves, so it can read far enough above to find an open comment.
#[derive(Default)]
pub(super) struct Context(Option<(Arc<Index>, Syntax, u64, Position)>);
impl Context {
    pub fn lexer(&mut self, idx: &Arc<Index>, syntax: Syntax, top: u64) -> io::Result<Lexer> {
        if let Some((old, language, row, at)) = &self.0
            && Arc::ptr_eq(old, idx)
            && (*language, *row) == (syntax, top)
        {
            return Ok(Lexer::resume(*at));
        }
        let above = top.min(1024).min((1 << 18) / idx.layout.columns.max(1));
        let rows = idx.page(top - above, above)?;
        let mut lexer = Lexer::default();
        if rows.first().is_some_and(|r| r.column > 0) {
            lexer.inside_line();
        }
        lexer.rows(syntax, &rows);
        self.0 = Some((idx.clone(), syntax, top, lexer.position()));
        Ok(lexer)
    }
}
/// End of the string opened at `i`, on the same line.
fn closing(cells: &[Glyph], i: usize) -> Option<usize> {
    let mut n = i + 1;
    while let Some(g) = cells.get(n) {
        match g.c {
            '\\' => n += 2,
            c if c == cells[i].c => return Some(n + 1),
            _ => n += 1,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    fn glyphs(s: &str) -> Vec<Glyph> {
        s.chars()
            .enumerate()
            .map(|(i, c)| Glyph {
                c,
                begin: i as u64,
                end: i as u64 + 1,
                col: i as u64,
                width: 1,
            })
            .collect()
    }
    #[test]
    fn names_comments_strings_and_wrap() {
        assert_eq!(Syntax::detect(Some(Path::new("x.HEXPAT"))), Syntax::Pattern);
        assert_eq!(Syntax::detect(Some(Path::new("x.bt"))), Syntax::Template);
        let mut lexer = Lexer::default();
        let result = lexer.paint(Syntax::Pattern, &glyphs("le u32 n @ 0x20; /*"), Ending::Lf);
        assert_eq!(
            (result[0], result[3], result[11]),
            (colors().accent, colors().value, colors().warning)
        );
        let result = lexer.paint(Syntax::Pattern, &glyphs("struct */ fn f()"), Ending::Lf);
        assert_eq!((result[0], result[10]), (colors().muted, colors().accent));
        let result = lexer.paint(Syntax::Python, &glyphs("x = \"#\" # test"), Ending::Keep);
        assert_ne!(result[5], colors().muted);
        assert_eq!(result[8], colors().muted);
        assert_eq!(
            lexer.paint(Syntax::Python, &glyphs("def"), Ending::Lf)[1],
            colors().muted
        );
        assert_eq!(
            lexer.paint(Syntax::Python, &glyphs("def"), Ending::Lf)[1],
            colors().accent
        );
    }
    /// One letter per character, to compare whole lines.
    fn map(lexer: &mut Lexer, syntax: Syntax, line: &str) -> String {
        let classes = [
            (Class::Keyword, 'k'),
            (Class::Type, 't'),
            (Class::Literal, 'n'),
            (Class::Name, '.'),
            (Class::Comment, 'c'),
            (Class::Text, 's'),
            (Class::Function, 'f'),
            (Class::Key, 'y'),
            (Class::Heading, 'h'),
            (Class::Link, 'l'),
            (Class::Url, 'u'),
            (Class::Attribute, 'a'),
        ];
        lexer
            .preview(syntax, line)
            .iter()
            .map(|c| classes.iter().find(|(k, _)| k.color() == *c).unwrap().1)
            .collect()
    }
    #[test]
    fn each_language_keeps_its_own_marks() {
        use Syntax::*;
        for (syntax, lines) in [
            (
                Markdown,
                &[
                    ("## Titre 2", "hhhhhhhhhh"),
                    ("l'an 27, d'or // x", ".................."),
                    ("**Oui** l'a", "ttttttt...."),
                    ("a [b](http://c) d", "..lll.uuuuuuuu..."),
                    ("- `x*y` 2 * 3 * 4", "k.sssss.........."),
                    ("snake_case_x", "............"),
                    ("> cité", "cccccc"),
                    ("```c", "ssss"),
                    ("# non", "sssss"),
                    ("```", "sss"),
                    ("voir https://a.b.", ".....uuuuuuuuuuu."),
                ][..],
            ),
            (
                Html,
                &[
                    ("l'<b id=\"x\">a // b", "..tt.aa.ssst......"),
                    ("<!-- a", "cccccc"),
                    ("b --> &lt;", "ccccc.nnnn"),
                ],
            ),
            (
                Css,
                &[
                    (".a { color: #fff; }", "tt...yyyyy..nnnn..."),
                    ("url: http://x", "yyy.........."),
                ],
            ),
            (
                Yaml,
                &[
                    ("nom: l'an n#1 # c", "yyy.......... ccc"),
                    ("- on: true", "k.yy..nnnn"),
                ],
            ),
            (Json, &[("{\"a\": \"b\", 1}", ".yyy..sss..n.")]),
            (
                Rust,
                &[
                    ("fn f<'a>(c: 'x')", "kk.f.tt.....sss."),
                    ("#[test] 0..9", "aaaaaaa.n..n"),
                ],
            ),
            (
                Cpp,
                &[
                    ("#include <a.h>", "kkkkkkkk.sssss"),
                    ("1'000 /* a", "nnnnn.cccc"),
                    ("*/ MAX", "cc.nnn"),
                ],
            ),
            (
                Python,
                &[("x = \"\"\"a", "....ssss"), ("b\"\"\" None", "ssss.nnnn")],
            ),
            (Bash, &[("a#b $X 'l' # c", "....yy.sss.ccc")]),
            (Sql, &[("SELECT 'a' -- b", "kkkkkk.sss.cccc")]),
        ] {
            let mut lexer = Lexer::default();
            for (line, expected) in lines {
                let got = map(&mut lexer, syntax, line);
                assert_eq!(got, expected.replace(' ', "."), "{syntax:?} · {line}");
            }
        }
    }
    #[test]
    fn a_wrapped_link_is_coloured_like_a_whole_one() {
        let text = "[manuel](http://exemple)";
        let cells = glyphs(text);
        let row = |cells: &[Glyph], ending| Row {
            index: 0,
            number: 0,
            column: 0,
            start: 0,
            content_end: 0,
            end: 0,
            ending,
            cells: cells.to_vec(),
            width: 0,
        };
        let rows = [
            row(&cells[..5], Ending::Keep),
            row(&cells[5..12], Ending::Keep),
            row(&cells[12..], Ending::Lf),
        ];
        let parts = Lexer::default().rows(Syntax::Markdown, &rows);
        assert_eq!(parts.iter().map(Vec::len).collect::<Vec<_>>(), [5, 7, 12]);
        assert_eq!(
            parts.concat(),
            Lexer::default().preview(Syntax::Markdown, text)
        );
    }
}
