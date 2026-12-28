use crate::interface::say;
use crate::interface::tr;
use crate::{config, preferences};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

pub(super) fn dispatch(args: &[OsString]) -> io::Result<bool> {
    let Some((flag, rest)) = args.split_first() else {
        return Ok(false);
    };
    if flag == "--no-ui" || flag == "--headless" {
        if super::tools::dispatch(rest)? {
            return Ok(true);
        }
        match rest {
            [] => println!("{}", crate::interface::tr(super::HELP)),
            [a] if a == "--help" || a == "-h" || a == "--version" || a == "-V" => {
                super::parse(rest.iter().cloned())?;
            }
            [a, file] if a == "--file-info" => {
                let source = hexaforge_core::Snapshot::open_read_only(file)?;
                let len = source.len();
                let (description, mime) = crate::identify::describe_file(source)?;
                println!(
                    "{}",
                    hexaforge_core::say!("{}\n{len} octets\n{description}\n{mime}" => "{}\n{len} bytes\n{description}\n{mime}",
                        Path::new(file).display()
                    )
                );
            }
            _ => {
                return Err(io::Error::other(tr(
                    "Commande sans interface attendue après --no-ui",
                )));
            }
        }
        return Ok(true);
    }
    let reset =
        |x: &OsString| x == "--reset-layout" || x == "--reset-settings" || x == "--reset-all";
    let (option, portable) = match args {
        [a] if reset(a) => (a, false),
        [a, b] if a == "--portable" && reset(b) => (b, true),
        [a, b] if b == "--portable" && reset(a) => (a, true),
        _ if reset(flag) => {
            return Err(io::Error::other(tr(
                "Réinitialisation seule ou avec --portable",
            )));
        }
        _ => return Ok(false),
    };
    if portable {
        config::portable::enable()?;
    }
    let dir = config::path("")?;
    let backup = if option == "--reset-all" {
        config::reset::everything(&dir)?
    } else {
        archive(&dir, option == "--reset-layout")?
    };
    match backup {
        Some(backup) => println!(
            "{}",
            hexaforge_core::say!("Réglages archivés dans {}" => "Settings archived in {}", backup.display())
        ),
        None => println!(
            "{}",
            hexaforge_core::say!("Aucun réglage à réinitialiser." => "No settings to reset.")
        ),
    }
    Ok(true)
}

fn archive(dir: &Path, layout_only: bool) -> io::Result<Option<PathBuf>> {
    let mut files = Vec::new();
    for file in preferences::reset_files(layout_only) {
        let path = dir.join(file);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_file() => files.push(file.into()),
            Ok(_) => {
                return Err(io::Error::other(say!(
                    "Réglage non ordinaire · {}" => "Settings entry is not a regular file · {}",
                    path.display()
                )));
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    config::reset::relocate(dir, &files)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_reset_is_selective_and_full_reset_preserves_user_files() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        assert!(archive(root, false)?.is_none());
        let files = preferences::reset_files(false);
        for f in &files {
            fs::write(root.join(f), format!("essai · {f}"))?;
        }
        let data = [
            "bookmarks.json",
            "model-breakpoints.json",
            "field-favorites.json",
            "other.json",
            "measurements.bin",
        ];
        for f in data {
            fs::write(root.join(f), "données")?;
        }
        fs::create_dir(root.join("models"))?;
        fs::write(root.join("models/exemple.bt"), "uint x;")?;
        let first = archive(root, true)?.unwrap();
        assert_eq!(fs::read_dir(&first)?.count(), 1);
        assert!(first.join("workspaces.json").is_file());
        assert!(root.join("windows.json").is_file());
        assert!(archive(root, true)?.is_none());
        let second = archive(root, false)?.unwrap();
        assert_ne!(first, second);
        for f in files {
            assert!(!root.join(f).exists());
            let backup = if f == "workspaces.json" {
                &first
            } else {
                &second
            };
            assert_eq!(fs::read_to_string(backup.join(f))?, format!("essai · {f}"));
        }
        for f in data {
            assert_eq!(fs::read_to_string(root.join(f))?, "données");
        }
        assert!(root.join("models/exemple.bt").exists());
        assert!(archive(root, false)?.is_none());
        Ok(())
    }

    #[test]
    fn invalid_entry_is_detected_before_any_preferences_are_moved() -> io::Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::write(root.join("appearance.json"), "configuration")?;
        fs::create_dir(root.join("windows.json"))?;
        assert!(archive(root, false).is_err());
        assert_eq!(
            fs::read_to_string(root.join("appearance.json"))?,
            "configuration"
        );
        assert_eq!(fs::read_dir(root)?.count(), 2);
        Ok(())
    }
}
