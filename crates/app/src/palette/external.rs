//! User-entered, one-shot launches. Nothing from the active document, a
//! project, the clipboard or an autocomplete result is substituted here.
use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{programs::Programs, services::Settings};
use std::{io, path::PathBuf};
use url::Url;

pub(super) fn prefix(text: &str) -> Option<(Mode, usize)> {
    match text.as_bytes().first()? {
        b'=' => Some((Mode::Calculate, 1)),
        b'@' => Some((Mode::Tabs, 1)),
        b'>' => Some((Mode::Jump, 1)),
        b'$' => Some((Mode::System, 1)),
        b'/' if text == "/web" || text.starts_with("/web ") => Some((Mode::Web, 4)),
        _ if text.starts_with("https://") || text.starts_with("http://") => Some((Mode::Web, 0)),
        _ => None,
    }
}

use crate::programs::command::{executable, hidden, resolve, words};
fn address(raw: &str) -> io::Result<Url> {
    let bad = || {
        io::Error::other(tr(
            "Adresse HTTP ou HTTPS complète attendue, sans identifiant ni espace.",
        ))
    };
    let text = raw.trim_matches(' ');
    let (scheme, rest) = text.split_once("://").ok_or_else(bad)?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if text.len() > 4096
        || !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https")
        || host.is_empty()
        || host.contains(['@', '%'])
        || text.contains('\\')
        || text.chars().any(|c| hidden(c) || c.is_whitespace())
    {
        return Err(bad());
    }
    let url = Url::parse(text).map_err(|_| bad())?;
    if url.host().is_none()
        || url.port() == Some(0)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(bad());
    }
    Ok(url)
}

#[derive(Debug)]
pub(super) enum Launch {
    Web(Url),
    Program {
        path: PathBuf,
        arguments: Vec<String>,
        resolved: PathBuf,
    },
}

impl Launch {
    fn prepare(mode: Mode, text: &str, settings: &Settings) -> io::Result<Self> {
        match mode {
            Mode::Web if *settings == Settings::Offline => Err(io::Error::other(tr("Hors ligne"))),
            Mode::Web => Ok(Self::Web(address(text)?)),
            Mode::System => {
                let mut arguments = words(text)?.into_iter();
                let path = resolve(&arguments.next().unwrap())?;
                let resolved = path.canonicalize()?;
                Ok(Self::Program {
                    path,
                    arguments: arguments.collect(),
                    resolved,
                })
            }
            _ => Err(io::Error::other(tr("Mode de palette incorrect"))),
        }
    }

    pub(super) fn launch(self, settings: &Settings, programs: &mut Programs) -> io::Result<String> {
        match self {
            Self::Web(url) => {
                if *settings == Settings::Offline {
                    return Err(io::Error::other(tr("Hors ligne")));
                }
                programs.browse(url)
            }
            Self::Program {
                path,
                arguments,
                resolved,
            } => {
                if !executable(&path) || path.canonicalize()? != resolved {
                    return Err(io::Error::other(tr(
                        "L’exécutable a changé. Vérifiez à nouveau la commande.",
                    )));
                }
                programs.once(path, &arguments)
            }
        }
    }

