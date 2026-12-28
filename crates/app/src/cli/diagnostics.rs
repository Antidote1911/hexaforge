use crate::interface::tr;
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
        _ => Err(io::Error::other(tr(
            "--log-level attend debug, info, warning ou error",
        ))),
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
    writeln!(
        out,
        "{}",
        hexaforge_core::say!("Cible · {ARCH} / {OS} · {} bits" => "Target · {ARCH} / {OS} · {} bits", usize::BITS)
    )?;
    writeln!(
        out,
        "{}",
        hexaforge_core::say!("Dernière révision documentée · {last}" => "Latest documented revision · {last}")
    )?;
    #[cfg(target_os = "linux")]
    writeln!(
        out,
        "{}",
        hexaforge_core::say!("Bureau · Wayland / X11 · CUPS facultatif" => "Desktop · Wayland / X11 · CUPS optional")
    )?;
    #[cfg(target_os = "windows")]
    writeln!(
        out,
        "{}",
        hexaforge_core::say!("Bureau · Win32" => "Desktop · Win32")
    )?;
    writeln!(
        out,
        "Tree-sitter · ABI {}–{}",
        tree_sitter::MIN_COMPATIBLE_LANGUAGE_VERSION,
        tree_sitter::LANGUAGE_VERSION
    )?;
    writeln!(
        out,
        "{}",
        hexaforge_core::say!("Tests d’interface · --ui-test" => "Interface tests · --ui-test")
    )
}

fn folder(arg: &OsStr) -> io::Result<PathBuf> {
    let dir = Path::new(arg).canonicalize()?;
    if !dir.is_dir() {
        return Err(io::Error::other(tr("Dossier de grammaires attendu")));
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
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("Avis · {warning}" => "Notice · {warning}")
        )?;
    }
    Ok(())
}
