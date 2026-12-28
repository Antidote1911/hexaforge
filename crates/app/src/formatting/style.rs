use crate::interface::say;
use crate::interface::tr;
use crate::{config, text_view::Syntax};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io, path::Path};

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Language {
    C,
    Cpp,
    CSharp,
    Java,
    Javascript,
    ObjectiveC,
    Html,
    Json,
    Xml,
}
impl Language {
    pub const ALL: [Self; 9] = [
        Self::C,
        Self::Cpp,
        Self::CSharp,
        Self::Java,
        Self::Javascript,
        Self::ObjectiveC,
        Self::Html,
        Self::Json,
        Self::Xml,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Java => "Java",
            Self::Javascript => "JavaScript",
            Self::ObjectiveC => "Objective-C",
            Self::Html => "HTML",
            Self::Json => "JSON",
            Self::Xml => "XML",
        }
    }
    pub fn syntax(self) -> Syntax {
        match self {
            Self::C | Self::Cpp => Syntax::Cpp,
            Self::CSharp => Syntax::CSharp,
            Self::Java => Syntax::Java,
            Self::Javascript => Syntax::Javascript,
            Self::ObjectiveC => Syntax::ObjectiveC,
            Self::Html => Syntax::Html,
            Self::Json => Syntax::Json,
            Self::Xml => Syntax::Xml,
        }
    }
    pub fn filename(self) -> Option<&'static str> {
        Some(match self {
            Self::C => "source.c",
            Self::Cpp => "source.cpp",
            Self::CSharp => "source.cs",
            Self::Java => "Source.java",
            Self::Javascript => "source.js",
            Self::ObjectiveC => "source.m",
            _ => return None,
        })
    }
    pub fn guess(syntax: Syntax, name: &str) -> Option<Self> {
        Some(match syntax {
            Syntax::Cpp if name.ends_with(".c") => Self::C,
            Syntax::Template | Syntax::Cpp => Self::Cpp,
            Syntax::CSharp => Self::CSharp,
            Syntax::Java => Self::Java,
            Syntax::Javascript => Self::Javascript,
            Syntax::ObjectiveC => Self::ObjectiveC,
            Syntax::Html => Self::Html,
            Syntax::Json => Self::Json,
            Syntax::Xml => Self::Xml,
            _ => return None,
        })
    }
}
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Braces {
    #[default]
    Attach,
    Allman,
    Linux,
    Stroustrup,
    Whitesmiths,
    Gnu,
    WebKit,
}
impl Braces {
    pub const ALL: [Self; 7] = [
        Self::Attach,
        Self::Allman,
        Self::Linux,
        Self::Stroustrup,
        Self::Whitesmiths,
        Self::Gnu,
        Self::WebKit,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Attach => "Attach",
            Self::Allman => "Allman",
            Self::Linux => "Linux",
            Self::Stroustrup => "Stroustrup",
            Self::Whitesmiths => "Whitesmiths",
            Self::Gnu => "GNU",
            Self::WebKit => "WebKit",
        }
    }
}
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Indent {
    #[default]
    Spaces,
    Tabs,
    ForceTabs,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Style {
    pub indent: Indent,
    pub width: u8,
    pub braces: Braces,
    pub columns: u16,
    pub cases: bool,
    pub pad: bool,
    pub short: bool,
    pub compact: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            indent: Indent::Spaces,
            width: 4,
            braces: Braces::Attach,
            columns: 100,
            cases: false,
            pad: true,
            short: false,
            compact: false,
        }
    }
}
impl Style {
    pub fn initial(lang: Language) -> Self {
        let mut style = Self::default();
        match lang {
            Language::CSharp => style.braces = Braces::Allman,
            Language::Html | Language::Xml | Language::Json | Language::Javascript => {
                style.width = 2
            }
            _ => {}
        }
        style
    }
    pub fn unit(self) -> String {
        if self.indent == Indent::Spaces {
            " ".repeat(self.width.into())
        } else {
            "\t".into()
        }
    }
    pub fn validate(self) -> io::Result<()> {
        if !(1..=16).contains(&self.width) || self.columns > 500 {
            return Err(io::Error::other(tr(
                "Indentation attendue de 1 à 16, largeur de 0 à 500",
            )));
        }
        Ok(())
    }
    pub fn clang(self) -> String {
        let tabs = match self.indent {
            Indent::Spaces => "Never",
            Indent::Tabs => "ForIndentation",
            Indent::ForceTabs => "Always",
        };
        let parens = if self.pad {
            "ControlStatements"
        } else {
            "Never"
        };
        let short = if self.short { "All" } else { "None" };
        format!(
            "{{BasedOnStyle: LLVM, IndentWidth: {0}, TabWidth: {0}, UseTab: {tabs}, BreakBeforeBraces: {1}, ColumnLimit: {2}, IndentCaseLabels: {3}, SpaceBeforeParens: {parens}, AllowShortFunctionsOnASingleLine: {short}, SortIncludes: Never, SortUsingDeclarations: Never, FixNamespaceComments: false, ReflowComments: false, BreakStringLiterals: false, JavaScriptQuotes: Leave, RawStringFormats: []}}",
            self.width,
            self.braces.key(),
            self.columns,
            self.cases
        )
    }
}
#[derive(Default, Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Profiles {
    options: BTreeMap<Language, Style>,
    pub(super) last: Option<Language>,
}
impl Profiles {
    pub fn load() -> io::Result<Self> {
        let profiles: Self = config::load(&config::path("formatting.json")?)?;
        profiles.validate()?;
        Ok(profiles)
    }
    pub fn save(&self) -> io::Result<()> {
        config::save(&config::path("formatting.json")?, self)
    }
    pub(crate) fn validate(&self) -> io::Result<()> {
        self.options.values().try_for_each(|s| s.validate())
    }
    pub(super) fn get(&self, lang: Language) -> Style {
        self.options
            .get(&lang)
            .copied()
            .unwrap_or_else(|| Style::initial(lang))
    }
    pub(super) fn set(&mut self, lang: Language, style: Style) {
        self.options.insert(lang, style);
    }
    pub(super) fn import(&mut self, path: &Path, lang: Language) -> io::Result<String> {
        use io::Read;
        let mut content = String::new();
        std::fs::File::open(path)?
            .take(65537)
            .read_to_string(&mut content)?;
        if content.len() > 65536 {
            return Err(io::Error::other(tr("Profil supérieur à 64 Kio")));
        }
        let text = content.trim_start_matches('\u{feff}').trim_start();
        if text.starts_with('{') {
            let other: Self = serde_json::from_str(text)?;
            other.validate()?;
            self.options = other.options;
            return Ok(tr("Profils de formatage chargés").into());
        }
        if lang.filename().is_none() {
            return Err(io::Error::other(tr(
                "Sélectionnez un langage de code pour importer un profil Artistic Style",
            )));
        }
        let (style, skipped) = astyle(text, lang)?;
        self.set(lang, style);
        if skipped.is_empty() {
            Ok(
                say!("Profil Artistic Style chargé pour {}" => "Artistic Style profile loaded for {}", lang.name()),
            )
        } else {
            Ok(say!(
                "Options Artistic Style ignorées · {}" => "Artistic Style options ignored · {}",
                skipped.join(", ")
            ))
        }
    }
}

