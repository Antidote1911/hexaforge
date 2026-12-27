//! Tokenization and local executable lookup for explicit, user-entered commands.
use crate::interface::tr;
use std::{
    io,
    path::{Path, PathBuf},
};

pub(crate) fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

// Deliberately small grammar shared by Windows and Unix. Quotes group words,
// whereas backslashes, percent signs, dollar signs and operators are literal.
pub(crate) fn words(text: &str) -> io::Result<Vec<String>> {
    if text.len() > 32 << 10 || text.chars().any(hidden) {
        return Err(io::Error::other(tr(
            "Commande trop longue ou caractère invisible interdit.",
        )));
    }
    let mut list = Vec::new();
    let mut word = String::new();
    let mut quote = None;
    let mut started = false;
    for c in text.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else {
                word.push(c);
            }
        } else if matches!(c, '\'' | '"') {
            started = true;
            quote = Some(c);
        } else if c == ' ' {
            if started {
                list.push(std::mem::take(&mut word));
            }
            started = false;
        } else {
            started = true;
            word.push(c);
        }
    }
    if quote.is_some() {
        return Err(io::Error::other(tr(
            "Fermez les guillemets avant de continuer.",
        )));
    }
    if started {
        list.push(word);
    }
    if list.first().is_none_or(String::is_empty) || list.len() > 257 {
        return Err(io::Error::other(tr(
            "Un exécutable et 256 arguments au maximum sont attendus.",
        )));
    }
    Ok(list)
}

pub(crate) fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use rustix::fs::{Access, AtFlags, CWD, accessat};
        accessat(CWD, path, Access::EXEC_OK, AtFlags::empty()).is_ok()
    }
    #[cfg(windows)]
    {
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(any(windows, unix)))]
    {
        true
    }
}

pub(crate) fn resolve(name: &str) -> io::Result<PathBuf> {
    let path = Path::new(name);
    let absolute = if path.is_absolute() && executable(path) {
        Some(path.to_owned())
    } else if !name.contains(['/', '\\', ':']) && !matches!(name, "." | "..") {
        let path = std::env::var_os("PATH").unwrap_or_default();
        std::env::split_paths(&path)
            .filter(|dir| dir.is_absolute())
            .map(|dir| {
                let path = dir.join(name);
                #[cfg(windows)]
                if path.extension().is_none() {
                    return path.with_extension("exe");
                }
                path
            })
            .find(|p| executable(p))
    } else {
        None
    };
    let path = absolute.ok_or_else(|| {
        io::Error::other(tr(
            "Exécutable introuvable. Indiquez un chemin absolu ou un nom présent dans PATH.",
        ))
    })?;
    if path.to_str().is_none_or(|s| s.chars().any(hidden)) {
        return Err(io::Error::other(tr("Chemin de programme illisible.")));
    }
    Ok(path)
}
