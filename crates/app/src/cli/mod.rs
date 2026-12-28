use crate::interface::say;
use crate::interface::tr;
use crate::{App, Tab, addressing::Base, interface::Language};
use eframe::egui::Context;
#[cfg(unix)]
use eframe::egui::ViewportCommand;
use hexaforge_editor::number;
use serde::{Deserialize, Serialize};
#[cfg(unix)]
use std::time::Duration;
use std::{collections::VecDeque, ffi::OsString, io, path::PathBuf};
mod batch;
mod diagnostics;
mod explorer;
mod imports;
pub(crate) use imports::Imported;
#[cfg(unix)]
mod instance;
mod launch;
mod maintenance;
mod mcp;
pub(crate) mod pl;
mod positions;
mod tools;
mod ui_test;
#[cfg(unix)]
use instance::Channel;
use launch::Pattern;

const HELP: &str = "HexaForge — éditeur hexadécimal

Usage   hexaforge [options] [fichier …]

  -h, --help                  Afficher cette aide et quitter
  -V, --version               Afficher la version
      --version-long          Version, cible, interfaces et dernière révision documentée
      --log-level NIVEAU      Journal de la fenêtre · debug, info, warning, error
      --safe-mode             Réglages temporaires et exécution automatique désactivée
      --no-warnings           Masquer les avis de démarrage et #warning informatifs
      --no-ui COMMANDE        Exiger une commande sans fenêtre ou --file-info FICHIER
      --reset-layout          Archiver la disposition et quitter
      --reset-settings        Archiver les préférences et quitter (avec --portable si besoin)
      --reset-all             Archiver tout le profil et quitter (avec --portable si besoin)
      --new                   Créer un document vide
      --language fr|en        Choisir la langue de cette fenêtre
      --scaling FACTEUR       Choisir l’échelle de 0.75 à 2 (ou 75% à 200%)
      --pattern SOURCE        Ouvrir un modèle local ou son texte sans l’exécuter
      --pattern-file CHEMIN   Exiger un fichier de modèle existant
      --pattern-text CODE     Traiter le texte littéralement
      --save-editor file MODÈLE  Éditer une sauvegarde avec un modèle local
      --save-editor gist ID      Examiner un modèle de Gist public avant utilisation
      --save-file FICHIER        Préchoisir la sauvegarde pour --save-editor
      --file-info FICHIER     Consulter un seul fichier en plein écran (Échap pour quitter)
  -o, --offset N              Position physique du curseur, depuis zéro
      --text, --hex           Afficher la vue texte ou la grille hexadécimale
      --line N[:C]            Vue texte, ligne et colonne depuis 1
  -l, --length N              Sélectionner N octets depuis cette position
      --base N                Adresse affichée du premier octet
  -r, --read-only             Ouvrir en lecture seule
      --read-only-all         Lecture seule pour tous les fichiers de cette commande
      --project CHEMIN        Ouvrir un projet ou un espace de travail
      --process PID|NOM|FICHIER  Publication Linux ou capture de test .hfproc
      --drive ID              Lire un support répertorié par nom, chemin, UUID= ou LABEL=
      --import FORMAT FICHIER Importer auto, records, hex, decimal, binary, utf8,
                              base64, uu, c ou java dans un nouvel onglet
      --records               Décoder le fichier suivant en Intel HEX ou S-Record
      --reset                 Rétablir les paramètres des prochaines ouvertures
      --single-instance       Réutiliser la fenêtre de ce mode sous Unix
      --new-instance          Toujours ouvrir une nouvelle fenêtre
      --portable              Placer le profil à côté de l’exécutable
      --wayland               Utiliser Wayland pour les fenêtres (Linux)
      --x11                   Utiliser X11 pour les fenêtres (Linux)
      --                      Fin des options, même pour les noms commençant par -

