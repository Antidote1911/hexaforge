use super::{App, Language, Tab};
use crate::interface::tr;
use hexaforge_models::language::{Language as Model, MAX_SOURCE};
use serde::{Deserialize, Serialize};
use std::{
    ffi::{OsStr, OsString},
    io,
    path::PathBuf,
};

pub(super) fn language(arg: &OsStr) -> io::Result<Language> {
    let code = arg.to_string_lossy().to_ascii_lowercase().replace('_', "-");
    match code.as_str() {
        "fr" | "fr-fr" => Ok(Language::Fr),
        "en" | "en-us" | "en-gb" => Ok(Language::En),
        _ => Err(io::Error::other(tr("Langue attendue — fr ou en"))),
    }
}

pub(super) fn scaling(arg: &OsStr) -> io::Result<f32> {
    let code = arg.to_string_lossy().replace(',', ".");
    let (value, divisor) = code
        .strip_suffix('%')
        .map_or((code.as_str(), 1.), |s| (s, 100.));
    value
        .parse::<f32>()
        .ok()
        .map(|n| n / divisor)
        .filter(|n| (0.75..=2.).contains(n))
        .ok_or_else(|| io::Error::other(tr("Échelle attendue de 0.75 à 2 ou de 75% à 200%")))
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Pattern {
    File(#[cfg_attr(unix, serde(with = "super::instance::path"))] PathBuf),
    Text(String),
}

impl Pattern {
    pub(super) fn parse(option: &str, value: OsString) -> io::Result<Self> {
        if option != "--pattern-text" {
            let path = std::env::current_dir()?.join(&value);
            let file =
                option == "--pattern-file" || Model::from_path(&path).is_some() || path.exists();
            if file {
                Self::validate(&path)?;
                return Ok(Self::File(path));
            }
        }
        let code = value
            .into_string()
            .map_err(|_| io::Error::other(tr("Modèle UTF-8 attendu")))?;
        if code.trim().is_empty() || code.len() > MAX_SOURCE {
            return Err(io::Error::other(tr(
                "Texte du modèle vide ou supérieur à 1 Mio",
            )));
        }
        Ok(Self::Text(code))
    }

    fn validate(path: &std::path::Path) -> io::Result<()> {
        let metadata = path
            .metadata()
            .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", path.display())))?;
        if !metadata.is_file() || metadata.len() > MAX_SOURCE as u64 {
            return Err(io::Error::other(tr(
                "Un fichier de modèle de 1 Mio maximum est attendu",
            )));
        }
        Ok(())
    }
}

impl App {
    pub(super) fn launch_pattern(&mut self, pattern: Pattern) -> io::Result<()> {
        let current = &self.tabs[self.active];
        let target = (!self.placeholder() && current.language.is_none()).then_some(current.id);
        match pattern {
            Pattern::File(path) => {
                Pattern::validate(&path)?;
                let canonical = path.canonicalize()?;
                if let Some(i) = self
                    .tabs
                    .iter()
                    .position(|t| t.doc.path() == Some(&canonical))
                {
                    self.active = i;
                    self.home.hide();
                } else if !self.open_with(path, self.files.options().opening) {
                    return Ok(());
                }
            }
            Pattern::Text(code) => {
                self.serial += 1;
                let mut tab = Tab {
                    untitled: self.serial,
                    language: Some(Model::Pattern),
                    alias: crate::interface::say!("Modele-{}.hexpat" => "Template-{}.hexpat", self.serial),
                    ..Default::default()
                };
                tab.doc
                    .replace(0..0, code.into_bytes(), tr("Modèle du terminal"))?;
                self.add_tab(tab);
            }
        }
        let tab = &mut self.tabs[self.active];
        let model = *tab.language.get_or_insert(Model::Pattern);
        if !tab.text.visible {
            tab.toggle_text()?;
        }
        tab.text.model_syntax(model);
        self.bind_model(
            target.filter(|id| *id != self.tabs[self.active].id),
            self.active,
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Request, parse};
    use eframe::egui::Context;
    use std::collections::VecDeque;

    #[test]
    fn valid_scale_language_and_conflicts_are_checked_before_startup() -> io::Result<()> {
        for (input, value) in [("0.75", 0.75), ("125%", 1.25), ("1,5", 1.5), ("2", 2.)] {
            assert_eq!(scaling(OsStr::new(input))?, value);
        }
        let opts = parse(
            [
                "--language",
                "en_US",
                "--scaling",
                "150%",
                "--file-info",
                "mesures",
            ]
            .map(OsString::from),
        )?
        .unwrap();
        assert_eq!(opts.language, Some(Language::En));
        assert_eq!(opts.scaling, Some(1.5));
        assert!(opts.info.unwrap().ends_with("mesures"));
        for args in [
            &["--language", "xyz"][..],
            &["--scaling", "0.74"],
            &["--scaling", "NaN"],
            &["--scaling", "201%"],
            &["--single-instance", "--language", "fr"],
            &["--records", "--new"],
            &["--new", "--file-info", "one"],
            &["--file-info", "one", "--file-info", "two"],
            &["--pattern", "absent.hexpat"],
            &["--pattern-text", " "],
        ] {
            assert!(parse(args.iter().map(OsString::from)).is_err(), "{args:?}");
        }
        Ok(())
    }

    #[test]
    fn explicit_blanks_survive_and_model_text_is_never_run_on_load() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let source = "u8 valeur @ 0;";
        let args = [
            "--base",
            "0x4000",
            "--new",
            "--reset",
            "--new",
            "--pattern",
            source,
        ];
        let pending = parse(args.map(OsString::from))?.unwrap().requests;
        let encoded = serde_json::to_vec(&pending)?;
        app.startup.pending = serde_json::from_slice::<VecDeque<Request>>(&encoded)?;
        app.dispatch(&ctx);
        assert!(app.message.is_empty(), "{}", app.message);
        assert_eq!(app.tabs.len(), 3);
        assert_eq!(app.tabs[0].base.display(0), 0x4000);
        assert_eq!(app.tabs[1].base.display(0), 0);
        let model = &app.tabs[app.active];
        assert_eq!(model.language, Some(Model::Pattern));
        assert!(model.doc.dirty() && model.text.visible);
        assert_eq!(model.doc.snapshot().preview(0, 100)?, source.as_bytes());
        assert_eq!(app.models.link(), Some((model.id, app.tabs[1].id)));
        assert!(app.tabs[1].structure.origin.is_none());
        Ok(())
    }

    #[test]
    fn model_file_reuses_an_open_source_with_unsaved_changes() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let root = tempfile::tempdir()?;
        let path = root.path().join("essai été.bt");
        std::fs::write(&path, "uint valeur;")?;
        let value = path.clone().into_os_string();
        let pattern = Pattern::parse("--pattern", value.clone())?;
        assert!(matches!(
            Pattern::parse("--pattern-text", value)?,
            Pattern::Text(_)
        ));
        app.launch_pattern(pattern.clone())?;
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].language, Some(Model::Template));
        assert!(app.tabs[0].text.visible && !app.tabs[0].doc.dirty());
        app.tabs[0].doc.replace(0..0, b"// ".to_vec(), "Test")?;
        app.new_tab();
        app.launch_pattern(pattern)?;
        assert_eq!(app.active, 0);
        assert_eq!(app.tabs.len(), 2);
        assert_eq!(app.tabs[0].doc.snapshot().preview(0, 3)?, b"// ");
        assert_eq!(std::fs::read(path)?, b"uint valeur;");
        Ok(())
    }
}
