//! Grammars compiled into HexaForge, with the colour rules of their authors.
//! Languages missing here keep the coloring of `syntax::rules`: their published
//! package has no usable rules, or weighs too much for what it adds.
use tree_sitter::Language;
use tree_sitter_language::LanguageFn;

pub(super) struct Grammar {
    /// Variants to try in order, until one reads the source without error.
    pub languages: &'static [LanguageFn],
    /// The rules of a base language come before those that extend it.
    highlights: &'static [&'static str],
    injections: &'static str,
}
macro_rules! grammars {
    ($($key:literal: [$($lang:expr),+], [$($query:expr),+] $(, $injections:expr)?;)*) => {
        pub(super) const KEYS: &[&str] = &[$($key),*];
        pub(super) fn find(key: &str) -> Option<Grammar> {
            Some(match key {
                $($key => Grammar {
                    languages: const { &[$($lang),+] },
                    highlights: const { &[$($query),+] },
                    injections: concat_or_empty!($($injections)?),
                },)*
                _ => return None,
            })
        }
    };
}
macro_rules! concat_or_empty {
    () => {
        ""
    };
    ($text:expr) => {
        $text
    };
}
grammars! {
    "ada": [tree_sitter_ada::LANGUAGE], [tree_sitter_ada::HIGHLIGHTS_QUERY];
    "asm": [tree_sitter_asm::LANGUAGE], [tree_sitter_asm::HIGHLIGHTS_QUERY];
    "bash": [tree_sitter_bash::LANGUAGE], [tree_sitter_bash::HIGHLIGHT_QUERY];
    "cpp": [tree_sitter_cpp::LANGUAGE], [tree_sitter_c::HIGHLIGHT_QUERY, tree_sitter_cpp::HIGHLIGHT_QUERY];
    "c-sharp": [tree_sitter_c_sharp::LANGUAGE], [tree_sitter_c_sharp::HIGHLIGHTS_QUERY];
    "css": [tree_sitter_css::LANGUAGE], [tree_sitter_css::HIGHLIGHTS_QUERY];
    "dart": [tree_sitter_dart::LANGUAGE], [tree_sitter_dart::HIGHLIGHTS_QUERY];
    "elixir": [tree_sitter_elixir::LANGUAGE], [tree_sitter_elixir::HIGHLIGHTS_QUERY];
    "fortran": [tree_sitter_fortran::LANGUAGE], [tree_sitter_fortran::HIGHLIGHTS_QUERY];
    "glsl": [tree_sitter_glsl::LANGUAGE_GLSL], [tree_sitter_c::HIGHLIGHT_QUERY, tree_sitter_glsl::HIGHLIGHTS_QUERY];
    "go": [tree_sitter_go::LANGUAGE], [tree_sitter_go::HIGHLIGHTS_QUERY];
    "haskell": [tree_sitter_haskell::LANGUAGE], [tree_sitter_haskell::HIGHLIGHTS_QUERY];
    "html": [tree_sitter_html::LANGUAGE], [tree_sitter_html::HIGHLIGHTS_QUERY], tree_sitter_html::INJECTIONS_QUERY;
    "java": [tree_sitter_java::LANGUAGE], [tree_sitter_java::HIGHLIGHTS_QUERY];
    "javascript": [tree_sitter_javascript::LANGUAGE], [tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_javascript::JSX_HIGHLIGHT_QUERY];
    "json": [tree_sitter_json::LANGUAGE], [tree_sitter_json::HIGHLIGHTS_QUERY];
    "llvm": [tree_sitter_llvm::LANGUAGE], [tree_sitter_llvm::HIGHLIGHTS_QUERY];
    "lua": [tree_sitter_lua::LANGUAGE], [tree_sitter_lua::HIGHLIGHTS_QUERY];
    "make": [tree_sitter_make::LANGUAGE], [tree_sitter_make::HIGHLIGHTS_QUERY];
    "objc": [tree_sitter_objc::LANGUAGE], [tree_sitter_c::HIGHLIGHT_QUERY, tree_sitter_objc::HIGHLIGHTS_QUERY];
    "php": [tree_sitter_php::LANGUAGE_PHP], [tree_sitter_php::HIGHLIGHTS_QUERY];
    "powershell": [tree_sitter_powershell::LANGUAGE], [tree_sitter_powershell::HIGHLIGHTS_QUERY];
    "python": [tree_sitter_python::LANGUAGE], [tree_sitter_python::HIGHLIGHTS_QUERY];
    "r": [tree_sitter_r::LANGUAGE], [tree_sitter_r::HIGHLIGHTS_QUERY];
    "ruby": [tree_sitter_ruby::LANGUAGE], [tree_sitter_ruby::HIGHLIGHTS_QUERY];
    "rust": [tree_sitter_rust::LANGUAGE], [tree_sitter_rust::HIGHLIGHTS_QUERY];
    "scala": [tree_sitter_scala::LANGUAGE], [tree_sitter_scala::HIGHLIGHTS_QUERY];
    "scheme": [tree_sitter_scheme::LANGUAGE], [tree_sitter_scheme::HIGHLIGHTS_QUERY];
    "swift": [tree_sitter_swift::LANGUAGE], [tree_sitter_swift::HIGHLIGHTS_QUERY];
    "typescript": [tree_sitter_typescript::LANGUAGE_TYPESCRIPT, tree_sitter_typescript::LANGUAGE_TSX],
        [tree_sitter_javascript::HIGHLIGHT_QUERY, tree_sitter_typescript::HIGHLIGHTS_QUERY];
    "xml": [tree_sitter_xml::LANGUAGE_XML], [tree_sitter_xml::XML_HIGHLIGHT_QUERY];
    "yaml": [tree_sitter_yaml::LANGUAGE], [tree_sitter_yaml::HIGHLIGHTS_QUERY];
    "zig": [tree_sitter_zig::LANGUAGE], [tree_sitter_zig::HIGHLIGHTS_QUERY];
}
impl Grammar {
    pub fn load(&self) -> Vec<Language> {
        self.languages.iter().map(|&f| Language::new(f)).collect()
    }
    pub fn description(&self) -> String {
        let mut text = self.highlights.join("\n");
        if !self.injections.is_empty() {
            text.push_str("\n#section injection\n");
            text.push_str(self.injections);
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::{super::worker, *};

    /// Every grammar reads its sample without error and colours these words:
    /// comment, string, keyword, literal, type, function, attribute, member.
    #[test]
    fn each_grammar_colours_its_language() {
        type Words = [(&'static str, char)];
        let samples: &[(&str, &str, &Words)] = &[
            (
                "ada",
                "procedure P is\n  X : Integer := 12; -- note\nbegin\n  null;\nend P;\n",
                &[("procedure", 'k'), ("12", 'n'), ("-- note", 'c')],
            ),
            (
                "asm",
                "debut:\n  mov eax, 12 ; note\n",
                &[("mov", 'f'), ("12", 'n'), ("; note", 'c')],
            ),
            (
                "bash",
                "if true; then echo 'un' $X; fi # note\n",
                &[("if", 'k'), ("'un'", 's'), ("# note", 'c')],
            ),
            (
                "cpp",
                "class Mesure { int lire() { return 12; } }; // note\n",
                &[
                    ("class", 'k'),
                    ("Mesure", 't'),
                    ("int", 't'),
                    ("lire", 'f'),
                    ("12", 'n'),
                    ("// note", 'c'),
                ],
            ),
            (
                "c-sharp",
                "class Mesure { string Lire() { return \"un\"; } } // note\n",
                &[("class", 'k'), ("\"un\"", 's'), ("// note", 'c')],
            ),
            (
                "css",
                ".page { color: #fff; } /* note */\n",
                &[("color", 'm'), ("/* note */", 'c')],
            ),
            (
                "dart",
                "class Mesure { int lire() { return 12; } } // note\n",
                &[("class", 'k'), ("12", 'n'), ("// note", 'c')],
            ),
            (
                "elixir",
                "defmodule Mesure do\n  def lire, do: 12 # note\nend\n",
                &[("defmodule", 'k'), ("12", 'n'), ("# note", 'c')],
            ),
            (
                "fortran",
                "program p\n  integer :: x\n  x = 12 ! note\nend program p\n",
                &[("program", 'k'), ("12", 'n'), ("! note", 'c')],
            ),
            (
                "glsl",
                "void main() { float x = 1.5; } // note\n",
                &[
                    ("main", 'f'),
                    ("float", 't'),
                    ("1.5", 'n'),
                    ("// note", 'c'),
                ],
            ),
            (
                "go",
                "package main\nfunc lire() string { return \"un\" } // note\n",
                &[
                    ("func", 'k'),
                    ("lire", 'f'),
                    ("string", 't'),
                    ("\"un\"", 's'),
                    ("// note", 'c'),
                ],
            ),
            (
                "haskell",
                "module M where\nlire :: Int -> Int\nlire x = x + 12 -- note\n",
                &[("module", 'k'), ("Int", 't'), ("12", 'n'), ("-- note", 'c')],
            ),
            (
                "html",
                "<p class=\"un\">l'eau</p><script>let x = 12;</script><!-- note -->\n",
                &[
                    ("class", 'a'),
                    ("un", 's'),
                    ("let", 'k'),
                    ("12", 'n'),
                    ("<!-- note -->", 'c'),
                ],
            ),
            (
                "java",
                "class Mesure { int lire() { return 12; } } // note\n",
                &[
                    ("class", 'k'),
                    ("Mesure", 't'),
                    ("lire", 'f'),
                    ("12", 'n'),
                    ("// note", 'c'),
                ],
            ),
            (
                "javascript",
                "function lire(x) { return `un ${x}` + 12; } // note\n",
                &[
                    ("function", 'k'),
                    ("lire", 'f'),
                    ("`un ", 's'),
                    ("12", 'n'),
                    ("// note", 'c'),
                ],
            ),
            (
                "json",
                "{\"cle\": \"un\", \"n\": 12}\n",
                &[("\"cle\"", 'm'), ("\"un\"", 's'), ("12", 'n')],
            ),
            (
                "llvm",
                "define i32 @f() {\n  ret i32 12 ; note\n}\n",
                &[("define", 'k'), ("i32", 't'), ("12", 'n'), ("; note", 'c')],
            ),
            (
                "lua",
                "local function lire() return 'un' end -- note\n",
                &[
                    ("local", 'k'),
                    ("lire", 'f'),
                    ("'un'", 's'),
                    ("-- note", 'c'),
                ],
            ),
            (
                "make",
                "ifeq ($(A),b)\nX = 1\nendif\n# note\n",
                &[("ifeq", 'k'), ("# note", 'c')],
            ),
            (
                "objc",
                "@implementation Mesure\n- (int)lire { return 12; } // note\n@end\n",
                &[("return", 'k'), ("int", 't'), ("12", 'n'), ("// note", 'c')],
            ),
            (
                "php",
                "<?php function lire() { return 'un'; } // note\n",
                &[
                    ("function", 'k'),
                    ("lire", 'f'),
                    ("'un'", 's'),
                    ("// note", 'c'),
                ],
            ),
            (
                "powershell",
                "function Lire { return 'un' } # note\n",
                &[("function", 'k'), ("'un'", 's'), ("# note", 'c')],
            ),
            (
                "python",
                "class Mesure:\n    def lire(self):\n        return not 'un' or 12  # note\n",
                &[
                    ("class", 'k'),
                    ("Mesure", 't'),
                    ("lire", 'f'),
                    ("not", 'k'),
                    ("'un'", 's'),
                    ("12", 'n'),
                    ("# note", 'c'),
                ],
            ),
            (
                "r",
                "lire <- function(x) { \"un\" + 12 } # note\n",
                &[
                    ("function", 'k'),
                    ("\"un\"", 's'),
                    ("12", 'n'),
                    ("# note", 'c'),
                ],
            ),
            (
                "ruby",
                "class Mesure\n  def lire\n    'un' # note\n  end\nend\n",
                &[
                    ("class", 'k'),
                    ("lire", 'f'),
                    ("'un'", 's'),
                    ("# note", 'c'),
                ],
            ),
            (
                "rust",
                "struct Trame { total: u32 }\nfn lire(x: u32) -> &'static str { \"un\" } // note\n",
                &[
                    ("struct", 'k'),
                    ("Trame", 't'),
                    ("total", 'm'),
                    ("u32", 't'),
                    ("lire", 'f'),
                    ("\"un\"", 's'),
                    ("// note", 'c'),
                ],
            ),
            (
                "scala",
                "class Mesure { def lire = \"un\" } // note\n",
                &[
                    ("class", 'k'),
                    ("lire", 'f'),
                    ("\"un\"", 's'),
                    ("// note", 'c'),
                ],
            ),
            (
                "scheme",
                "(define x \"un\") ; note\n",
                &[("define", 'k'), ("\"un\"", 's'), ("; note", 'c')],
            ),
            (
                "swift",
                "class Mesure { func lire() -> Int { return 12 } } // note\n",
                &[
                    ("class", 'k'),
                    ("lire", 'f'),
                    ("Int", 't'),
                    ("12", 'n'),
                    ("// note", 'c'),
                ],
            ),
            (
                "typescript",
                "interface Mesure { total: number }\n// note\nconst x = <p>un</p>;\n",
                &[
                    ("interface", 'k'),
                    ("Mesure", 't'),
                    ("number", 't'),
                    ("const", 'k'),
                    ("// note", 'c'),
                ],
            ),
            (
                "xml",
                "<?xml version=\"1.0\"?>\n<a b=\"un\">l'eau<!-- note --></a>\n",
                &[("b=", 'm'), ("un", 's'), ("<!-- note -->", 'c')],
            ),
            (
                "yaml",
                "nom: 'un' # note\nn: 12\n",
                &[("nom", 'm'), ("'un'", 's'), ("12", 'n'), ("# note", 'c')],
            ),
            (
                "zig",
                "fn lire() u8 { return 12; } // note\n",
                &[
                    ("fn", 'k'),
                    ("lire", 'f'),
                    ("u8", 't'),
                    ("12", 'n'),
                    ("// note", 'c'),
                ],
            ),
        ];
        assert_eq!(
            samples.iter().map(|s| s.0).collect::<Vec<_>>(),
            KEYS,
            "one sample per grammar"
        );
        let mut wrong = vec![];
        for (key, source, words) in samples {
            let r = worker::analyze(None, key, source.as_bytes()).unwrap();
            if r.errors > 0 || r.partial || !r.warnings.is_empty() {
                wrong.push(format!("{key} · {} · {:?}", r.errors, r.warnings));
            }
            for (word, expected) in *words {
                let at = source.find(word).unwrap();
                let role = |i: usize| b".cskntfa.im."[usize::from(r.colors[i])] as char;
                let got = [role(at), role(at + word.trim_end_matches('=').len() - 1)];
                if got != [*expected; 2] {
                    wrong.push(format!("{key} · {word} · {got:?} ≠ {expected}"));
                }
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }
}
