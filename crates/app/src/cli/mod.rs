use crate::{App, Tab, addressing::Base};
use eframe::egui::{Context, ViewportCommand};
use hexaforge_editor::number;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, ffi::OsString, io, path::PathBuf, time::Duration};
#[cfg(unix)]
mod instance;
#[cfg(unix)]
use instance::Channel;

const HELP: &str = "HexaForge — éditeur hexadécimal

Usage   hexaforge [options] [fichier …]

  -h, --help                  Afficher cette aide et quitter
  -V, --version               Afficher la version
  -o, --offset N              Position physique du curseur, depuis zéro
  -l, --length N              Sélectionner N octets depuis cette position
      --base N                Adresse affichée du premier octet
  -r, --read-only             Ouvrir en lecture seule
      --records               Décoder le fichier suivant en Intel HEX ou S-Record
      --reset                 Rétablir les paramètres des prochaines ouvertures
      --single-instance       Réutiliser la fenêtre de ce mode sous Unix
      --new-instance          Toujours ouvrir une nouvelle fenêtre
      --                      Fin des options, même pour les noms commençant par -

Les nombres acceptent 0x, 0b, 0o et 0d. Les paramètres restent actifs pour les
fichiers suivants, sauf --records. Une longueur nulle positionne le curseur.

Exemples
  hexaforge --offset 0x40 --length 16 donnees.bin
  hexaforge -r image.bin --reset --base 0x400000 module.bin
  hexaforge --single-instance --records mesures.hex";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Location {
    offset: Option<u64>,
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
                io::Error::other(format!("Position ou sélection hors de « {} »", t.title()))
            })?;
        t.cursor.select(start..end);
        t.reason = Some("Ligne de commande");
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Request {
    #[cfg_attr(unix, serde(with = "instance::path"))]
    path: PathBuf,
    records: bool,
    location: Location,
}
#[derive(Default)]
struct Args {
    requests: VecDeque<Request>,
    single: bool,
}
fn parse(input: impl IntoIterator<Item = OsString>) -> io::Result<Option<Args>> {
    let mut args = Args::default();
    let mut location = Location::default();
    let mut records = false;
    let mut positional = false;
    let mut iter = input.into_iter();
    let mut needs_file = false;
    while let Some(arg) = iter.next() {
        let text = arg.to_str().unwrap_or("");
        let mut value = || {
            let v = iter
                .next()
                .ok_or_else(|| io::Error::other(format!("Valeur attendue après {text}")))?;
            needs_file = true;
            number(&v.to_string_lossy()).map_err(|e| io::Error::other(format!("{text} — {e}")))
        };
        match if positional { "" } else { text } {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(None);
            }
            "-V" | "--version" => {
                println!("HexaForge {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            "--" => positional = true,
            "--single-instance" => args.single = true,
            "--new-instance" => args.single = false,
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
            "-o" | "--offset" => location.offset = Some(value()?),
            "-l" | "--length" => location.length = Some(value()?),
            "--base" => location.base = Some(value()?),
            s if s.starts_with('-') && s != "-" => {
                return Err(io::Error::other(format!("Option inconnue « {s} »")));
            }
            _ => {
                let path = std::env::current_dir()?.join(arg);
                args.requests.push_back(Request {
                    path,
                    location,
                    records,
                });
                records = false;
                needs_file = false;
            }
        }
    }
    if needs_file {
        return Err(io::Error::other(
            "Fichier attendu après les options d’ouverture",
        ));
    }
    Ok(Some(args))
}
#[derive(Default)]
pub struct Startup {
    pending: VecDeque<Request>,
    #[cfg(unix)]
    channel: Option<Channel>,
    pub importing: Option<Location>,
}
impl Startup {
    pub fn has_files(&self) -> bool {
        !self.pending.is_empty()
    }
    pub fn enqueue_image(&mut self, path: PathBuf) {
        self.pending.push_back(Request {
            path,
            location: Location::default(),
            records: true,
        });
    }
}
pub fn start() -> io::Result<Option<Startup>> {
    let Some(args) = parse(std::env::args_os().skip(1))? else {
        return Ok(None);
    };
    let mut startup = Startup {
        pending: args.requests,
        ..Default::default()
    };
    if args.single {
        #[cfg(unix)]
        {
            let Some(channel) = Channel::connect(&startup.pending)? else {
                return Ok(None);
            };
            startup.channel = Some(channel);
        }
        #[cfg(not(unix))]
        return Err(io::Error::other(
            "Le mode instance unique nécessite un système Unix",
        ));
    }
    Ok(Some(startup))
}
impl App {
    pub fn dispatch(&mut self, ctx: &Context) {
        if self.profiles.editing()
            || self.spaces.editing()
            || self.home.editing()
            || self.prompt.is_some()
            || self.closing.is_some()
            || self.quitting
            || self.batch.is_some()
            || self.palette.visible
            || self.transfer.editing()
            || self.keys.editing()
            || self.files.editing()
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
            if !request.records
                && (crate::projects::is_project(&request.path)
                    || crate::workspace::is_layout(&request.path))
            {
                self.open(request.path);
            } else if request.records || self.files.options().records.applies(&request.path) {
                self.startup.importing = Some(request.location);
                self.import_file(request.path);
            } else if self.open_with(request.path, self.files.options().opening)
                && let Err(e) = request.location.apply(&mut self.tabs[self.active])
            {
                self.message = e.to_string();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn arguments(items: &[&str]) -> io::Result<Args> {
        parse(items.iter().map(OsString::from))?
            .ok_or_else(|| io::Error::other("Options attendues"))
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
        assert!(requests[1].records && !requests[2].records);
        let mut tab = Tab::default();
        tab.doc.replace(0..0, vec![0; 64], "Test")?;
        requests[0].location.apply(&mut tab)?;
        assert_eq!(tab.cursor.selection(64), Some(3..7));
        assert_eq!(tab.base.display(3), 0x400003);
        assert!(tab.doc.locked());
        assert_eq!(requests[3].location, Location::default());
        assert!(requests[3].path.ends_with("-d"));
        assert!(arguments(&["--records"]).is_err());
        assert!(arguments(&["-l", "12xy", "test"]).is_err());
        assert!(arguments(&["--unknown"]).is_err());
        let bad = arguments(&["-o", "0xFFFFFFFFFFFFFFFF", "-l", "2", "input"])?;
        assert!(bad.requests[0].location.apply(&mut tab).is_err());
        assert_eq!(tab.cursor.selection(64), Some(3..7));
        Ok(())
    }
}
