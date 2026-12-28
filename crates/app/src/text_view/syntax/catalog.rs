use crate::Tab;
use crate::interface::tr;
use hexaforge_core::Snapshot;
use hexaforge_editor::text::{Decoder, Encoding};
use std::path::Path;

macro_rules! languages {
    ($($id:ident,$label:literal,$key:literal,[$($ext:literal),*];)*) => {
        #[derive(Clone,Copy,PartialEq,Eq,Default,Debug,serde::Serialize,serde::Deserialize)]
        pub(crate) enum Syntax { #[default] Plain, Pattern, $($id,)* }
        impl Syntax {
            pub const ALL:[Self;49]=[Self::Plain, Self::Pattern,$(Self::$id,)*];
            pub fn name(self)->&'static str {
                match self {Self::Plain=>tr("Texte brut"),Self::Pattern=>"Pattern",$(Self::$id=>tr($label),)*}
            }
            pub fn key(self)->Option<&'static str>{
                match self {Self::Plain|Self::Pattern=>None,$(Self::$id=>Some($key),)*}
            }
            fn extension(ext:&str)->Self {
                match ext {$($($ext)|* =>Self::$id,)* "hexpat"|"hexpl"|"pat"=>Self::Pattern,_=>Self::Plain}
            }
        }
    }
}
languages! {
    Template,"Binary Template","010",["bt","1sc"];
    Ada,"Ada","ada",["ada","adb","ads"];
    Asm,"Assembleur","asm",["asm","s"];
    Bash,"Bash","bash",["sh","bash","zsh"];
    Cpp,"C / C++","cpp",["c","cpp","cc","cxx","c++","h","hh","hpp","hxx","inl"];
    CSharp,"C#","c-sharp",["cs","csx"];
    Lisp,"Common Lisp","commonlisp",["lisp","cl","asd"];
    Css,"CSS","css",["css"];
    D,"D","d",["d","dd","di"];
    Dart,"Dart","dart",["dart"];
    Elixir,"Elixir","elixir",["ex","exs"];
    Fortran,"Fortran","fortran",["f","for","f77","f90","f95","f03","f08"];
    Glsl,"GLSL","glsl",["vert","frag","vsh","fsh","glsl","geom","comp"];
    Go,"Go","go",["go"];
    Haskell,"Haskell","haskell",["hs","lhs"];
    Html,"HTML","html",["html","htm","xhtml","xht","shtml"];
    Java,"Java","java",["java"];
    Javascript,"JavaScript","javascript",["js","jsx","cjs","mjs"];
    Json,"JSON","json",["json","jsonl","ndjson","geojson"];
    Json5,"JSON5","json5",["json5","jsonc"];
    Julia,"Julia","julia",["jl"];
    Kotlin,"Kotlin","kotlin",["kt","kts"];
    Latex,"LaTeX","latex",["tex","sty","cls","aux","ltx"];
    Llvm,"LLVM","llvm",["llvm","ll"];
    Lua,"Lua","lua",["lua"];
    Make,"Makefile","make",["mk","mak","dsp"];
    Markdown,"Markdown","markdown",["md","markdown","mdown"];
    Matlab,"MATLAB","matlab",["m","matlab"];
    ObjectiveC,"Objective-C","objc",["mm","objc"];
    Ocaml,"OCaml","ocaml",["ml","mli"];
    Pascal,"Pascal","pascal",["pas","pp","lpr","dpr"];
    Perl,"Perl","perl",["pl","pm","t"];
    Php,"PHP","php",["php","php5","phtml"];
    Powershell,"PowerShell","powershell",["ps1","psm1","psd1"];
    Python,"Python","python",["py","pyw","pyi","pyx"];
    R,"R","r",["r","rscript"];
    Ruby,"Ruby","ruby",["rb","rake","gemspec"];
    Rust,"Rust","rust",["rs"];
    Scala,"Scala","scala",["scala","sbt"];
    Scheme,"Scheme","scheme",["scm","ss","sld"];
    Sql,"SQL","sql",["sql"];
    Swift,"Swift","swift",["swift"];
    Description,"Syntaxe 010","syntax010",["syntax010"];
    Typescript,"TypeScript","typescript",["ts","tsx","cts","mts"];
    Xml,"XML","xml",["xml","xsl","xslt","xsd","svg","plist"];
    Yaml,"YAML","yaml",["yml","yaml"];
    Zig,"Zig","zig",["zig","zon"];
}
impl Syntax {
    pub fn detect(path: Option<&Path>) -> Self {
        let Some(p) = path else { return Self::Plain };
        let name = p
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        match name.as_str() {
            "makefile" | "gnumakefile" | "bsdmakefile" => Self::Make,
            "gemfile" | "rakefile" | "vagrantfile" => Self::Ruby,
            ".bashrc" | ".bash_profile" | ".profile" | ".zshrc" => Self::Bash,
            n if n.starts_with("makefile.") => Self::Make,
            _ => Self::extension(
                &p.extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_lowercase(),
            ),
        }
    }
    fn content(self, header: &str) -> Self {
        let s = header.trim_start_matches('\u{feff}').trim_start();
        if self == Self::Matlab
            && [
                "#import ",
                "#include ",
                "@implementation ",
                "@interface ",
                "@class ",
                "@autoreleasepool",
            ]
            .iter()
            .any(|key| s.contains(key))
        {
            return Self::ObjectiveC;
        }
        if self != Self::Plain {
            return self;
        }
        if let Some(line) = s.lines().next().and_then(|l| l.strip_prefix("#!")) {
            for word in line.split_ascii_whitespace() {
                let name = word
                    .rsplit('/')
                    .next()
                    .unwrap_or(word)
                    .trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
                match name {
                    "python" | "pypy" => return Self::Python,
                    "bash" | "sh" | "zsh" | "dash" | "ksh" => return Self::Bash,
                    "node" | "nodejs" => return Self::Javascript,
                    "ruby" => return Self::Ruby,
                    "perl" => return Self::Perl,
                    "lua" => return Self::Lua,
                    "php" => return Self::Php,
                    "julia" => return Self::Julia,
                    "Rscript" => return Self::R,
                    "pwsh" => return Self::Powershell,
                    _ => {}
                }
            }
        }
        let lower = s.to_ascii_lowercase();
        if lower.starts_with("<?xml") || lower.starts_with("<svg") {
            return Self::Xml;
        }
        if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
            return Self::Html;
        }
        if lower.starts_with("<?php") {
            return Self::Php;
        }
        if lower.starts_with("%yaml ") {
            return Self::Yaml;
        }
        if lower.starts_with("\\documentclass") {
            return Self::Latex;
        }
        if lower.starts_with('#') && lower.contains("#version ") {
            return Self::Glsl;
        }
        if s.starts_with("#include ") || s.starts_with("#pragma once") {
            return Self::Cpp;
        }
        if let Some(object) = s.strip_prefix('{')
            && object.trim_start().starts_with('"')
            && s.contains(':')
        {
            return Self::Json;
        }
        if s.starts_with("fn main(") || s.starts_with("use std::") {
            return Self::Rust;
        }
        if s.starts_with("package main") {
            return Self::Go;
        }
        Self::Plain
    }
}
pub(crate) struct Detection {
    name: String,
    source: Snapshot,
    encoding: Encoding,
    syntax: Syntax,
}
impl Tab {
    pub(crate) fn detected_syntax(&self) -> Syntax {
        let name = self.source_name();
        let enc = self.text.encoding;
        let source = self.doc.snapshot();
        if let Some(old) = self.text.detected.borrow().as_ref()
            && old.name == name
            && old.encoding == enc
            && old.source.same_root(source)
        {
            return old.syntax;
        }
        let mut syntax = Syntax::detect(Some(Path::new(&name)));
        if matches!(syntax, Syntax::Plain | Syntax::Matlab)
            && let Ok(mut rd) = Decoder::new(source, 0..source.len().min(4096), enc)
        {
            let mut prefix = String::new();
            while let Ok(Some(c)) = rd.display_char() {
                prefix.push(c);
            }
            syntax = syntax.content(&prefix);
        }
        *self.text.detected.borrow_mut() = Some(Detection {
            name,
            source: source.clone(),
            encoding: enc,
            syntax,
        });
        syntax
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_has_distinct_grammars_and_recognizes_names_and_content() {
        let ids = Syntax::ALL
            .into_iter()
            .filter_map(Syntax::key)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(ids.len(), 47);
        for (path, text, expected) in [
            ("GNUmakefile", "", Syntax::Make),
            ("Makefile.release", "", Syntax::Make),
            ("archive.YML", "", Syntax::Yaml),
            ("foo.tsx", "", Syntax::Typescript),
            ("run", "#!/usr/bin/env python3.11\n", Syntax::Python),
            ("layout", "\u{feff} <!DOCTYPE html>", Syntax::Html),
            ("input", "{\"a\":2}", Syntax::Json),
            (
                "foo.m",
                "#import <Foundation/Foundation.h>",
                Syntax::ObjectiveC,
            ),
            ("foo.m", "disp('ok')", Syntax::Matlab),
            ("unknown", "", Syntax::Plain),
        ] {
            assert_eq!(
                Syntax::detect(Some(Path::new(path))).content(text),
                expected,
                "{path}"
            );
        }
    }
}