Commandes sans interface, à utiliser en première position
  --batch ÉTAPES              Exécuter un traitement par lots (voir --batch --help)
  --pl run|format|info|docs    Exécuter ou décrire un modèle (voir --pl --help)
  --inspect-native SOURCE     Décrire les prototypes #link de .bt ou .1sc sans exécution
  --context-menu ACTION       Menu de l’Explorateur Windows · status, install ou remove
  --mcp OPTIONS               Sept outils MCP sur les flux standard (voir --mcp --help)
  --list-extensions DOSSIER    Lister les grammaires Tree-sitter reconnues sans les charger
  --validate-extension DIR CLÉ Tester une grammaire native de confiance dans un processus enfant
  --ui-test                    Vérifier la grille et les fenêtres egui sans écran
  --calc EXPRESSION            Évaluer une expression entière
  --hexdump FICHIER DÉBUT N    Afficher N octets depuis la position physique
  --identify FICHIER           Afficher description et type MIME
  --magic mime|desc FICHIER    Afficher un seul champ d’identification
  --demangle SYMBOLE           Décoder un nom C++ Itanium, MSVC, Rust ou D
  --hash-list                  Lister les calculs sans clé
  --hash ALGORITHME FICHIER    Calculer une empreinte sur le fichier entier
  --encode hex|base64 TEXTE    Encoder un argument ou l’entrée standard (-)
  --decode hex|base64 TEXTE    Écrire les octets décodés sur la sortie standard

Les nombres acceptent 0x, 0b, 0o et 0d. Les paramètres restent actifs pour les
fichiers suivants, sauf --records. Une longueur nulle positionne le curseur.

