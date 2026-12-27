use crate::theme::*;
use eframe::egui::Color32;
use hexaforge_editor::{lines::Glyph, text::Ending};
mod catalog;
pub(crate) use catalog::{Detection, Syntax};
#[cfg(test)]
use std::path::Path;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Keyword,
    Type,
    Literal,
    Name,
}

impl Syntax {
    pub fn model(self) -> bool {
        matches!(self, Self::Pattern | Self::Template)
    }
    fn word(self, s: &str) -> Color32 {
        match self.classify(s) {
            Class::Keyword => colors().accent,
            Class::Literal => colors().warning,
            Class::Type => colors().value,
            Class::Name => colors().text,
        }
    }
    pub(super) fn classify(self, s: &str) -> Class {
        if self == Self::Json {
            return if matches!(s, "true" | "false" | "null") {
                Class::Literal
            } else {
                Class::Name
            };
        }
        let keyword = match self {
            Self::Python => matches!(
                s,
                "def"
                    | "class"
                    | "elif"
                    | "pass"
                    | "None"
                    | "True"
                    | "False"
                    | "is"
                    | "not"
                    | "and"
                    | "or"
                    | "with"
                    | "as"
                    | "lambda"
                    | "from"
                    | "import"
                    | "except"
                    | "yield"
                    | "raise"
            ),
            Self::Rust => matches!(
                s,
                "use"
                    | "impl"
                    | "fn"
                    | "let"
                    | "pub"
                    | "mut"
                    | "match"
                    | "self"
                    | "Self"
                    | "mod"
                    | "trait"
                    | "as"
                    | "ref"
                    | "move"
                    | "dyn"
                    | "unsafe"
                    | "crate"
                    | "async"
                    | "await"
                    | "loop"
                    | "where"
            ),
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

#[derive(Default)]
enum State {
    #[default]
    Normal,
    Block,
    Line,
    Quote(char, bool),
}

/// Keep highlighting proportional to the displayed rows, including wrapped segments.
#[derive(Default)]
pub(crate) struct Lexer {
    state: State,
    colors: Vec<Color32>,
    word: String,
}
impl Lexer {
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

    pub fn paint(&mut self, syntax: Syntax, cells: &[Glyph], ending: Ending) -> &[Color32] {
        self.colors.clear();
        if syntax == Syntax::Plain {
            return &self.colors;
        }
        self.colors.resize(cells.len(), colors().text);
        let mut i = 0;
        let hash = matches!(
            syntax,
            Syntax::Python
                | Syntax::Bash
                | Syntax::R
                | Syntax::Ruby
                | Syntax::Perl
                | Syntax::Make
                | Syntax::Powershell
                | Syntax::Yaml
                | Syntax::Elixir
                | Syntax::Julia
        );
        let dash = matches!(
            syntax,
            Syntax::Lua | Syntax::Haskell | Syntax::Sql | Syntax::Ada
        );
        let c_style = !hash
            && !dash
            && !matches!(
                syntax,
                Syntax::Json | Syntax::Scheme | Syntax::Lisp | Syntax::Description
            );
        while i < cells.len() {
            let c = cells[i].c;
            let next = cells.get(i + 1).map(|g| g.c);
            match self.state {
                State::Line => {
                    self.colors[i..].fill(colors().muted);
                    break;
                }
                State::Block => {
                    self.colors[i] = colors().muted;
                    if c == '*' && next == Some('/') {
                        self.colors[i + 1] = colors().muted;
                        i += 1;
                        self.state = State::Normal;
                    }
                }
                State::Quote(q, escaped) => {
                    self.colors[i] = crate::theme::readable(189, 216, 139);
                    self.state = if !escaped && c == q {
                        State::Normal
                    } else {
                        State::Quote(q, !escaped && c == '\\')
                    };
                }
                State::Normal => {
                    if (c_style && c == '/' && next == Some('/'))
                        || (hash && c == '#')
                        || (dash && c == '-' && next == Some('-'))
                        || (matches!(
                            syntax,
                            Syntax::Lisp
                                | Syntax::Scheme
                                | Syntax::Description
                                | Syntax::Asm
                                | Syntax::Llvm
                        ) && c == ';')
                        || (matches!(syntax, Syntax::Matlab | Syntax::Latex) && c == '%')
                    {
                        self.state = State::Line;
                        continue;
                    }
                    if c_style && c == '/' && next == Some('*') {
                        self.colors[i..i + 2].fill(colors().muted);
                        i += 1;
                        self.state = State::Block;
                    } else if c == '"' || (syntax != Syntax::Json && c == '\'') {
                        self.colors[i] = crate::theme::readable(189, 216, 139);
                        self.state = State::Quote(c, false);
                    } else if c.is_ascii_digit() {
                        let start = i;
                        i += 1;
                        while i < cells.len()
                            && (cells[i].c.is_ascii_alphanumeric()
                                || matches!(cells[i].c, '.' | '_'))
                        {
                            i += 1;
                        }
                        self.colors[start..i].fill(colors().warning);
                        continue;
                    } else if c.is_alphabetic() || c == '_' {
                        let start = i;
                        self.word.clear();
                        while i < cells.len() && (cells[i].c.is_alphanumeric() || cells[i].c == '_')
                        {
                            self.word.push(cells[i].c);
                            i += 1;
                        }
                        let mut tint = syntax.word(&self.word);
                        if tint == colors().text && cells.get(i).is_some_and(|g| g.c == '(') {
                            tint = crate::theme::readable(206, 173, 255);
                        }
                        self.colors[start..i].fill(tint);
                        continue;
                    } else if matches!(c, '[' | ']' | '(' | ')' | '{' | '}' | '@' | '$') {
                        self.colors[i] = crate::theme::readable(183, 167, 244);
                    }
                }
            }
            i += 1;
        }
        if ending != Ending::Keep && !matches!(self.state, State::Block) {
            self.state = State::Normal;
        }
        &self.colors
    }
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
}
