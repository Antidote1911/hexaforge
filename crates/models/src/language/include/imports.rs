use super::*;
use hexaforge_core::language::tr;

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// A module name maps to a .pat source. A quoted path names the exact file.
/// The caller resolves only sources already supplied for this evaluation.
pub(super) fn module(line: &str) -> Result<Option<(PathBuf, String)>, &'static str> {
    let Some(rest) = line.trim_start().strip_prefix("import") else {
        return Ok(None);
    };
    if !rest.starts_with(char::is_whitespace) {
        return Ok(None);
    }
    let rest = rest.trim_start();
    if rest.starts_with('*') {
        return Err(tr(
            "L’import d’un modèle entier comme type n’est pas pris en charge",
        ));
    }
    let (path, tail) = if let Some(quoted) = rest.strip_prefix('"') {
        let (file, tail) = quoted
            .split_once('"')
            .ok_or(tr("Chemin de module non terminé"))?;
        (normalized(file)?, tail)
    } else {
        let end = rest
            .find(|c: char| c == ';' || c.is_whitespace())
            .ok_or(tr("Point-virgule attendu après import"))?;
        let (module, tail) = rest.split_at(end);
        if !module.split('.').all(identifier) {
            return Err(tr("Nom de module invalide"));
        }
        (
            normalized(&format!("{}.pat", module.replace('.', "/")))?,
            tail,
        )
    };
    let (alias, comment) = tail
        .split_once(';')
        .ok_or(tr("Point-virgule attendu après import"))?;
    if !comment.trim().is_empty() && !comment.trim_start().starts_with("//") {
        return Err(tr("Placez une seule instruction import par ligne"));
    }
    let alias = alias.trim();
    let namespace = if alias.is_empty() {
        ""
    } else {
        let name = alias
            .strip_prefix("as")
            .filter(|s| s.starts_with(char::is_whitespace))
            .ok_or(tr("Alias attendu après as"))?
            .trim();
        if name.len() > 512 || !name.split("::").all(identifier) {
            return Err(tr("Alias de module invalide"));
        }
        name
    };
    Ok(Some((path, namespace.into())))
}
