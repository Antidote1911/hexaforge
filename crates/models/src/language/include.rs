//! Expand only the supplied UTF-8 sources. Resolution never touches the filesystem.
use super::{Error, MAX_SOURCE};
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
#[derive(Debug)]
struct Marker {
    output: usize,
    file: PathBuf,
    line: usize,
    root_line: usize,
}
#[derive(Default, Debug)]
pub struct Expanded {
    pub code: String,
    markers: Vec<Marker>,
    lines: usize,
}
impl Expanded {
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
            error.message = format!("{} · ligne {line} — {}", m.file.display(), error.message);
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
        _ => return Err("Nom de fichier attendu entre guillemets ou chevrons"),
    };
    let (name, tail) = rest[1..]
        .split_once(end)
        .ok_or("Nom d’inclusion non terminé")?;
    let tail = tail.trim();
    if !tail.is_empty() && !tail.starts_with("//") {
        return Err("Fin de directive d’inclusion inattendue");
    }
    if name.is_empty()
        || name.len() > 512
        || name.contains(':')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err("Nom d’inclusion invalide");
    }
    let path = PathBuf::from(name.replace('\\', "/"));
    if path
        .components()
        .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
        || path.file_name().is_none()
    {
        return Err("L’inclusion doit rester dans le dossier du modèle");
    }
    Ok(Some(
        path.components()
            .filter_map(|c| {
                if let Component::Normal(n) = c {
                    Some(n)
                } else {
                    None
                }
            })
            .collect(),
    ))
}

struct Builder<'a> {
    files: &'a Sources,
    out: Expanded,
    stack: Vec<PathBuf>,
    count: usize,
    bytes: usize,
}
impl Builder<'_> {
    fn append(&mut self, file: &Path, code: &str, root_line: usize) -> Result<(), Issue> {
        self.bytes = self.bytes.saturating_add(code.len());
        if self.bytes > MAX_SOURCE {
            return Err(Issue::Invalid(Error::new(
                root_line.max(1),
                "Sources cumulées limitées à 1 Mio",
            )));
        }
        self.out.mark(file, 1, root_line);
        let mut block = false;
        for (i, line) in code
            .strip_prefix('\u{feff}')
            .unwrap_or(code)
            .split_inclusive('\n')
            .enumerate()
        {
            let at = i + 1;
            let source_line = if root_line == 0 { at } else { root_line };
            let invalid = |msg: &str| {
                let mut error = Error::new(
                    source_line,
                    if root_line == 0 {
                        msg.into()
                    } else {
                        format!("{} · ligne {at} — {msg}", file.display())
                    },
                );
                if root_line != 0 {
                    error.included = Some((file.to_owned(), at));
                }
                Issue::Invalid(error)
            };
            if !block && let Some(path) = include_path(line).map_err(invalid)? {
                self.count += 1;
                if self.count > 32 || self.stack.len() >= 12 {
                    return Err(invalid("Limite de 32 inclusions ou de 12 niveaux atteinte"));
                }
                let child = file.parent().unwrap_or(Path::new("")).join(path);
                if child.as_os_str().len() > 1024 {
                    return Err(invalid("Chemin d’inclusion trop long"));
                }
                if self.stack.contains(&child) {
                    return Err(invalid("Cycle entre les fichiers inclus"));
                }
                let Some(content) = self.files.get(&child) else {
                    return Err(Issue::Include(Missing {
                        file: child,
                        from: file.into(),
                        line: at,
                        root_line: source_line,
                    }));
                };
                self.stack.push(child.clone());
                self.append(&child, content, source_line)?;
                self.stack.pop();
                self.out.mark(file, at + 1, root_line);
            } else {
                block = comment_state(line, block);
                self.out.code.push_str(line);
                if !line.ends_with('\n') && !file.as_os_str().is_empty() {
                    self.out.code.push('\n');
                }
                self.out.lines += 1;
            }
        }
        if block {
            return Err(Issue::Invalid(Error::new(
                if root_line == 0 {
                    code.lines().count().max(1)
                } else {
                    root_line
                },
                "Commentaire non terminé dans la source",
            )));
        }
        Ok(())
    }
}
pub fn expand(code: &str, files: &Sources) -> Result<Expanded, Issue> {
    let mut b = Builder {
        files,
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
