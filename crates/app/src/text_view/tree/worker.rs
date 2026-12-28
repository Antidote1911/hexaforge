//! Les grammaires natives s'exécutent dans un processus de courte durée.
//! Ce processus limite l'impact d'un plantage, sans isoler les accès au système.
use super::Syntax;
use crate::interface::say;
use crate::interface::tr;
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read},
    ops::Range,
    path::{Path, PathBuf},
};
use tree_sitter::{
    Language, Node, Parser, Query, QueryCursor, QueryPredicateArg, StreamingIterator,
};
use tree_sitter_language::LanguageFn;

pub const FLAG: &str = "--internal-syntax-worker";
pub const MAX_INPUT: usize = 2 << 20;
const MAX_NODES: usize = 50_000;
const MAX_CAPTURES: usize = 100_000;
/// The bundled grammars colour the whole file, up to the size limit.
const MAX_TRUSTED: usize = 4_000_000;
const MAX_DESCRIPTION: u64 = 512 << 10;

#[derive(Serialize, Deserialize)]
pub struct Item {
    pub kind: String,
    pub name: String,
    pub span: Range<u32>,
    pub depth: u16,
    pub invalid: bool,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub grammars: std::collections::BTreeMap<String, usize>,
    pub nodes: Vec<Item>,
    pub colors: Vec<u8>,
    pub folds: Vec<Range<u32>>,
    pub pairs: Vec<[Range<u32>; 2]>,
    pub captures: usize,
    pub errors: usize,
    pub abi: usize,
    pub partial: bool,
    pub warnings: Vec<String>,
    pub injected: usize,
}
fn valid(key: &str) -> bool {
    Syntax::ALL.into_iter().any(|s| s.key() == Some(key))
}
pub(super) fn library(dir: &Path, key: &str) -> PathBuf {
    dir.join(libloading::library_filename(format!("tree-sitter-{key}")))
}
fn description(dir: &Path, key: &str) -> io::Result<String> {
    let name = format!("{key}.syntax010");
    let mut text = String::new();
    if dir.join(&name).is_file() {
        File::open(dir.join(name))?
            .take(MAX_DESCRIPTION + 1)
            .read_to_string(&mut text)?;
    } else if dir.join(format!("{key}.scm")).is_file() {
        File::open(dir.join(format!("{key}.scm")))?
            .take(MAX_DESCRIPTION + 1)
            .read_to_string(&mut text)?;
    } else {
        let zip = dir.with_extension("zip");
        if !zip.is_file() {
            return Ok(text);
        }
        let file = File::open(zip)?;
        if file.metadata()?.len() > 16 << 20 {
            return Err(io::Error::other(tr(
                "Archive des syntaxes supérieure à 16 Mio",
            )));
        }
        let mut archive = zip::ZipArchive::new(file)?;
        archive
            .by_name(&name)?
            .take(MAX_DESCRIPTION + 1)
            .read_to_string(&mut text)?;
    }
    if text.len() as u64 > MAX_DESCRIPTION {
        return Err(io::Error::other(tr("Description de plus de 512 Kio")));
    }
    Ok(text)
}
const COMMENT: u8 = 1;
const STRING: u8 = 2;
const KEYWORD: u8 = 3;
const LITERAL: u8 = 4;
const TYPE: u8 = 5;
const FUNCTION: u8 = 6;
const ATTRIBUTE: u8 = 7;
const INVALID: u8 = 9;
pub const MEMBER: u8 = 10;
/// Ordinary text, which also ends the colour of what surrounds it.
pub const PLAIN: u8 = 11;

