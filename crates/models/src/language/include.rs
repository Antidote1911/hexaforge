//! Expand only the supplied UTF-8 sources. Resolution never touches the filesystem.
mod imports;
mod preprocessor;
use super::{Error, Language, MAX_SOURCE};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use preprocessor::{Context, Output, Processor};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

pub type Sources = BTreeMap<PathBuf, String>;
#[derive(Debug, PartialEq, Eq)]
pub struct Missing {
    pub file: PathBuf,
    pub from: PathBuf,
    pub line: usize,
    pub root_line: usize,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Issue {
    Include(Missing),
    Invalid(Error),
}
#[derive(Debug, Clone)]
struct Marker {
    output: usize,
    file: PathBuf,
    line: usize,
    root_line: usize,
}
#[derive(Default, Debug)]
pub struct Expanded {
    pub code: String,
    pub warnings: Vec<String>,
    first_warning: Option<Box<Error>>,
    markers: Vec<Marker>,
    lines: usize,
}
/// Compact mapping from expanded source lines to approved input files.
#[derive(Default, Debug, Clone)]
pub struct LineMap(Vec<Marker>);
impl LineMap {
    pub fn location(&self, line: usize) -> (Option<&Path>, usize) {
        let index = self.0.partition_point(|m| m.output <= line);
        let Some(m) = index.checked_sub(1).map(|i| &self.0[i]) else {
            return (None, line);
        };
        (
            (!m.file.as_os_str().is_empty()).then_some(m.file.as_path()),
            m.line + (line - m.output),
        )
    }
}
impl Expanded {
    /// Promote a preprocessor warning before evaluating any template code.
    /// The error retains the original include and the root include line.
    pub fn deny_warnings(&self) -> Result<(), Error> {
        if let Some(first) = &self.first_warning {
            return Err(Error {
                recoverable: false,
                line: first.line,
                included: first.included.clone(),
                message: first.message.clone(),
                output: None,
            });
        }
        Ok(())
    }

    pub(super) fn line_map(&self) -> LineMap {
        LineMap(self.markers.clone())
    }
    pub fn into_line_map(self) -> LineMap {
        LineMap(self.markers)
    }
    pub fn root_line(&self, line: usize) -> usize {
        let i = self.markers.partition_point(|m| m.output <= line);
        if i == 0 {
            return line;
        }
        let m = &self.markers[i - 1];
        if m.file.as_os_str().is_empty() {
            m.line + line - m.output
        } else {
            m.root_line
        }
    }
    pub fn diagnostic(&self, mut error: Error) -> Error {
        let i = self.markers.partition_point(|m| m.output <= error.line);
        if i == 0 {
            return error;
        }
        let m = &self.markers[i - 1];
        let line = m.line + (error.line - m.output);
        if m.file.as_os_str().is_empty() {
            error.line = line;
        } else {
            error.line = m.root_line;
            error.included = Some((m.file.clone(), line));
            error.message = say!("{} · ligne {line} — {}" => "{} · line {line} — {}", m.file.display(), error.message);
        }
        error
    }
    fn mark(&mut self, file: &Path, line: usize, root_line: usize) {
        self.markers.push(Marker {
            output: self.lines + 1,
            file: file.into(),
            line,
            root_line,
        });
    }
}
fn comment_state(line: &str, mut block: bool) -> bool {
    let b = line.as_bytes();
    let mut i = 0;
    let mut quote = None;
    while i < b.len() {
        let c = b[i];
        let next = b.get(i + 1);
        if block {
            if c == b'*' && next == Some(&b'/') {
                block = false;
                i += 1;
            }
        } else if let Some(q) = quote {
            if c == b'\\' {
                i += 1;
            } else if c == q {
                quote = None;
            }
        } else if c == b'/' && next == Some(&b'/') {
            break;
        } else if c == b'/' && next == Some(&b'*') {
            block = true;
            i += 1;
        } else if matches!(c, b'"' | b'\'') {
            quote = Some(c);
        }
        i += 1;
    }
    block
}
fn include_path(line: &str) -> Result<Option<PathBuf>, &'static str> {
    let Some(rest) = line
        .trim_start()
        .strip_prefix('#')
        .and_then(|r| r.trim_start().strip_prefix("include"))
    else {
        return Ok(None);
    };
    let rest = rest.trim_start();
    let end = match rest.as_bytes().first() {
        Some(b'"') => '"',
        Some(b'<') => '>',
        _ => return Err(tr("Nom de fichier attendu entre guillemets ou chevrons")),
    };
    let (name, tail) = rest[1..]
        .split_once(end)
        .ok_or(tr("Nom d’inclusion non terminé"))?;
    let tail = tail.trim();
    if !tail.is_empty() && !tail.starts_with("//") {
        return Err(tr("Fin de directive d’inclusion inattendue"));
    }
    normalized(name).map(Some)
}

fn normalized(name: &str) -> Result<PathBuf, &'static str> {
    if name.is_empty()
        || name.len() > 512
        || name.contains(':')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err(tr("Nom d’inclusion invalide"));
    }
    let path = PathBuf::from(name.replace('\\', "/"));
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        || path.file_name().is_none()
    {
        return Err(tr("L’inclusion doit rester dans le dossier du modèle"));
    }
    Ok(path
        .components()
        .filter_map(|c| {
            if let Component::Normal(n) = c {
                Some(n)
            } else {
                None
            }
        })
        .collect())
}