fn astyle(text: &str, lang: Language) -> io::Result<(Style, Vec<String>)> {
    let mut style = Style::initial(lang);
    let mut skipped = Vec::new();
    let mut recognized = 0;
    for raw in text
        .lines()
        .flat_map(|line| {
            line.split('#')
                .next()
                .unwrap_or_default()
                .split(|c: char| c.is_whitespace() || c == ',')
        })
        .filter(|s| !s.is_empty())
    {
        let opt = raw.strip_prefix("--").unwrap_or(raw);
        let invalid = || {
            io::Error::other(
                say!("Option Artistic Style invalide · {raw}" => "Invalid Artistic Style option · {raw}"),
            )
        };
        let (key, value) = opt.split_once('=').unwrap_or((opt, ""));
        let brace = match (key, value) {
            ("style", "allman" | "bsd" | "break") | ("-A1", "") => Some(Braces::Allman),
            ("style", "attach" | "java") | ("-A2", "") => Some(Braces::Attach),
            ("style", "kr" | "k&r" | "linux" | "knf") | ("-A3" | "-A8", "") => Some(Braces::Linux),
            ("style", "stroustrup") | ("-A4", "") => Some(Braces::Stroustrup),
            ("style", "whitesmith") | ("-A5", "") => Some(Braces::Whitesmiths),
            ("style", "gnu") | ("-A7", "") => Some(Braces::Gnu),
            _ => None,
        };
        if let Some(b) = brace {
            style.braces = b;
        } else if key == "indent"
            || ["-s", "-t", "-T"].iter().any(|p| {
                key.strip_prefix(p)
                    .is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()))
            })
        {
            let (kind, size) = if key == "indent" {
                value.split_once('=').unwrap_or((value, "4"))
            } else {
                key.split_at(2)
            };
            style.indent = match kind {
                "spaces" | "-s" => Indent::Spaces,
                "tab" | "-t" => Indent::Tabs,
                "force-tab" | "-T" => Indent::ForceTabs,
                _ => return Err(invalid()),
            };
            style.width = if size.is_empty() {
                4
            } else {
                size.parse().map_err(|_| invalid())?
            };
        } else {
            match opt {
                "indent-switches" | "-S" => style.cases = true,
                "pad-header" | "-H" => style.pad = true,
                "unpad-paren" | "-U" => style.pad = false,
                "keep-one-line-blocks" | "-O" => style.short = true,
                _ if key == "max-code-length" => {
                    style.columns = value.parse().map_err(|_| invalid())?
                }
                _ if opt.starts_with("-xC") => {
                    style.columns = opt[3..].parse().map_err(|_| invalid())?
                }
                _ => {
                    skipped.push(raw.to_string());
                    continue;
                }
            }
        }
        recognized += 1;
    }
    if recognized == 0 {
        return Err(io::Error::other(tr(
            "Aucune option Artistic Style reconnue",
        )));
    }
    style.validate()?;
    Ok((style, skipped))
}
