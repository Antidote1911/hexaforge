//! Static 010 #link inventory and fixed bindings. No path or symbol lookup.
use super::{Budget, Error, Instant, Language, Limits, MAX_SOURCE, Result, include, parse};
use hexaforge_core::language::tr;
use hexaforge_core::say;
use serde::Serialize;
use std::{
    env::consts::{ARCH, OS},
    path::PathBuf,
};

/// The caller can approve or deny a known binding. It cannot provide code,
/// select a binary, or change the signature of a function.
pub trait Consent {
    fn allow(&mut self, function: Binding, cancelled: &mut dyn FnMut() -> bool) -> bool;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Binding {
    ZstdVersion,
    ZstdBound,
}

impl Binding {
    pub fn library(self) -> &'static str {
        "zstd"
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::ZstdVersion => "ZSTD_versionNumber",
            Self::ZstdBound => "ZSTD_compressBound",
        }
    }

    pub(super) fn resolve(name: &str, f: &super::ExternalFunction) -> Option<Self> {
        if f.library.as_ref() != "zstd" {
            return None;
        }
        let word = if usize::BITS == 64 { "uint64" } else { "uint" };
        match (name, f.result.as_str(), f.parameters.as_slice()) {
            ("ZSTD_versionNumber", "uint", []) => Some(Self::ZstdVersion),
            ("ZSTD_compressBound", result, [arg])
                if result == word
                    && arg.split_once(' ').is_some_and(|(ty, name)| {
                        ty == word
                            && !name.is_empty()
                            && name.chars().all(|c| c.is_alphanumeric() || c == '_')
                    }) =>
            {
                Some(Self::ZstdBound)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Inventory {
    pub os: &'static str,
    pub arch: &'static str,
    pub bits: u32,
    pub convention: Option<&'static str>,
    pub suffix: Option<&'static str>,
    pub execution: bool,
    pub warnings: Vec<String>,
    pub functions: Vec<Declaration>,
}

#[derive(Debug, Serialize)]
pub struct Declaration {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    pub line: usize,
    pub library: String,
    pub symbol: String,
    pub result: String,
    pub parameters: Vec<String>,
    pub notes: Vec<String>,
}

fn convention(os: &str, arch: &str) -> Option<&'static str> {
    match (os, arch) {
        ("windows", "x86_64") => Some("Microsoft x64"),
        ("linux" | "macos", "x86_64") => Some("System V AMD64"),
        ("windows" | "linux" | "macos", "x86") => Some("cdecl"),
        _ => None,
    }
}

fn suffix(os: &str) -> Option<&'static str> {
    match os {
        "windows" => Some(".dll"),
        "linux" => Some(".so"),
        "macos" => Some(".dylib"),
        _ => None,
    }
}

fn library_note(name: &str, os: &str) -> Option<String> {
    let name = name.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    let expected = suffix(os)?;
    if !name.contains('.') || name.ends_with(expected) || (os == "linux" && name.contains(".so.")) {
        return None;
    }
    Some(say!(
        "Extension à vérifier pour {os} · {expected} attendu" => "Check the extension for {os} · expected {expected}"
    ))
}

fn type_notes(program: &parse::Program, field: &str, result: bool, notes: &mut Vec<String>) {
    let raw = field.strip_prefix("const ").unwrap_or(field);
    let mut ty = raw.split_ascii_whitespace().next().unwrap_or_default();
    for _ in 0..32 {
        if let Some(parse::Definition::Alias(target)) = program.types.get(ty) {
            ty = target;
        } else {
            break;
        }
    }
    let ty = ty.to_ascii_lowercase();
    let scalar = matches!(
        ty.as_str(),
        "char"
            | "uchar"
            | "byte"
            | "ubyte"
            | "int8"
            | "uint8"
            | "short"
            | "ushort"
            | "int16"
            | "uint16"
            | "int"
            | "uint"
            | "int32"
            | "uint32"
            | "int64"
            | "uint64"
            | "__int64"
            | "__uint64"
            | "float"
            | "double"
            | "wchar_t"
    );
    let text = matches!(ty.as_str(), "string" | "wstring");
    let compound = raw.contains('&') || raw.contains('[');
    if !(scalar
        || text && !compound
        || result && matches!(ty.as_str(), "void" | "char[]" | "wchar_t[]"))
    {
        notes.push(say!("Type hors du profil documenté · {field}" => "Type outside the documented profile · {field}"));
    }
    if matches!(ty.as_str(), "wchar_t" | "wstring" | "wchar_t[]") {
        notes.push(tr("Unités de 16 bits à vérifier côté bibliothèque").into());
    }
    if result && (text || ty.ends_with("[]")) {
        notes.push(tr("Retour de chaîne terminé par zéro à copier").into());
    }
    if !result && compound {
        notes
            .push(say!("Argument par adresse · {field}" => "Argument passed by address · {field}"));
    }
}

/// Inspect the active branches of the prepared source, including its original
/// line map. Default expressions are parsed, never evaluated.
pub fn inspect(source: &include::Expanded, script: bool) -> Result<Inventory> {
    if source.code.len() > MAX_SOURCE {
        return Err(Error::new(1, tr("Source 010 trop longue")));
    }
    let mut budget = Budget {
        consent: None,
        debugger: None,
        start: Instant::now(),
        limits: Limits::default(),
        bytes: source.code.len(),
        fields: 0,
        total: 0,
        progress: &mut |_, _| true,
    };
    let program = if script {
        parse::script(&source.code, &mut budget)
    } else {
        parse::parse(&source.code, Language::Template, &mut budget)
    }
    .map_err(|e| source.diagnostic(e))?;
    let mut functions = Vec::new();
    let map = source.line_map();
    let mut order = program.externals.iter().collect::<Vec<_>>();
    order.sort_by_key(|(_, f)| f.line);
    for (name, f) in order {
        let (file, line) = map.location(f.line);
        let mut notes = Vec::new();
        if let Some(note) = library_note(&f.library, OS) {
            notes.push(note);
        }
        if super::api::supported(name) || script && super::api::script_profile(name).is_some() {
            notes.push(tr("Ce nom désigne aussi une fonction intégrée").into());
        }
        type_notes(&program, &f.result, true, &mut notes);
        for param in &f.parameters {
            type_notes(&program, param, false, &mut notes);
        }
        budget.charge(
            f.line,
            f.library.len() + name.len() + notes.iter().map(String::len).sum::<usize>(),
        )?;
        functions.push(Declaration {
            source: file.map(|p| p.to_owned()),
            line,
            library: f.library.to_string(),
            symbol: name.clone(),
            result: f.result.clone(),
            parameters: f.parameters.clone(),
            notes,
        });
    }
    Ok(Inventory {
        os: OS,
        arch: ARCH,
        bits: usize::BITS,
        convention: convention(OS, ARCH),
        suffix: suffix(OS),
        execution: false,
        warnings: source.warnings.clone(),
        functions,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_list_documented_targets_and_report_foreign_suffixes() {
        for (os, arch, abi, ext) in [
            ("windows", "x86", "cdecl", ".dll"),
            ("windows", "x86_64", "Microsoft x64", ".dll"),
            ("linux", "x86_64", "System V AMD64", ".so"),
            ("macos", "x86_64", "System V AMD64", ".dylib"),
        ] {
            assert_eq!(convention(os, arch), Some(abi));
            assert_eq!(suffix(os), Some(ext));
            assert!(library_note("dir.a/mesure", os).is_none());
            assert!(library_note(&format!("mesure{ext}"), os).is_none());
        }
        assert!(library_note("mesure.so.4", "linux").is_none());
        assert!(library_note("station.DLL", "linux").is_some());
        assert!(convention("macos", "aarch64").is_none());
        assert!(convention("unknown", "x86_64").is_none());
    }
}