struct Builder<'a> {
    modules: std::collections::BTreeSet<(PathBuf, String)>,
    scope: String,
    files: &'a Sources,
    out: Expanded,
    stack: Vec<PathBuf>,
    count: usize,
    bytes: usize,
    processor: Option<Processor>,
}
impl Builder<'_> {
    fn append(&mut self, file: &Path, code: &str, root_line: usize) -> Result<(), Issue> {
        self.bytes = self.bytes.saturating_add(code.len());
        if self.bytes > MAX_SOURCE {
            return Err(Issue::Invalid(Error::new(
                root_line.max(1),
                tr("Sources cumulées limitées à 1 Mio"),
            )));
        }
        self.out.mark(file, 1, root_line);
        let mut context = Context::default();
        let mut lines = code
            .strip_prefix('\u{feff}')
            .unwrap_or(code)
            .split_inclusive('\n')
            .enumerate();
        while let Some((i, original)) = lines.next() {
            let at = i + 1;
            let source_line = if root_line == 0 { at } else { root_line };
            let invalid = |msg: &str| {
                let mut error = Error::new(
                    source_line,
                    if root_line == 0 {
                        msg.into()
                    } else {
                        say!("{} · ligne {at} — {msg}" => "{} · line {at} — {msg}", file.display())
                    },
                );
                if root_line != 0 {
                    error.included = Some((file.to_owned(), at));
                }
                Issue::Invalid(error)
            };
            let mut last = at;
            let mut line = std::borrow::Cow::Borrowed(original);
            let mut path = None;
            let mut alias = None;
            if let Some(processor) = &mut self.processor {
                let mut logical =
                    std::borrow::Cow::Borrowed(original.trim_end_matches(['\n', '\r']));
                if !context.comment
                    && logical
                        .trim_start()
                        .strip_prefix('#')
                        .is_some_and(|s| s.trim_start().starts_with("define"))
                {
                    while logical.ends_with('\\') {
                        let Some((j, continuation)) = lines.next() else {
                            return Err(invalid(tr("Définition multiligne inachevée")));
                        };
                        last = j + 1;
                        logical.to_mut().pop();
                        logical
                            .to_mut()
                            .push_str(continuation.trim_end_matches(['\n', '\r']));
                    }
                }
                let output = processor
                    .process(&logical, at, &mut context)
                    .map_err(|why| invalid(&why))?;
                let mut generated = match output {
                    Output::Code(text) => text,
                    Output::Include(text) => {
                        path = include_path(&text).map_err(invalid)?;
                        String::new()
                    }
                    Output::Warning(message) => {
                        if self.out.first_warning.is_none()
                            && let Issue::Invalid(error) = invalid(
                                &say!("Avertissement traité comme erreur · {message}" => "Warning treated as an error · {message}"),
                            )
                        {
                            self.out.first_warning = Some(Box::new(error));
                        }
                        if self.out.warnings.len() >= 40 {
                            return Err(invalid(tr("Plus de 40 avertissements du préprocesseur")));
                        }
                        let origin = if root_line == 0 {
                            String::new()
                        } else {
                            format!("{} · ", file.display())
                        };
                        self.out
                            .warnings
                            .push(say!("{origin}Ligne {at} · {message}" => "{origin}Line {at} · {message}"));
                        String::new()
                    }
                    Output::Blank => String::new(),
                };
                generated.extend(std::iter::repeat_n('\n', last - at + 1));
                line = std::borrow::Cow::Owned(generated);
            } else {
                if !context.comment {
                    if let Some((module, name)) = imports::module(&line).map_err(invalid)? {
                        path = Some(module);
                        alias = Some(name);
                    } else if line.split("//").next().unwrap().trim() == "#pragma once" {
                        self.modules.insert((file.to_owned(), self.scope.clone()));
                        line = std::borrow::Cow::Borrowed("\n");
                    } else {
                        path = include_path(&line).map_err(invalid)?;
                    }
                }
                context.comment = comment_state(&line, context.comment);
            }
            if let Some(path) = path {
                self.count += 1;
                if self.count > 32 || self.stack.len() >= 12 {
                    return Err(invalid(tr(
                        "Limite de 32 inclusions ou de 12 niveaux atteinte",
                    )));
                }
                let child = file.parent().unwrap_or(Path::new("")).join(path);
                if child.as_os_str().len() > 1024 {
                    return Err(invalid(tr("Chemin d’inclusion trop long")));
                }
                if self.processor.is_none() && self.stack.contains(&child) {
                    return Err(invalid(tr("Cycle entre les fichiers inclus")));
                }
                let outer = self.scope.len();
                let namespace = alias.as_deref().unwrap_or_default();
                if !namespace.is_empty() {
                    self.scope.push_str("::");
                    self.scope.push_str(namespace);
                }
                let Some(content) = self.files.get(&child) else {
                    return Err(Issue::Include(Missing {
                        file: child,
                        from: file.into(),
                        line: at,
                        root_line: source_line,
                    }));
                };
                let key = (child.clone(), self.scope.clone());
                if self.processor.is_none() && self.modules.contains(&key) {
                    self.scope.truncate(outer);
                    self.out.mark(file, last + 1, root_line);
                    continue;
                }
                if alias.is_some() {
                    self.modules.insert(key);
                }
                if !namespace.is_empty() {
                    self.out
                        .code
                        .push_str(&format!("namespace {namespace} {{\n"));
                    self.out.lines += 1;
                }
                self.stack.push(child.clone());
                self.append(&child, content, source_line)?;
                self.stack.pop();
                self.scope.truncate(outer);
                if !namespace.is_empty() {
                    self.out.mark(file, at, root_line);
                    self.out.code.push_str("}\n");
                    self.out.lines += 1;
                }
                self.out.mark(file, last + 1, root_line);
            } else {
                self.out.code.push_str(&line);
                if !line.ends_with('\n') && !file.as_os_str().is_empty() {
                    self.out.code.push('\n');
                }
                if self.out.code.len() > MAX_SOURCE {
                    return Err(invalid(tr("Source développée limitée à 1 Mio")));
                }
                self.out.lines += last - at + 1;
            }
        }
        if let Some(line) = context.unclosed() {
            let mut e = Error::new(line, tr("Condition sans #endif"));
            if root_line != 0 {
                e.included = Some((file.to_owned(), line));
                e.line = root_line;
                e.message = say!("{} · ligne {line} — {}" => "{} · line {line} — {}", file.display(), e.message);
            }
            return Err(Issue::Invalid(e));
        }
        if context.comment {
            return Err(Issue::Invalid(Error::new(
                if root_line == 0 {
                    code.lines().count().max(1)
                } else {
                    root_line
                },
                tr("Commentaire non terminé dans la source"),
            )));
        }
        Ok(())
    }
}
pub fn expand(code: &str, files: &Sources) -> Result<Expanded, Issue> {
    build(code, files, None)
}

