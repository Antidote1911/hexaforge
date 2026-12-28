//! Sous-ensemble de HighlightLineRealtime compilé en règles de coloration.
//! Le modèle n’a accès qu’aux caractères décodés et aux couleurs de la ligne.
mod paint;
use super::{Budget, Error, Language, Parser, Result, tokens};
use hexaforge_core::language::tr;
use hexaforge_core::say;
pub use paint::Span;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

pub const MAX_TEMPLATE: usize = 64 << 10;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tint {
    Keyword,
    Type,
    String,
    Comment,
    Number,
    Function,
    Error,
    Text,
    Bgr(u32),
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Style {
    pub foreground: Option<Tint>,
    pub background: Option<Tint>,
}
#[derive(Default, Clone, Copy)]
struct Options {
    word: bool,
    ignore_case: bool,
    escaped: bool,
}
struct Words {
    terms: Vec<Vec<char>>,
    flags: Options,
}
enum Pattern {
    Words(Arc<Words>),
    Comment(Vec<char>),
    Pair {
        open: Vec<char>,
        close: Vec<char>,
        multi: bool,
    },
}
struct Rule {
    pattern: Pattern,
    style: Style,
    options: Options,
}
struct Apply {
    line: Option<u64>,
    start: u64,
    count: Option<u64>,
    style: Style,
}
pub struct Program {
    rules: Vec<Rule>,
    apply: Vec<Apply>,
}
#[derive(Default)]
struct Globals {
    styles: BTreeMap<String, Style>,
    lists: BTreeMap<String, Arc<Words>>,
}
struct Names {
    line: String,
    text: String,
    fore: String,
    back: String,
    count: String,
    flags: String,
}
impl Parser<'_> {
    fn sequence_tokens(&mut self, values: &[&str]) -> Result<()> {
        for value in values {
            self.expect(value)?;
        }
        Ok(())
    }
    fn literal(&mut self) -> Result<String> {
        self.eat("L");
        let text = self.peek();
        let Some(raw) = text.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
            return Err(self.error(tr("Chaîne littérale attendue")));
        };
        let mut result = String::new();
        let mut chars = raw.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                result.push(match chars.next() {
                    Some(ch @ ('\\' | '"' | '\'')) => ch,
                    Some('t') => '\t',
                    _ => return Err(self.error(tr("Échappement non pris en charge"))),
                });
            } else {
                result.push(c);
            }
        }
        if result.is_empty() || result.chars().count() > 128 {
            return Err(self.error(tr(
                "Une chaîne de règle doit contenir de 1 à 128 caractères",
            )));
        }
        self.i += 1;
        Ok(result)
    }
    fn options(&mut self) -> Result<Options> {
        let mut value = Options::default();
        loop {
            match self.peek() {
                "0" => {}
                "HIGHLIGHT_WHOLEWORD" => value.word = true,
                "HIGHLIGHT_IGNORECASE" => value.ignore_case = true,
                "HIGHLIGHT_CSTRING" => value.escaped = true,
                _ => return Err(self.error(tr("Option de coloration inconnue"))),
            }
            self.i += 1;
            if !self.eat("|") {
                break;
            }
        }
        Ok(value)
    }
    fn tint(&mut self) -> Result<Option<Tint>> {
        if self.eat("-") {
            self.expect("1")?;
            return Ok(None);
        }
        let rgb = self.number()?;
        if rgb > 0xffffff {
            return Err(self.error(tr("Couleur attendue entre 0 et 0xFFFFFF")));
        }
        Ok(Some(Tint::Bgr(rgb as u32)))
    }
    fn style(&mut self) -> Result<Style> {
        self.sequence_tokens(&["HighlightFindStyle", "("])?;
        let name = self.literal()?;
        let mut colors = [None; 4];
        for color in &mut colors {
            if !self.eat(",") {
                break;
            }
            *color = self.tint()?;
        }
        self.expect(")")?;
        let fg = match name.trim_start_matches("code-") {
            "keyword" | "operator" | "tag" => Some(Tint::Keyword),
            "type" | "constant" | "builtin" => Some(Tint::Type),
            "string" | "character" => Some(Tint::String),
            "comment" | "comment.block" | "comment.line" => Some(Tint::Comment),
            "number" | "literal" => Some(Tint::Number),
            "function" | "method" => Some(Tint::Function),
            "error" | "invalid" => Some(Tint::Error),
            "text" | "variable" => Some(Tint::Text),
            _ => None,
        };
        let foreground = fg.or(colors[2]).or(colors[0]);
        let background = colors[3].or(colors[1]);
        if foreground.is_none() && background.is_none() {
            return Err(self.error(&say!("Style inconnu sans couleur de repli · {name}" => "Unknown style without a fallback color · {name}")));
        }
        Ok(Style {
            foreground,
            background,
        })
    }
    fn globals(&mut self) -> Result<Globals> {
        let mut g = Globals::default();
        while !matches!(self.peek(), "virtual" | "void" | "") {
            if self.eat("HighlightAllowInstanceSharing") {
                self.expect("(")?;
                if !matches!(self.peek(), "0" | "1" | "true" | "false") {
                    return Err(self.error(tr("Booléen attendu")));
                }
                self.i += 1;
                self.sequence_tokens(&[")", ";"])?;
                continue;
            }
            self.eat("local");
            self.eat("const");
            let list = self.eat("TKeywordList");
            if !list {
                self.expect("int")?;
            }
            let key = self.identifier()?;
            if g.lists.contains_key(&key) || g.styles.contains_key(&key) {
                return Err(self.error(tr("Déclaration en double")));
            }
            self.expect("=")?;
            if list {
                self.sequence_tokens(&["HighlightBuildKeywordList", "("])?;
                let flags = self.options()?;
                let mut terms = Vec::new();
                while self.eat(",") {
                    terms.push(self.literal()?.chars().collect());
                    if terms.len() > 512 {
                        return Err(self.error(tr("Liste limitée à 512 mots")));
                    }
                }
                if terms.is_empty() {
                    return Err(self.error(tr("Liste de mots vide")));
                }
                self.expect(")")?;
                g.lists.insert(key, Arc::new(Words { flags, terms }));
            } else {
                g.styles.insert(key, self.style()?);
            }
            self.expect(";")?;
        }
        Ok(g)
    }
    fn header(&mut self) -> Result<Names> {
        self.eat("virtual");
        self.sequence_tokens(&["void", "HighlightLineRealtime", "(", "int64"])?;
        let line = self.identifier()?;
        self.sequence_tokens(&[",", "wchar_t"])?;
        let text = self.identifier()?;
        self.sequence_tokens(&["[", "]", ",", "int"])?;
        let fore = self.identifier()?;
        self.sequence_tokens(&["[", "]", ",", "int"])?;
        let back = self.identifier()?;
        self.sequence_tokens(&["[", "]", ",", "int"])?;
        let count = self.identifier()?;
        self.sequence_tokens(&[",", "ushort", "&"])?;
        let flags = self.identifier()?;
        self.sequence_tokens(&[")", "{"])?;
        Ok(Names {
            line,
            text,
            fore,
            back,
            count,
            flags,
        })
    }
    fn style_ref(&mut self, g: &Globals) -> Result<Style> {
        if self.peek() == "HighlightFindStyle" {
            return self.style();
        }
        let value = g
            .styles
            .get(self.peek())
            .copied()
            .ok_or_else(|| self.error(tr("Style non déclaré")))?;
        self.i += 1;
        Ok(value)
    }
    fn rule(&mut self, n: &Names, g: &Globals, pos: &str) -> Result<Rule> {
        self.sequence_tokens(&["if", "("])?;
        let func = self.identifier()?;
        self.sequence_tokens(&["(", &n.text, ",", &n.count, ","])?;
        let mut options = Options::default();
        let pattern = match func.as_str() {
            "HighlightCheckCommentRule" => Pattern::Comment(self.literal()?.chars().collect()),
            "HighlightCheckKeywordRule" => {
                let list = g
                    .lists
                    .get(self.peek())
                    .cloned()
                    .ok_or_else(|| self.error(tr("Liste de mots non déclarée")))?;
                self.i += 1;
                options = list.flags;
                Pattern::Words(list)
            }
            "HighlightCheckSingleLineRule" | "HighlightCheckMultiLineRule" => {
                let open = self.literal()?.chars().collect();
                self.expect(",")?;
                let close = self.literal()?.chars().collect();
                Pattern::Pair {
                    open,
                    close,
                    multi: func == "HighlightCheckMultiLineRule",
                }
            }
            _ => {
                return Err(self.error(
                    &say!("Règle non prise en charge · {func}" => "Unsupported rule · {func}"),
                ));
            }
        };
        self.sequence_tokens(&[",", pos, ","])?;
        if let Pattern::Pair { multi: true, .. } = pattern {
            self.sequence_tokens(&[&n.flags, ",", "0", ","])?;
            if !(1..=65535).contains(&self.number()?) {
                return Err(self.error(tr("État multiligne hors limites")));
            }
            self.expect(",")?;
        }
        self.sequence_tokens(&[&n.fore, ",", &n.back, ","])?;
        let style = self.style_ref(g)?;
        if self.eat(",") {
            let more = self.options()?;
            options.ignore_case |= more.ignore_case;
            options.word |= more.word;
            options.escaped |= more.escaped;
        }
        self.sequence_tokens(&[")", ")"])?;
        let braced = self.eat("{");
        self.sequence_tokens(&["continue", ";"])?;
        if braced {
            self.expect("}")?;
        }
        Ok(Rule {
            pattern,
            options,
            style,
        })
    }
    fn apply_style(&mut self, n: &Names, g: &Globals) -> Result<Apply> {
        let line = if self.eat("if") {
            self.sequence_tokens(&["(", &n.line, "=="])?;
            let line = self.number()?;
            self.expect(")")?;
            Some(line)
        } else {
            None
        };
        let raw = self.eat("HighlightApplyColor");
        if !raw {
            self.expect("HighlightApplyStyle")?;
        }
        self.sequence_tokens(&["(", &n.fore, ",", &n.back, ","])?;
        let start = self.number()?;
        self.expect(",")?;
        let count = if self.eat(&n.count) {
            None
        } else {
            Some(self.number()?)
        };
        self.expect(",")?;
        let style = if raw {
            let foreground = self.tint()?;
            self.expect(",")?;
            Style {
                foreground,
                background: self.tint()?,
            }
        } else {
            self.style_ref(g)?
        };
        self.sequence_tokens(&[")", ";"])?;
        Ok(Apply {
            line,
            start,
            count,
            style,
        })
    }
    fn syntax_program(&mut self) -> Result<Program> {
        let globals = self.globals()?;
        let params = self.header()?;
        let mut apply = Vec::new();
        let mut rules = Vec::new();
        while matches!(
            self.peek(),
            "if" | "HighlightApplyStyle" | "HighlightApplyColor"
        ) {
            if apply.len() >= 64 {
                return Err(self.error(tr("64 applications de style au maximum")));
            }
            apply.push(self.apply_style(&params, &globals)?);
        }
        if !self.eat("}") {
            self.eat("local");
            self.expect("int")?;
            let pos = self.identifier()?;
            self.sequence_tokens(&[
                "=",
                "0",
                ";",
                "while",
                "(",
                &pos,
                "<",
                &params.count,
                ")",
                "{",
            ])?;
            while self.peek() == "if" {
                if rules.len() >= 64 {
                    return Err(self.error(tr("64 règles au maximum")));
                }
                rules.push(self.rule(&params, &globals, &pos)?);
            }
            if self.eat("++") {
                self.expect(&pos)?;
            } else {
                self.sequence_tokens(&[&pos, "++"])?;
            }
            self.sequence_tokens(&[";", "}", "}"])?;
        }
        if rules.is_empty() && apply.is_empty() {
            return Err(self.error(tr("Aucune règle de coloration")));
        }
        self.eat(";");
        if !self.peek().is_empty() {
            return Err(self.error(tr("Instructions supplémentaires non prises en charge")));
        }
        Ok(Program { rules, apply })
    }
}
impl Program {
    pub fn parse(code: &str) -> Result<Self> {
        if code.len() > MAX_TEMPLATE {
            return Err(Error::new(1, tr("Modèle de coloration limité à 64 Kio")));
        }
        let mut budget = Budget {
            consent: None,
            start: Instant::now(),
            limits: Default::default(),
            total: 0,
            fields: 0,
            bytes: 0,
            progress: &mut |_, _| true,
            debugger: None,
        };
        let language = Language::Template;
        let tokens = tokens(code, language, &mut budget, true)?;
        Parser {
            names: Default::default(),
            generics: Default::default(),
            group_depth: 0,
            trailing: Vec::new(),
            inline: Default::default(),
            tokens,
            language,
            i: 0,
        }
        .syntax_program()
    }
    pub fn count(&self) -> usize {
        self.rules.len() + self.apply.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use hexaforge_editor::text::Encoding;
    const LOG: &str = include_str!("../../../../../examples/syntax/journal.bt");
    const HEADER: &str = "virtual void HighlightLineRealtime(int64 line, wchar_t t[], int f[], int b[], int n, ushort &flags)";
    #[test]
    fn actual_template_uses_flags_unicode_physical_offsets_and_c_escapes() {
        let template = Program::parse(LOG).unwrap();
        assert_eq!(template.count(), 6);
        for enc in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf32Be] {
            let text = "/* info\r\n\r\néchec */ ÉTAT 12 hPa # alerte\n\"a\\\"#ok\" ÉCHEC erreurs";
            let data = Snapshot::bytes(enc.bytes(text).unwrap());
            let spans = template.paint(&data, enc, 0, &mut |_, _| true).unwrap();
            let expected = [
                ("/* info", Tint::Comment),
                ("échec */", Tint::Comment),
                ("ÉTAT", Tint::Keyword),
                ("hPa", Tint::Type),
                ("# alerte", Tint::Comment),
                ("\"a\\\"#ok\"", Tint::String),
                ("ÉCHEC", Tint::Error),
            ];
            assert_eq!(spans.len(), expected.len());
            for (span, (value, tint)) in spans.iter().zip(expected) {
                assert_eq!(span.style.foreground, Some(tint));
                assert_eq!(
                    data.slice(span.start as u64..span.end as u64).unwrap(),
                    enc.bytes(value).unwrap()
                );
            }
        }
    }
    #[test]
    fn direct_color_style_and_count_clip_at_line_end() {
        let program=Program::parse(&format!("local int s=HighlightFindStyle(\"custom\",-1,-1,0x123456,-1); {HEADER} {{ if(line==0) HighlightApplyStyle(f,b,1,n,s); if(line==1) HighlightApplyColor(f,b,0,9,-1,0x112233); }}")).unwrap();
        let data = Snapshot::bytes(b"abc\r\ndef".to_vec());
        let spans = program
            .paint(&data, Encoding::Utf8, 0, &mut |_, _| true)
            .unwrap();
        assert_eq!(
            (spans[0].start, spans[0].end, spans[0].style.foreground),
            (1, 3, Some(Tint::Bgr(0x123456)))
        );
        assert_eq!(
            (spans[1].start, spans[1].end, spans[1].style.background),
            (5, 8, Some(Tint::Bgr(0x112233)))
        );
        assert!(
            program
                .paint(&data, Encoding::Utf8, 0, &mut |_, _| false)
                .is_err()
        );
    }
    #[test]
    fn reject_unsupported_code_unknown_names_and_empty_tokens() {
        for code in [
            LOG.replace("pos++;", "pos--;"),
            LOG.replace("L\"#\"", "L\"\""),
            LOG.replace("alerte))", "inconnu))"),
            LOG.replace("HIGHLIGHT_CSTRING", "HIGHLIGHT_REGEX"),
            format!("{HEADER}{{ FileOpen(\"x\"); }}"),
            format!("{LOG}\nuint champ;"),
        ] {
            assert!(Program::parse(&code).is_err());
        }
    }
}
