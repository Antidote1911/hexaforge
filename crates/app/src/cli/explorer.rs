//! Optional per-user Explorer verb. No automatic registration on launch.
use crate::interface::tr;
use std::io::{self, Write};

pub(super) fn dispatch(action: &str, _out: &mut dyn Write) -> io::Result<()> {
    if !matches!(action, "install" | "remove" | "status") {
        return Err(io::Error::other(tr(
            "--context-menu attend status, install ou remove",
        )));
    }
    #[cfg(windows)]
    return registry::run(action, _out);
    #[cfg(not(windows))]
    Err(io::Error::other(tr(
        "Le menu de l’Explorateur nécessite Windows",
    )))
}

#[cfg(any(test, windows))]
fn values(path: &str) -> io::Result<(String, String)> {
    if path.is_empty() || path.contains(['"', '%']) || path.chars().any(char::is_control) {
        return Err(io::Error::other(tr(
            "Chemin incompatible avec le menu de l’Explorateur",
        )));
    }
    Ok((format!(r#""{path}",0"#), format!(r#""{path}" -- "%1""#)))
}

#[cfg(windows)]
mod registry {
    use super::*;
    use windows_sys::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, REG_CREATED_NEW_KEY},
        types::ToRegValue,
    };

    const VERB: &str = r"Software\Classes\*\shell\HexaForge.Open";
    const LABEL: &str = "Ouvrir avec HexaForge";
    const COMMAND: &str = "command";

    fn conflict() -> io::Error {
        io::Error::other(tr(
            "Entrée de menu différente ou personnalisée. Aucune modification.",
        ))
    }

    fn owned(root: &RegKey, icon: &str, command: &str) -> io::Result<bool> {
        let verb = match root.open_subkey(VERB) {
            Ok(k) => k,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        let info = verb.query_info()?;
        if info.sub_keys != 1
            || info.values != 2
            || verb.get_raw_value("").ok().as_ref() != Some(&LABEL.to_reg_value())
            || verb.get_raw_value("Icon").ok().as_ref() != Some(&icon.to_reg_value())
        {
            return Err(conflict());
        }
        let sub = verb.open_subkey(COMMAND).map_err(|_| conflict())?;
        let info = sub.query_info()?;
        if info.sub_keys != 0
            || info.values != 1
            || sub.get_raw_value("").ok().as_ref() != Some(&command.to_reg_value())
        {
            return Err(conflict());
        }
        Ok(true)
    }

    fn install(root: &RegKey, icon: &str, command: &str) -> io::Result<()> {
        let (key, disposition) = root.create_subkey(VERB)?;
        if disposition != REG_CREATED_NEW_KEY {
            return Err(conflict());
        }
        let mut made_command = false;
        let result = (|| {
            key.set_value("", &LABEL)?;
            key.set_value("Icon", &icon)?;
            let (child, disposition) = key.create_subkey(COMMAND)?;
            if disposition != REG_CREATED_NEW_KEY {
                return Err(conflict());
            }
            made_command = true;
            child.set_value("", &command)
        })();
        drop(key);
        if result.is_err() {
            if made_command {
                let _ = root.delete_subkey(format!(r"{VERB}\{COMMAND}"));
            }
            let _ = root.delete_subkey(VERB);
        }
        result
    }

    pub(super) fn run(action: &str, out: &mut dyn Write) -> io::Result<()> {
        let path = std::env::current_exe()?;
        let path = path
            .to_str()
            .ok_or_else(|| io::Error::other(tr("Chemin Windows invalide")))?;
        let (icon, command) = values(path)?;
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let installed = owned(&root, &icon, &command)?;
        match (action, installed) {
            ("install", false) => install(&root, &icon, &command)?,
            ("remove", true) => {
                root.delete_subkey(format!(r"{VERB}\{COMMAND}"))?;
                root.delete_subkey(VERB)?;
            }
            _ => {
                return writeln!(
                    out,
                    "{} · {command}",
                    if installed { tr("Présent") } else { "Absent" }
                );
            }
        }
        // SHCNE_ASSOCCHANGED has no item payload. Ask Explorer to refresh its cache.
        unsafe {
            SHChangeNotify(
                SHCNE_ASSOCCHANGED as i32,
                SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
        writeln!(
            out,
            "{} · {command}",
            if action == "install" {
                "Installé"
            } else {
                tr("Retiré")
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_and_executable_are_separate_quoted_arguments_after_the_option_terminator() {
        let (icon, command) = values(r"C:\Édition libre\HexaForge.exe").unwrap();
        assert_eq!(icon, r#""C:\Édition libre\HexaForge.exe",0"#);
        assert_eq!(command, r#""C:\Édition libre\HexaForge.exe" -- "%1""#);
        for bad in ["", "c:%1.exe", "a\n.exe", "a\"b.exe"] {
            assert!(values(bad).is_err());
        }
        assert!(dispatch("unknown", &mut vec![]).is_err());
    }
}