/// Only the active branches of a Binary Template can request an inclusion.
pub fn prepare(code: &str, files: &Sources, language: Language) -> Result<Expanded, Issue> {
    build(
        code,
        files,
        (language == Language::Template).then(|| Processor::new(false)),
    )
}

/// Prepare a 010 script with the same directives and the script environment flag.
pub fn prepare_script(code: &str, files: &Sources) -> Result<Expanded, Issue> {
    build(code, files, Some(Processor::new(true)))
}
fn build(code: &str, files: &Sources, processor: Option<Processor>) -> Result<Expanded, Issue> {
    let mut b = Builder {
        modules: Default::default(),
        scope: String::new(),
        files,
        processor,
        out: Expanded::default(),
        stack: vec![],
        count: 0,
        bytes: 0,
    };
    b.append(Path::new(""), code, 0)?;
    Ok(b.out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_files_relative_to_parent_and_line_mapping() {
        let src = "// essai\n#include \"types/words.bt\"\nWord taille;\n";
        let mut files = Sources::new();
        let Issue::Include(a) = expand(src, &files).unwrap_err() else {
            panic!()
        };
        assert_eq!(a.root_line, 2);
        files.insert(a.file, "// t\n#include <base.bt>\n".into());
        let Issue::Include(b) = expand(src, &files).unwrap_err() else {
            panic!()
        };
        assert_eq!(b.file, Path::new("types/base.bt"));
        assert_eq!(b.from, Path::new("types/words.bt"));
        assert_eq!(b.line, 2);
        files.insert(b.file, "typedef ushort Word;".into());
        let out = expand(src, &files).unwrap();
        assert_eq!(
            out.code,
            "// essai\n// t\ntypedef ushort Word;\nWord taille;\n"
        );
        assert_eq!(out.diagnostic(Error::new(4, "a")).line, 3);
        let inside = out.diagnostic(Error::new(3, "b"));
        assert_eq!(inside.line, 2);
        assert_eq!(inside.included, Some(("types/base.bt".into(), 1)));
        assert!(inside.message.contains("types/base.bt · ligne 1"));
    }
    #[test]
    fn comments_are_ignored_and_unsafe_names_and_cycles_are_refused() {
        let mut files = Sources::new();
        let src = "/*\n#include <ignore>\n*/\n// #include <other>\n";
        assert_eq!(expand(src, &files).unwrap().code, src);
        for name in [
            "/etc/test",
            "a/../x",
            "..\\x",
            "C:/x",
            "./",
            "x\u{202e}a",
            "",
        ] {
            assert!(matches!(
                expand(&format!("#include <{name}>"), &files),
                Err(Issue::Invalid(_))
            ));
        }
        files.insert("one".into(), "#include <two>".into());
        files.insert("two".into(), "#include <one>".into());
        assert!(matches!(
            expand("#include <one>", &files),
            Err(Issue::Invalid(_))
        ));
        files.insert("two".into(), "x".repeat(MAX_SOURCE));
        assert!(matches!(
            expand("#include <one>", &files),
            Err(Issue::Invalid(_))
        ));
    }
}
