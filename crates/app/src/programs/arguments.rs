use super::Program;
use crate::Tab;
use crate::interface::say;
use crate::interface::tr;
use std::{
    ffi::OsString,
    io,
    process::{Command, Stdio},
};

impl Program {
    fn argument(&self, line: &str, tab: &Tab) -> io::Result<OsString> {
        let selection = tab.cursor.selection(tab.doc.len());
        let number = |n: u64| {
            if self.hex {
                format!("0x{n:X}")
            } else {
                n.to_string()
            }
        };
        let address = |n| {
            number(if self.displayed {
                tab.base.display(n)
            } else {
                n
            })
        };
        let mut result = OsString::new();
        let mut rest = line;
        while let Some((before, after)) = rest.split_once('%') {
            result.push(before);
            let Some(token) = after.chars().next() else {
                return Err(io::Error::other(tr("Utilisez %% pour un signe % littéral")));
            };
            rest = &after[token.len_utf8()..];
            match token {
                '%' => result.push("%"),
                'f' => {
                    if let Some(path) = tab.source_path() {
                        result.push(path);
                    }
                }
                'c' => result.push(address(tab.cursor.pos)),
                's' | 'z' if tab.columns.active() => {
                    return Err(io::Error::other(tr(
                        "Sélectionnez une plage continue pour %s et %z",
                    )));
                }
                's' => {
                    if let Some(range) = &selection {
                        result.push(address(range.start));
                    }
                }
                'z' => result.push(number(selection.as_ref().map_or(0, |r| r.end - r.start))),
                _ => {
                    return Err(io::Error::other(say!(
                        "Code d’argument inconnu — %{token}" => "Unknown argument code — %{token}"
                    )));
                }
            }
        }
        result.push(rest);
        Ok(result)
    }

    pub(super) fn expand(&self, tab: &Tab) -> io::Result<Vec<OsString>> {
        self.arguments
            .lines()
            .map(|line| self.argument(line, tab))
            .collect()
    }

    // Substitutions happen inside already separated arguments. Filenames are
    // OsStrings all the way to the process, never interpreted by a shell.
    pub(super) fn command(&self, tab: &Tab) -> io::Result<Command> {
        self.validate()?;
        let mut command = Command::new(&self.executable);
        command
            .args(self.expand(tab)?)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Some(dir) = &self.directory {
            command.current_dir(dir);
        }
        Ok(command)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::addressing::Base;
    use hexaforge_core::Document;
    use std::{fs, path::PathBuf};

    fn sample() -> Program {
        Program {
            name: "Essai".into(),
            executable: std::env::current_exe().unwrap(),
            arguments: "--file=%f\n%c\n%s\n%z\n100%%\n\nligne avec espaces".into(),
            ..Default::default()
        }
    }

    #[test]
    fn placeholders_are_substituted_once_and_never_resplit() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("été %c $a & b.bin");
        fs::write(&file, [0; 128])?;
        let mut tab = Tab {
            doc: Document::open(&file)?,
            base: Base(0x1000),
            ..Default::default()
        };
        tab.cursor.select(9..26);
        let mut program = sample();
        let args = program.expand(&tab)?;
        let mut path = OsString::from("--file=");
        path.push(tab.doc.path().unwrap());
        assert_eq!(args[0], path);
        assert_eq!(args[1], tab.cursor.pos.to_string().as_str());
        assert_eq!(args[2..], ["9", "17", "100%", "", "ligne avec espaces"]);
        program.hex = true;
        program.displayed = true;
        let args = program.expand(&tab)?;
        assert_eq!(args[2..4], ["0x1009", "0x11"]);
        let cmd = program.command(&tab)?;
        assert_eq!(cmd.get_args().collect::<Vec<_>>(), args);
        Ok(())
    }

    #[test]
    fn missing_file_and_selection_have_unambiguous_values() -> io::Result<()> {
        let tab = Tab::default();
        let mut p = sample();
        assert_eq!(p.expand(&tab)?[..4], ["--file=", "0", "", "0"]);
        for v in ["%", "%S", "%?", "%é"] {
            p.arguments = v.to_owned();
            assert!(p.expand(&tab).is_err());
        }
        p.arguments = String::new();
        assert!(p.expand(&tab)?.is_empty());
        p.executable = PathBuf::from("relatif");
        assert!(p.command(&tab).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn process_observes_working_directory_and_non_utf8_paths() -> io::Result<()> {
        use std::os::unix::ffi::{OsStrExt, OsStringExt};
        let root = tempfile::tempdir()?;
        let name = OsString::from_vec(b"fic hier %f \xff".to_vec());
        let path = root.path().join(name);
        fs::write(&path, b"abcd")?;
        let tab = Tab {
            doc: Document::open(&path)?,
            ..Default::default()
        };
        let mut p = Program {
            name: "Affichage".into(),
            executable: "/usr/bin/printf".into(),
            arguments: "%%s\n%f".into(),
            directory: Some(root.path().to_owned()),
            ..Default::default()
        };
        let out = p.command(&tab)?.stdout(Stdio::piped()).output()?;
        assert!(out.status.success());
        assert_eq!(out.stdout, tab.doc.path().unwrap().as_os_str().as_bytes());
        p.executable = "/bin/pwd".into();
        p.arguments.clear();
        let out = p.command(&tab)?.stdout(Stdio::piped()).output()?;
        assert!(out.status.success());
        assert_eq!(
            out.stdout.strip_suffix(b"\n").unwrap(),
            root.path().canonicalize()?.as_os_str().as_bytes()
        );
        Ok(())
    }
}
