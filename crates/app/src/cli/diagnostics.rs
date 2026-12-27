use crate::{Severity, text_view::tree};
use std::{
    ffi::OsStr,
    io::{self, Write},
    path::{Path, PathBuf},
};

pub(super) fn level(arg: &OsStr) -> io::Result<Severity> {
    match arg.to_str() {
        Some("debug") => Ok(Severity::Debug),
        Some("info") => Ok(Severity::Info),
        Some("warning" | "warn") => Ok(Severity::Warning),
        Some("error") => Ok(Severity::Error),
        _ => Err(io::Error::other(
            "--log-level attend debug, info, warning ou error",
        )),
    }
}

pub(super) fn version(out: &mut dyn Write) -> io::Result<()> {
    use std::env::consts::{ARCH, OS};
    let revisions = include_str!("../../../../docs/revisions.tsv");
    let last = revisions
        .lines()
        .next()
        .and_then(|row| row.split_once('\t'))
        .map_or("—", |(id, _)| id);
    let mode = if cfg!(debug_assertions) {
        "debug"
    } else {
        "release"
    };
    writeln!(out, "HexaForge {} · {mode}", env!("CARGO_PKG_VERSION"))?;
    writeln!(out, "Cible · {ARCH} / {OS} · {} bits", usize::BITS)?;
    writeln!(out, "Dernière révision documentée · {last}")?;
    #[cfg(target_os = "linux")]
    writeln!(out, "Bureau · Wayland / X11 · CUPS facultatif")?;
    #[cfg(target_os = "windows")]
    writeln!(out, "Bureau · Win32")?;
    writeln!(
        out,
        "Tree-sitter · ABI {}–{}",
        tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION,
        tree_sitter::LANGUAGE_VERSION
    )?;
    writeln!(out, "Tests d’interface · --ui-test")
}

fn folder(arg: &OsStr) -> io::Result<PathBuf> {
    let dir = Path::new(arg).canonicalize()?;
    if !dir.is_dir() {
        return Err(io::Error::other("Dossier de grammaires attendu"));
    }
    Ok(dir)
}
pub(super) fn list(arg: &OsStr, out: &mut dyn Write) -> io::Result<()> {
    let dir = folder(arg)?;
    for (key, name, path) in tree::grammar_files(&dir) {
        writeln!(out, "{key}\t{name}\t{}", path.display())?;
    }
    Ok(())
}
pub(super) fn validate(arg: &OsStr, key: &str, out: &mut dyn Write) -> io::Result<()> {
    let dir = folder(arg)?;
    let report = tree::validate_grammar(&dir, key)?;
    writeln!(out, "Tree-sitter · {key} · ABI {} · OK", report.abi)?;
    for warning in report.warnings {
        writeln!(out, "Avis · {warning}")?;
    }
    Ok(())
}