Exemples
  hexaforge --offset 0x40 --length 16 donnees.bin
  hexaforge --line 3:8 --length 7 capteurs.cpp
  hexaforge -r image.bin --reset --base 0x400000 module.bin
  hexaforge --single-instance --records mesures.hex";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Location {
    offset: Option<u64>,
    line: Option<(u64, u64)>,
    text: Option<bool>,
    length: Option<u64>,
    base: Option<u64>,
    read_only: bool,
}
impl Location {
    pub fn apply(self, t: &mut Tab) -> io::Result<()> {
        if self.read_only {
            t.doc.set_locked(true);
            t.cursor.insert = false;
            t.cursor.cancel_partial();
        }
        if let Some(base) = self.base {
            t.base = Base(base);
        }
        t.launch_view(self.text, self.line, self.length.unwrap_or_default())?;
        if self.line.is_some() {
            return Ok(());
        }
        if self.offset.is_none() && self.length.is_none() {
            return Ok(());
        }
        let start = self
            .offset
            .unwrap_or_else(|| t.mapping.as_ref().map_or(0, |m| m.regions[0].start));
        let end = start
            .checked_add(self.length.unwrap_or(0))
            .filter(|&p| p <= t.doc.len())
            .ok_or_else(|| {
                io::Error::other(say!("Position ou sélection hors de « {} »" => "Position or selection outside “{}”", t.title()))
            })?;
        t.cursor.select(start..end);
        t.reason = Some(tr("Ligne de commande"));
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Process {
    Pid(u32),
    Name(String),
    Capture(#[cfg_attr(unix, serde(with = "instance::path"))] PathBuf),
}

impl Process {
    pub(crate) fn parse(value: OsString) -> io::Result<Self> {
        if let Some(pid) = value
            .to_str()
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&p| p > 0 && p <= i32::MAX as u32)
        {
            return Ok(Self::Pid(pid));
        }
        let path = PathBuf::from(value);
        if path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("hfproc"))
        {
            return Ok(Self::Capture(std::env::current_dir()?.join(path)));
        }
        if let Some(name) = path.to_str().filter(|s| Self::valid_name(s)) {
            return Ok(Self::Name(name.to_owned()));
        }
        Err(io::Error::other(tr(
            "--process attend un PID positif, un nom publié ou une capture .hfproc",
        )))
    }

    pub(crate) fn valid_name(name: &str) -> bool {
        name.len() <= 128
            && !name.starts_with(['-', '.', ' '])
            && !name.ends_with(' ')
            && name.chars().any(char::is_alphabetic)
            && name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum Request {
    Process {
        process: Process,
        location: Location,
    },
    Drive {
        drive: String,
        location: Location,
    },
    Decode {
        #[cfg_attr(unix, serde(with = "instance::path"))]
        source: PathBuf,
        format: crate::transfer::format::Format,
        location: Location,
    },
    Project {
        #[cfg_attr(unix, serde(with = "instance::path"))]
        project: PathBuf,
    },
    File {
        #[cfg_attr(unix, serde(with = "instance::path"))]
        path: PathBuf,
        records: bool,
        location: Location,
    },
    Blank {
        new: Location,
    },
    Model {
        pattern: Pattern,
    },
}
#[derive(Default)]
struct Args {
    save_editor: Option<crate::save_editor::Source>,
    save_file: Option<PathBuf>,
    requests: VecDeque<Request>,
    language: Option<Language>,
    scaling: Option<f32>,
    info: Option<PathBuf>,
    log_level: Option<crate::Severity>,
    single: bool,
    portable: bool,
    safe: bool,
    quiet: bool,
    #[cfg(target_os = "linux")]
    display: Option<Display>,
}
#[cfg(target_os = "linux")]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Display {
    Wayland,
    X11,
}
fn parse(input: impl IntoIterator<Item = OsString>) -> io::Result<Option<Args>> {
    let mut args = Args::default();
    let mut location = Location::default();
    let mut records = false;
    let mut read_only_all = false;
    let mut positional = false;
    let mut iter = input.into_iter();
    let mut needs_file = false;
    while let Some(arg) = iter.next() {
        let text = arg.to_str().unwrap_or("");
        let mut next = || {
            iter.next().ok_or_else(|| {
                io::Error::other(
                    say!("Valeur attendue après {text}" => "Expected a value after {text}"),
                )
            })
        };
        let mut value = || {
            let v = next()?;
            needs_file = true;
            number(&v.to_string_lossy()).map_err(|e| io::Error::other(format!("{text} — {e}")))
        };
        match if positional { "" } else { text } {
            "-h" | "--help" => {
                println!("{}", tr(HELP));
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("HexaForge {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--" => positional = true,
            "--single-instance" => args.single = true,
            "--new-instance" => args.single = false,
            "--log-level" => args.log_level = Some(diagnostics::level(&next()?)?),
            "--portable" => args.portable = true,
            "--safe-mode" => args.safe = true,
            "--no-warnings" => args.quiet = true,
            "--project" => args.project(next()?)?,
            s if s == "--process" || s.starts_with("-process:") => {
                if records {
                    return Err(io::Error::other(tr("Choisissez --records ou --process")));
                }
                let value = match s.strip_prefix("-process:") {
                    Some(p) => p.into(),
                    None => next()?,
                };
                let process = Process::parse(value)?;
                args.requests
                    .push_back(Request::Process { process, location });
                needs_file = false;
            }
            "--drive" => {
                args.drive(tools::text(&next()?)?, location, records)?;
                needs_file = false;
            }
            s if s.starts_with("-drive:") => {
                args.drive(&s[7..], location, records)?;
                needs_file = false;
            }
            s if s.starts_with("-project:") => args.project(s[9..].into())?,
            "--import" => {
                if records {
                    return Err(io::Error::other(tr("Choisissez --records ou --import")));
                }
                let format = next()?;
                args.import(tools::text(&format)?, next()?, location)?;
                needs_file = false;
            }
            s if s.starts_with("-import:") => {
                if records {
                    return Err(io::Error::other(tr("Choisissez --records ou -import:")));
                }
                args.import("auto", s[8..].into(), location)?;
                needs_file = false;
            }
            "--read-only-all" | "-readonlyall" => read_only_all = true,
            "--text" | "--hex" => {
                needs_file = true;
                location.text = Some(text == "--text");
                if text == "--hex" {
                    location.line = None;
                }
            }
            "--line" => {
                location.at_line(tools::text(&next()?)?)?;
                needs_file = true;
            }
            "--new" => {
                if records {
                    return Err(io::Error::other(tr("--records exige un fichier")));
                }
                args.requests.push_back(Request::Blank { new: location });
                needs_file = false;
            }
            "--language" => args.language = Some(launch::language(&next()?)?),
            "--scaling" => args.scaling = Some(launch::scaling(&next()?)?),
            "--pattern" | "--pattern-file" | "--pattern-text" => {
                args.requests.push_back(Request::Model {
                    pattern: Pattern::parse(text, next()?)?,
                });
            }
            "--save-editor" if args.save_editor.is_none() => {
                use crate::save_editor::Source;
                let source = next()?;
                args.save_editor = Some(if source == "gist" {
                    Source::gist(tools::text(&next()?)?)?
                } else {
                    let path = if source == "file" { next()? } else { source };
                    Source::File(std::env::current_dir()?.join(path))
                });
            }
            "--save-file" if args.save_file.is_none() => {
                args.save_file = Some(std::env::current_dir()?.join(next()?));
            }
            "--file-info" => {
                if args.info.is_some() {
                    return Err(io::Error::other(tr("--file-info accepte un seul fichier")));
                }
                args.info = Some(std::env::current_dir()?.join(next()?));
            }
            #[cfg(target_os = "linux")]
            "--wayland" | "--x11" => {
                let display = if text == "--wayland" {
                    Display::Wayland
                } else {
                    Display::X11
                };
                if args.display.is_some_and(|existing| existing != display) {
                    return Err(io::Error::other(tr(
                        "Choisissez une seule option entre --wayland et --x11",
                    )));
                }
                args.display = Some(display);
            }
            "--reset" => {
                location = Location::default();
                needs_file = false;
                records = false;
            }
            "--records" => {
                records = true;
                needs_file = true;
            }
            "-r" | "--read-only" => {
                location.read_only = true;
                needs_file = true;
            }
            "-o" | "--offset" => location.at_offset(value()?),
            "-l" | "--length" => location.length = Some(value()?),
            "--base" => location.base = Some(value()?),
            s if positions::postfix(s) => args.postfix(s)?,
            s if s.starts_with('-') && s != "-" => {
                return Err(io::Error::other(
                    say!("Option inconnue « {s} »" => "Unknown option “{s}”"),
                ));
            }
            _ => {
                let path = std::env::current_dir()?.join(arg);
                args.requests.push_back(Request::File {
                    path,
                    location,
                    records,
                });
                records = false;
                needs_file = false;
            }
        }
    }
    if read_only_all {
        args.lock_all()?;
    }
    if needs_file {
        return Err(io::Error::other(tr(
            "Fichier attendu après les options d’ouverture",
        )));
    }
    if args.save_file.is_some() && args.save_editor.is_none() {
        return Err(io::Error::other(tr("--save-file nécessite --save-editor")));
    }
    if args.save_editor.is_some()
        && (args.single
            || args.info.is_some()
            || !args.requests.is_empty()
            || args.safe
            || args.quiet
            || args.log_level.is_some())
    {
        return Err(io::Error::other(tr(
            "--save-editor ouvre une fenêtre dédiée · utilisez --save-file pour les données",
        )));
    }
    if (args.safe || args.quiet) && (args.single || args.info.is_some()) {
        return Err(io::Error::other(tr(
            "--safe-mode et --no-warnings requièrent une nouvelle fenêtre d’édition",
        )));
    }
    if args.log_level.is_some() && (args.single || args.info.is_some()) {
        return Err(io::Error::other(tr(
            "--log-level requiert une nouvelle fenêtre d’édition",
        )));
    }
    if args.single && (args.language.is_some() || args.scaling.is_some() || args.info.is_some()) {
        return Err(io::Error::other(tr(
            "Utilisez --new-instance avec --language, --scaling ou --file-info",
        )));
    }
    if args.info.is_some() && !args.requests.is_empty() {
        return Err(io::Error::other(tr(
            "--file-info ouvre un seul fichier sans onglet supplémentaire",
        )));
    }
    Ok(Some(args))
}
#[derive(Default)]
pub struct Startup {
    pub save_editor: Option<crate::save_editor::Launch>,
    pending: VecDeque<Request>,
    pub language: Option<Language>,
    pub log_level: Option<crate::Severity>,
    pub safe_profile: Option<tempfile::TempDir>,
    pub quiet: bool,
    pub scaling: Option<f32>,
    pub info: Option<(PathBuf, hexaforge_core::Snapshot)>,
    #[cfg(target_os = "linux")]
    display: Option<Display>,
    #[cfg(unix)]
    channel: Option<Channel>,
    pub importing: Option<Location>,
}
impl Startup {
    #[cfg(target_os = "linux")]
    pub fn display_hook(&self) -> Option<eframe::EventLoopBuilderHook> {
        use winit::platform::{wayland::EventLoopBuilderExtWayland, x11::EventLoopBuilderExtX11};
        let display = self.display?;
        Some(Box::new(move |builder| match display {
            Display::Wayland => {
                builder.with_wayland();
            }
            Display::X11 => {
                builder.with_x11();
            }
        }))
    }

    #[cfg(unix)]
    fn instance_dir(&self) -> &'static str {
        #[cfg(target_os = "linux")]
        match self.display {
            Some(Display::Wayland) => return "instance-wayland",
            Some(Display::X11) => return "instance-x11",
            None => {}
        }
        "instance"
    }

    pub fn has_files(&self) -> bool {
        !self.pending.is_empty()
    }
    pub fn enqueue_image(&mut self, path: PathBuf) {
        self.pending.push_back(Request::File {
            path,
            location: Location::default(),
            records: true,
        });
    }
}
/// Set for child processes, which share the language of the window that starts them.
pub(crate) const LANGUAGE: &str = "HEXAFORGE_LANGUAGE";

/// Language of the messages printed before a window opens: `--language`, else the saved one.
pub fn startup_language() -> Language {
    let mut args = std::env::args_os().skip(1);
    args.find(|arg| arg == "--language")
        .and_then(|_| args.next())
        .or_else(|| std::env::var_os(LANGUAGE))
        .and_then(|value| launch::language(&value).ok())
        .or_else(crate::views::Views::stored_language)
        .unwrap_or_default()
}
pub fn start() -> io::Result<Option<Startup>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if maintenance::dispatch(&args)? || tools::dispatch(&args)? {
        return Ok(None);
    }
    let Some(args) = parse(args)? else {
        return Ok(None);
    };
    if args.portable {
        crate::config::portable::enable()?;
    }
    let startup = Startup {
        save_editor: args.save_editor.map(|source| crate::save_editor::Launch {
            source,
            file: args.save_file,
        }),
        pending: args.requests,
        language: args.language,
        log_level: args.log_level,
        safe_profile: args
            .safe
            .then(crate::config::temporary_profile)
            .transpose()?,
        quiet: args.quiet,
        scaling: args.scaling,
        info: args
            .info
            .map(|path| {
                let source = hexaforge_core::Snapshot::open_read_only(&path)
                    .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", path.display())))?;
                Ok::<_, io::Error>((path, source))
            })
            .transpose()?,
        #[cfg(target_os = "linux")]
        display: args.display,
        ..Default::default()
    };
    #[cfg(unix)]
    let mut startup = startup;
    if args.single {
        #[cfg(unix)]
        {
            let Some(channel) = Channel::connect(startup.instance_dir(), &startup.pending)? else {
                return Ok(None);
            };
            startup.channel = Some(channel);
        }
        #[cfg(not(unix))]
        return Err(io::Error::other(tr(
            "Le mode instance unique nécessite un système Unix",
        )));
    }
    Ok(Some(startup))
}
impl App {
    pub fn dispatch(&mut self, ctx: &Context) {
        #[cfg(not(unix))]
        let _ = ctx;
        if self.profiles.editing()
            || self.spaces.editing()
            || self.models.editing_environment()
            || self.home.editing()
            || self.prompt.is_some()
            || self.closing.is_some()
            || self.quitting
            || self.batch.is_some()
            || self.palette.visible
            || self.transfer.editing()
            || self.keys.editing()
            || self.files.editing()
            || self.settings_manager.is_some()
            || self.toolbar.editing()
            || self.recovery.active()
        {
            return;
        }
        #[cfg(unix)]
        if let Some(channel) = &self.startup.channel {
            ctx.request_repaint_after(Duration::from_millis(180));
            match channel.receive() {
                Ok(Some(requests)) => {
                    self.startup.pending.extend(requests);
                    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(ViewportCommand::Focus);
                }
                Ok(None) => {}
                Err(e) => self.message = e.to_string(),
            }
        }
        while self.import.is_none()
            && !self.projects.busy()
            && let Some(request) = self.startup.pending.pop_front()
        {
            let (path, records, location) = match request {
                Request::Process { process, location } => {
                    self.startup.importing = Some(location);
                    self.import = Some(crate::process_map::open(process));
                    continue;
                }
                Request::Drive { drive, location } => {
                    self.startup.importing = Some(location);
                    self.import = Some(imports::drive(drive));
                    continue;
                }
                Request::Decode {
                    source,
                    format,
                    location,
                } => {
                    self.startup.importing = Some(location);
                    self.import = Some(imports::start(source, format));
                    continue;
                }
                Request::Project { project } => {
                    self.open(project);
                    continue;
                }
                Request::Blank { new } => {
                    if self.placeholder() {
                        self.home.hide();
                    } else {
                        self.new_tab();
                    }
                    let tab = &mut self.tabs[self.active];
                    tab.explicit_blank = true;
                    if let Err(e) = new.apply(tab) {
                        self.message = e.to_string();
                    }
                    continue;
                }
                Request::Model { pattern } => {
                    if let Err(e) = self.launch_pattern(pattern) {
                        self.message = e.to_string();
                    }
                    continue;
                }
                Request::File {
                    path,
                    records,
                    location,
                } => (path, records, location),
            };
            if !records
                && (crate::projects::is_project(&path) || crate::workspace::is_layout(&path))
            {
                self.open(path);
            } else if records || self.files.options().records.applies(&path) {
                self.startup.importing = Some(location);
                self.import_file(path);
            } else if self.open_with(path, self.files.options().opening)
                && let Err(e) = location.apply(&mut self.tabs[self.active])
            {
                self.message = e.to_string();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn verbosity_only_applies_to_the_new_editor_window() -> io::Result<()> {
        assert_eq!(
            arguments(&["--log-level", "warning"])?.log_level,
            Some(crate::Severity::Warning)
        );
        assert_eq!(
            arguments(&["--log-level", "error", "--new"])?.log_level,
            Some(crate::Severity::Error)
        );
        for xs in [
            &["--log-level", "low"][..],
            &["--log-level"],
            &["--log-level", "info", "--single-instance"],
            &["--file-info", "path", "--log-level", "debug"],
        ] {
            assert!(arguments(xs).is_err());
        }
        Ok(())
    }

    fn file_req(req: &Request) -> (&std::path::Path, bool, Location) {
        let Request::File {
            path,
            records,
            location,
        } = req
        else {
            panic!("Fichier attendu")
        };
        (path, *records, *location)
    }
    fn arguments(items: &[&str]) -> io::Result<Args> {
        parse(items.iter().map(OsString::from))?
            .ok_or_else(|| io::Error::other("Options attendues"))
    }
    #[test]
    fn portable_is_global_and_keeps_paths_relative_to_the_caller() -> io::Result<()> {
        let args = arguments(&["--portable", "--reset", "été.cpp"])?;
        assert!(args.portable);
        assert_eq!(
            file_req(&args.requests[0]).0,
            std::env::current_dir()?.join("été.cpp")
        );
        let file = arguments(&["--", "--portable"])?;
        assert!(!file.portable);
        assert!(file_req(&file.requests[0]).0.ends_with("--portable"));
        Ok(())
    }
    #[cfg(target_os = "linux")]
    #[test]
    fn explicit_display_is_global_and_keeps_instances_separate() -> io::Result<()> {
        let normal = Startup::default();
        assert!(normal.display_hook().is_none());
        let mut startup = Startup {
            display: arguments(&["--wayland", "--reset", "input"])?.display,
            ..Default::default()
        };
        assert!(startup.display_hook().is_some());
        assert_eq!(startup.instance_dir(), "instance-wayland");
        startup.display = arguments(&["--x11", "--x11"])?.display;
        assert_eq!(startup.instance_dir(), "instance-x11");
        assert!(arguments(&["--x11", "--wayland"]).is_err());
        let file = arguments(&["--", "--wayland"])?;
        assert_eq!(file.display, None);
        assert!(file_req(&file.requests[0]).0.ends_with("--wayland"));
        Ok(())
    }
    #[test]
    fn file_scopes_physical_offsets_and_positional_names() -> io::Result<()> {
        let args = arguments(&[
            "--single-instance",
            "--base",
            "400000h",
            "-o",
            "0b11",
            "-l",
            "4",
            "-r",
            "a.bin",
            "--records",
            "b.hex",
            "c.bin",
            "--reset",
            "--",
            "-d",
        ])?;
        assert!(args.single);
        let requests = args.requests;
        assert_eq!(requests.len(), 4);
        assert!(file_req(&requests[1]).1 && !file_req(&requests[2]).1);
        let mut tab = Tab::default();
        tab.doc.replace(0..0, vec![0; 64], "Test")?;
        file_req(&requests[0]).2.apply(&mut tab)?;
        assert_eq!(tab.cursor.selection(64), Some(3..7));
        assert_eq!(tab.base.display(3), 0x400003);
        assert!(tab.doc.locked());
        assert_eq!(file_req(&requests[3]).2, Location::default());
        assert!(file_req(&requests[3]).0.ends_with("-d"));
        assert!(arguments(&["--records"]).is_err());
        assert!(arguments(&["-l", "12xy", "test"]).is_err());
        assert!(arguments(&["--unknown"]).is_err());
        let bad = arguments(&["-o", "0xFFFFFFFFFFFFFFFF", "-l", "2", "input"])?;
        assert!(file_req(&bad.requests[0]).2.apply(&mut tab).is_err());
        assert_eq!(tab.cursor.selection(64), Some(3..7));
        Ok(())
    }
}