fn shade(name: &str, text: &[u8]) -> u8 {
    match name {
        "string.special.key" => return MEMBER,
        "string.escape" | "variable.builtin" => return LITERAL,
        "variable.member" => return MEMBER,
        "type.qualifier" => return KEYWORD,
        "tag.attribute" => return ATTRIBUTE,
        "tag.error" => return 0,
        "operator" | "keyword.operator" => {
            // Words such as `and` or `sizeof`, unlike signs.
            return if text.iter().all(u8::is_ascii_alphabetic) {
                KEYWORD
            } else {
                PLAIN
            };
        }
        _ => {}
    }
    match name.split('.').next().unwrap_or(name) {
        "comment" | "documentation" => COMMENT,
        "string" | "character" | "char" | "text" => STRING,
        "keyword" | "conditional" | "repeat" | "include" | "exception" | "directive"
        | "preproc" | "storageclass" | "import" | "custom_directive" => KEYWORD,
        "number" | "constant" | "boolean" | "float" | "literal" | "escape" => LITERAL,
        "type" | "constructor" | "tag" | "class" | "label" => TYPE,
        "function" | "method" | "macro" => FUNCTION,
        "attribute" => ATTRIBUTE,
        "property" | "field" => MEMBER,
        "variable" | "parameter" | "identifier" | "punctuation" | "delimiter" | "namespace"
        | "module" => PLAIN,
        "error" => INVALID,
        _ => 0,
    }
}
/// Conditions the query engine leaves to its caller.
enum Condition {
    Matches(u32, regex::bytes::Regex, bool),
    Never,
}
fn conditions(query: &Query, pattern: usize) -> Vec<Condition> {
    query
        .general_predicates(pattern)
        .iter()
        .filter(|p| p.operator.ends_with('?'))
        .map(|p| {
            let negated = p.operator.starts_with("not-");
            if p.operator.trim_start_matches("not-") == "lua-match?"
                && let [
                    QueryPredicateArg::Capture(capture),
                    QueryPredicateArg::String(text),
                ] = &p.args[..]
                && let Ok(test) = regex::bytes::Regex::new(&from_lua(text))
            {
                Condition::Matches(*capture, test, negated)
            } else {
                // A rule that cannot be checked must not apply everywhere.
                Condition::Never
            }
        })
        .collect()
}
/// Lua patterns of the bundled rules only differ by their classes.
fn from_lua(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('a') => out.push_str("[A-Za-z]"),
            Some('u') => out.push_str("[A-Z]"),
            Some('l') => out.push_str("[a-z]"),
            Some('w') => out.push_str("[A-Za-z0-9]"),
            Some('d') => out.push_str("[0-9]"),
            Some('s') => out.push_str("\\s"),
            Some(c) => out.push_str(&regex::escape(&c.to_string())),
            None => {}
        }
    }
    out
}
fn fallback(kind: &str) -> u8 {
    if kind.contains("comment") {
        1
    } else if kind.contains("string") || kind.contains("character") {
        2
    } else if kind.contains("number") || kind.contains("integer") || kind.contains("float") {
        4
    } else if kind.contains("type_identifier") || kind.contains("tag_name") {
        5
    } else {
        shade(kind, b" ")
    }
}
fn sections(text: &str) -> Vec<(&str, String)> {
    let mut parts = vec![("highlight", String::new())];
    for line in text.trim_start_matches('\u{FEFF}').lines() {
        if let Some(name) = line
            .trim_start()
            .strip_prefix("#section ")
            .and_then(|s| s.split_ascii_whitespace().next())
        {
            parts.push((name, String::new()));
        } else {
            let last = &mut parts.last_mut().unwrap().1;
            last.push_str(line);
            last.push('\n');
        }
    }
    parts
}
struct Analyzer<'a> {
    /// None for the bundled grammars.
    dir: Option<&'a Path>,
    report: Report,
    paint_budget: usize,
}
impl Analyzer<'_> {
    fn open(dir: &Path, key: &str) -> io::Result<libloading::Library> {
        // Le dossier est choisi explicitement par l'utilisateur.
        unsafe { libloading::Library::new(library(dir, key)) }.map_err(io::Error::other)
    }
    fn language(lib: &libloading::Library, key: &str) -> io::Result<Language> {
        let function = if key == "010" {
            "tree_sitter__010".to_owned()
        } else {
            format!("tree_sitter_{}", key.replace('-', "_"))
        };
        // Les symboles autorisés sont les constructeurs de grammaires du
        // catalogue. L'appelant garde la bibliothèque jusqu'à la destruction de
        // l'arbre, du parseur et des requêtes.
        unsafe {
            let f = lib
                .get::<unsafe extern "C" fn() -> *const ()>(function.as_bytes())
                .map_err(io::Error::other)?;
            Ok(Language::new(LanguageFn::from_raw(*f)))
        }
    }
    /// Folds and bracket pairs, for grammars that come without such rules.
    fn structure(&mut self, node: Node, base: usize) {
        let span = |n: Node| (base + n.start_byte()) as u32..(base + n.end_byte()) as u32;
        let several = |n: Node| n.start_position().row < n.end_position().row;
        let last = node.child_count();
        if last >= 2
            && let (Some(a), Some(b)) = (node.child(0), node.child(last - 1))
            && matches!((a.kind(), b.kind()), ("{", "}") | ("[", "]") | ("(", ")"))
        {
            self.report.pairs.push([span(a), span(b)]);
            if several(node) {
                self.report.folds.push(span(node));
            }
        } else if several(node) {
            match node.kind() {
                "element" | "script_element" | "style_element" => {
                    self.report.folds.push(span(node))
                }
                "block" | "do_block" | "body_statement" => {
                    self.report.folds.push(span(node.parent().unwrap_or(node)))
                }
                kind if kind.contains("comment") => self.report.folds.push(span(node)),
                _ => {}
            }
        }
    }
    fn parse(&mut self, key: &str, src: &[u8], base: usize, level: usize) -> io::Result<()> {
        if !valid(key) {
            return Err(io::Error::other(tr("Grammaire inconnue")));
        }
        // Declared before the tree so that it is unloaded after it.
        let lib;
        let (languages, query_text) = if let Some(dir) = self.dir {
            lib = Self::open(dir, key)?;
            (vec![Self::language(&lib, key)?], description(dir, key))
        } else {
            let grammar = super::grammars::find(key)
                .ok_or_else(|| io::Error::other(tr("Grammaire non intégrée")))?;
            (grammar.load(), Ok(grammar.description()))
        };
        let limit = if self.dir.is_some() {
            MAX_CAPTURES
        } else {
            MAX_TRUSTED
        };
        let mut parsed = None;
        for lang in languages {
            let mut parser = Parser::new();
            parser.set_language(&lang).map_err(io::Error::other)?;
            let tree = parser
                .parse(src, None)
                .ok_or_else(|| io::Error::other(tr("Analyse interrompue")))?;
            let clean = !tree.root_node().has_error();
            if clean || parsed.is_none() {
                parsed = Some((lang, tree));
            }
            if clean {
                break;
            }
        }
        let (lang, tree) = parsed.ok_or_else(|| io::Error::other(tr("Grammaire absente")))?;
        self.report
            .grammars
            .insert(key.to_owned(), lang.abi_version());
        if level == 0 {
            self.report.abi = lang.abi_version();
        }
        let mut cursor = tree.walk();
        let mut depth = 0u16;
        let mut visited = 0usize;
        loop {
            let node = cursor.node();
            visited += 1;
            let full = self.report.nodes.len() >= MAX_NODES;
            self.report.partial |= full;
            if visited > limit || full && self.dir.is_some() || depth > 1024 {
                self.report.partial = true;
                break;
            }
            if self.dir.is_none() {
                self.structure(node, base);
            }
            let start = base + node.start_byte();
            let end = base + node.end_byte();
            let invalid = node.is_missing() || node.is_error();
            if invalid {
                self.report.errors += 1
            }
            if level == 0 && !full && (node.is_named() || invalid) {
                let name = node
                    .child_by_field_name("name")
                    .or_else(|| node.child_by_field_name("key"))
                    .or_else(|| node.child_by_field_name("declarator"))
                    .and_then(|n| src.get(n.byte_range()))
                    .and_then(|b| std::str::from_utf8(b).ok())
                    .map(|s| s.chars().take_while(|c| !c.is_control()).take(48).collect())
                    .unwrap_or_default();
                self.report.nodes.push(Item {
                    kind: node.kind().chars().take(80).collect(),
                    name,
                    span: start as u32..end as u32,
                    depth,
                    invalid,
                });
            }
            let role = if invalid {
                INVALID
            } else {
                fallback(node.kind())
            };
            if self.dir.is_some()
                && role != 0
                && (node.child_count() == 0 || role == 1 || role == 2)
            {
                self.paint(start..end, role);
            }
            if cursor.goto_first_child() {
                depth += 1;
                continue;
            }
            while !cursor.goto_next_sibling() {
                if !cursor.goto_parent() {
                    break;
                }
                depth -= 1;
            }
            if depth == 0 {
                break;
            }
        }
        let query_text = query_text?;
        // Last colour of each exact range.
        let mut exact = std::collections::HashMap::new();
        let mut layers = Vec::new();
        let mut injections = Vec::new();
        for (section, body) in sections(&query_text) {
            if body.trim().is_empty() {
                continue;
            }
            let query = match Query::new(&lang, &body) {
                Ok(q) => q,
                Err(e) => {
                    self.warn(say!(
                        "{key} · {section} · ligne {} · {}" => "{key} · {section} · line {} · {}",
                        e.row + 1,
                        e.message.chars().take(110).collect::<String>()
                    ));
                    continue;
                }
            };
            let mut runner = QueryCursor::new();
            runner.set_match_limit(4096);
            let checks: Vec<_> = (0..query.pattern_count())
                .map(|i| conditions(&query, i))
                .collect();
            let mut matches = runner.matches(&query, tree.root_node(), src);
            while let Some(found) = matches.next() {
                if self.report.captures >= limit {
                    self.report.partial = true;
                    break;
                }
                let accepted = checks[found.pattern_index].iter().all(|check| match check {
                    Condition::Never => false,
                    Condition::Matches(index, test, negated) => found
                        .captures()
                        .iter()
                        .filter(|c| c.index == *index)
                        .all(|c| test.is_match(&src[c.node.byte_range()]) != *negated),
                });
                if !accepted {
                    continue;
                }
                let mut braces = Vec::new();
                for cap in found.captures() {
                    self.report.captures += 1;
                    let name = query.capture_names()[cap.index as usize];
                    let local = cap.node.byte_range();
                    if local.is_empty() {
                        continue;
                    }
                    let r = (base + local.start) as u32..(base + local.end) as u32;
                    match section {
                        "highlight" => {
                            let role = shade(name, &src[local]);
                            // Authors order their rules differently: whatever the
                            // order, the most precise one wins.
                            let old = exact.get(&(r.start, r.end)).copied();
                            if role == 0
                                || role == INVALID && self.dir.is_none()
                                || role == PLAIN && old.is_some()
                                || role == STRING && old == Some(MEMBER)
                                || role == MEMBER && old == Some(FUNCTION)
                                || role == FUNCTION && old == Some(TYPE)
                            {
                                continue;
                            }
                            if role != PLAIN {
                                exact.insert((r.start, r.end), role);
                            }
                            layers.push((r, role));
                        }
                        "fold" if name == "fold" => self.report.folds.push(r),
                        "match" if name == "match.brace" => braces.push(r),
                        "injection"
                            if name == "injection.content"
                                && level == 0
                                && injections.len() < 16 =>
                        {
                            if let Some(id) = query
                                .property_settings(found.pattern_index)
                                .iter()
                                .find(|p| p.key.as_ref() == "injection.language")
                                .and_then(|p| p.value.as_deref())
                                && valid(id)
                            {
                                injections.push((id.to_owned(), local));
                            }
                        }
                        _ => {}
                    }
                }
                if let [a, b] = braces.as_slice() {
                    self.report.pairs.push([a.clone(), b.clone()]);
                }
            }
            if runner.did_exceed_match_limit() {
                self.report.partial = true;
            }
        }
        // From the widest element to the narrowest, whatever the order of rules.
        layers.sort_by_key(|(r, _): &(Range<u32>, u8)| (r.start, std::cmp::Reverse(r.end)));
        for (r, role) in layers {
            self.paint(r.start as usize..r.end as usize, role);
        }
        for (id, span) in injections {
            if let Err(e) = self.parse(&id, &src[span.clone()], base + span.start, level + 1) {
                self.warn(format!("Injection {id} · {e}"));
            } else {
                self.report.injected += 1;
            }
        }
        Ok(())
    }
    fn paint(&mut self, r: Range<usize>, role: u8) {
        if role == 0 {
            return;
        }
        if r.len() > self.paint_budget {
            self.report.partial = true;
            return;
        }
        self.paint_budget -= r.len();
        if let Some(out) = self.report.colors.get_mut(r) {
            out.fill(role);
        }
    }
    fn warn(&mut self, s: String) {
        if self.report.warnings.len() < 6 {
            self.report.warnings.push(s);
        }
    }
}
fn run() -> io::Result<()> {
    let mut args = std::env::args_os().skip(2);
    let dir = PathBuf::from(args.next().unwrap_or_default());
    let key = args
        .next()
        .unwrap_or_default()
        .into_string()
        .unwrap_or_default();
    let bundled = dir.as_os_str().is_empty();
    if !bundled && !dir.is_absolute() || !valid(&key) {
        return Err(io::Error::other(tr("Grammaire ou dossier invalide")));
    }
    let mut input = Vec::new();
    io::stdin()
        .take((MAX_INPUT + 1) as u64)
        .read_to_end(&mut input)?;
    if input.len() > MAX_INPUT {
        return Err(io::Error::other(tr(
            "Source supérieure à 2 Mio après décodage",
        )));
    }
    let report = analyze((!bundled).then_some(dir.as_path()), &key, &input)?;
    serde_json::to_writer(io::stdout().lock(), &report)?;
    Ok(())
}
pub fn analyze(dir: Option<&Path>, key: &str, input: &[u8]) -> io::Result<Report> {
    let mut analyzer = Analyzer {
        dir,
        report: Report {
            colors: vec![0; input.len()],
            ..Default::default()
        },
        paint_budget: 64 << 20,
    };
    analyzer.parse(key, input, 0, 0)?;
    Ok(analyzer.report)
}
pub fn dispatch() {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new(FLAG)) {
        return;
    }
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
    std::process::exit(0)
}