    fn preview(&self, ui: &mut Ui) -> &'static str {
        match self {
            Self::Web(url) => {
                ui.label(small(tr("ADRESSE TRANSMISE AU NAVIGATEUR")));
                ui.add(Label::new(mono(url.as_str(), colors().accent)).wrap());
                if url.scheme() == "http" {
                    ui.colored_label(colors().warning, tr("Connexion HTTP non chiffrée"));
                }
                ui.label(small(tr(
                    "Le navigateur utilisera ses propres réglages réseau.",
                )));
                tr("Ouvrir dans le navigateur")
            }
            Self::Program {
                path, arguments, ..
            } => {
                ui.label(small(tr("EXÉCUTABLE")));
                ui.add(Label::new(mono(path.display().to_string(), colors().accent)).wrap());
                ui.label(small(format!("{} · {}", tr("ARGUMENTS"), arguments.len())));
                ScrollArea::vertical()
                    .id_salt("launch-argv")
                    .max_height(136.)
                    .show(ui, |ui| {
                        for (i, argument) in arguments.iter().enumerate() {
                            ui.add(
                                Label::new(mono(
                                    say!("{}  «{argument}»" => "{}  “{argument}”", i + 1),
                                    colors().text,
                                ))
                                .wrap(),
                            );
                        }
                    });
                ui.label(small(tr(
                    "Ce programme s’exécute avec vos droits. Vérifiez son chemin et ses arguments.",
                )));
                tr("Lancer le programme")
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Review {
    prepared: Option<Launch>,
    error: String,
}

impl Review {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        mode: Mode,
        text: &str,
        enter: bool,
        settings: &Settings,
    ) -> Option<Launch> {
        if mode == Mode::Web && *settings == Settings::Offline {
            self.prepared = None;
            ui.colored_label(colors().warning, tr("Hors ligne"));
            ui.label(tr(
                "Activez les services en ligne pour ouvrir une adresse dans le navigateur.",
            ));
            return None;
        }
        if let Some(prepared) = &self.prepared {
            let confirm = prepared.preview(ui);
            ui.separator();
            let launch = ui
                .horizontal(|ui| {
                    if ui.button(tr("Annuler")).clicked() {
                        ui.close();
                    }
                    ui.button(confirm).clicked()
                })
                .inner;
            return if launch { self.prepared.take() } else { None };
        }
        ui.label(tr(if mode == Mode::Web {
            "Saisissez une adresse HTTP ou HTTPS. Entrée affiche l’adresse à confirmer."
        } else {
            "Entourez les arguments contenant des espaces de guillemets. Entrée affiche la commande à confirmer. Aucune expansion par un shell."
        }));
        let ready = !text.trim().is_empty();
        if ui.add_enabled(ready, Button::new(tr("Vérifier"))).clicked() || (ready && enter) {
            match Launch::prepare(mode, text, settings) {
                Ok(plan) => self.prepared = Some(plan),
                Err(e) => self.error = e.to_string(),
            }
            ui.ctx().request_repaint();
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_select_the_expected_mode_without_rewriting_urls_or_other_queries() {
        for (text, mode, rest) in [
            (
                "/web https://example.org",
                Mode::Web,
                " https://example.org",
            ),
            ("https://example.org", Mode::Web, "https://example.org"),
            ("$essai", Mode::System, "essai"),
            ("@onglet", Mode::Tabs, "onglet"),
            (">0x10", Mode::Jump, "0x10"),
            ("=8/2", Mode::Calculate, "8/2"),
        ] {
            let (kind, skip) = prefix(text).unwrap();
            assert!(kind == mode);
            assert_eq!(&text[skip..], rest);
        }
        assert!(prefix("/webinaire").is_none());
        assert!(prefix("").is_none());
    }

    #[test]
    fn comparison_uses_the_same_canonical_address_sent_to_the_browser() {
        assert_eq!(
            address(" https://CAFÉ.example:443/a/../été?lang=fr#titre ")
                .unwrap()
                .as_str(),
            "https://xn--caf-dma.example/%C3%A9t%C3%A9?lang=fr#titre"
        );
        assert_eq!(address("http://[::1]:8080/").unwrap().port(), Some(8080));
        for text in [
            "https:/abc",
            "file:///etc",
            "javascript:void(0)",
            "http:///a",
            "https://",
            "https://name@site/",
            "https://@site/",
            "https://a%40b/",
            "https://a:0/",
            "http://host:99999",
            "https://example.invalid\\@x",
            "https://example.invalid/a b",
            "https://a/\n",
            "https://a/\u{202e}b",
        ] {
            assert!(address(text).is_err(), "{text:?}");
        }
        let url = "https://example.invalid/";
        assert!(Launch::prepare(Mode::Web, url, &Settings::Offline).is_err());
        let plan = Launch::prepare(Mode::Web, url, &Settings::Direct).unwrap();
        assert!(
            plan.launch(&Settings::Offline, &mut Programs::default())
                .is_err()
        );
    }

    #[test]
    fn arguments_are_literal_and_windows_paths_keep_their_backslashes() {
        let args =
            words(r#""C:\Édition libre\outil.exe" 'un mot' "" -o="été 12" %f $HOME & > "#).unwrap();
        assert_eq!(
            args,
            [
                r"C:\Édition libre\outil.exe",
                "un mot",
                "",
                "-o=été 12",
                "%f",
                "$HOME",
                "&",
                ">"
            ]
        );
        for bad in [
            "",
            "'' x",
            "outil\n",
            "outil 'test",
            "\"a",
            "a\0b",
            "abc\u{2066}test",
        ] {
            assert!(words(bad).is_err());
        }
        assert!(words(&"appel ".repeat(258)).is_err());
        assert!(words(&"a".repeat(32769)).is_err());
        assert!(resolve("../programme").is_err());
        assert!(resolve("./programme").is_err());
    }

    #[test]
    fn editing_or_switching_tabs_clears_the_review() {
        let mut p = Palette::default();
        p.switch(Mode::System);
        let exe = std::env::current_exe().unwrap();
        let text = format!("\"{}\" \"station 42\" --lang=fr", exe.display());
        let make = || Launch::prepare(Mode::System, &text, &Settings::Offline).unwrap();
        let Launch::Program {
            path, arguments, ..
        } = make()
        else {
            panic!()
        };
        assert_eq!(path, exe);
        assert_eq!(arguments, ["station 42", "--lang=fr"]);
        p.review.prepared = Some(make());
        p.changed();
        assert!(p.review.prepared.is_none());
        p.review.prepared = Some(make());
        p.switch(Mode::Actions);
        assert!(p.review.prepared.is_none());
    }

    #[cfg(unix)]
    #[test]
    fn replacing_a_symlink_after_the_preview_cancels_the_launch() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("commande locale");
        std::os::unix::fs::symlink("/bin/true", &path)?;
        let plan = Launch::prepare(
            Mode::System,
            &format!("'{}'", path.display()),
            &Settings::Direct,
        )?;
        let next = temp.path().join("autre");
        std::os::unix::fs::symlink("/bin/false", &next)?;
        std::fs::rename(next, path)?;
        assert!(
            plan.launch(&Settings::Direct, &mut Programs::default())
                .is_err()
        );
        Ok(())
    }
}
