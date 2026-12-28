use crate::interface::say;
use crate::interface::tr;
use crate::{config, theme::*};
use chrono::{DateTime, Utc};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    io::Read,
    panic,
    path::{Path, PathBuf},
    thread,
};

const FILE: &str = "last-incident.json";
const SEEN: &str = "incident-read.json";

#[derive(Serialize, Deserialize)]
pub(super) struct Diagnostic {
    time: i64,
    version: String,
    system: String,
    primary: bool,
    location: Option<(String, u32, u32)>,
}

pub(super) fn install(root: PathBuf) {
    let primary = thread::current().id();
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        // Exclude the payload, thread name and full build paths from the local report.
        let location = info.location().and_then(|loc| {
            let name = Path::new(loc.file()).file_name()?.to_str()?;
            Some((name.chars().take(128).collect(), loc.line(), loc.column()))
        });
        let incident = Diagnostic {
            time: DateTime::<Utc>::from(std::time::SystemTime::now()).timestamp_micros(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            system: format!("{} · {}", std::env::consts::OS, std::env::consts::ARCH),
            primary: thread::current().id() == primary,
            location,
        };
        let _ = config::save(&root.join(FILE), &incident);
        previous(info);
    }));
}

fn load<T: serde::de::DeserializeOwned>(path: &Path) -> io::Result<Option<T>> {
    let metadata = match path.symlink_metadata() {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !metadata.is_file() || metadata.len() > 8192 {
        return Err(io::Error::other(tr("Diagnostic local non valide")));
    }
    let input = fs::File::open(path)?.take(8193);
    Ok(Some(serde_json::from_reader(input)?))
}

impl Diagnostic {
    pub fn read(root: &Path, startup: bool) -> io::Result<Option<Self>> {
        let Some(report) = load::<Self>(&root.join(FILE))? else {
            return Ok(None);
        };
        if startup && load::<i64>(&root.join(SEEN)).unwrap_or_default() == Some(report.time) {
            return Ok(None);
        }
        Ok(Some(report))
    }
    pub fn acknowledge(&self, root: &Path) -> io::Result<()> {
        config::save(&root.join(SEEN), &self.time)
    }
    fn summary(&self) -> String {
        let when = DateTime::<Utc>::from_timestamp_micros(self.time)
            .map(|date| date.format("%d/%m/%Y %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| tr("Date inconnue").into());
        let kind = if self.primary {
            tr("Fil principal")
        } else {
            tr("Fil secondaire")
        };
        let source = self.location.as_ref().map_or_else(
            || tr("Emplacement inconnu").to_owned(),
            |(name, line, col)| say!("{name} · ligne {line} · colonne {col}" => "{name} · line {line} · column {col}"),
        );
        format!(
            "{when}   ·   HexaForge {}   ·   {}\n{kind}   ·   {source}",
            self.version, self.system
        )
    }
    pub fn show(&self, ui: &mut Ui, root: &Path) {
        let report = self.summary();
        Frame::new()
            .fill(colors().surface)
            .inner_margin(10)
            .corner_radius(4)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(colors().warning, tr("Dernier incident enregistré"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(tr("Copier le diagnostic")).clicked() {
                            ui.ctx().copy_text(report.clone());
                        }
                    });
                });
                ui.add(
                    Label::new(mono(&report, colors().text))
                        .selectable(true)
                        .wrap(),
                );
                ui.add(
                    Label::new(small(root.join(FILE).display().to_string()))
                        .selectable(true)
                        .wrap(),
                );
            });
        ui.add_space(6.);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{job::Job, recovery::Manager};
    #[test]
    fn worker_failure_is_local_and_survives_restart() -> io::Result<()> {
        const NAME: &str = "HEXAFORGE_TEST_INCIDENT_DIR";
        if let Some(dir) = std::env::var_os(NAME) {
            install(dir.into());
            let j = Job::<()>::named("Titre privé", |_| panic!("secret du document"));
            assert!(j.join().is_err());
            assert_eq!(Job::spawn(|_| Ok(39)).join()?, 39);
            return Ok(());
        }
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let status = std::process::Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "recovery::diagnostic::tests::worker_failure_is_local_and_survives_restart",
            ])
            .env(NAME, root)
            .output()?;
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stdout)
        );
        let raw = fs::read_to_string(root.join(FILE))?;
        assert!(!raw.contains("secret") && !raw.contains("privé") && !raw.contains('/'));
        let mut manager = Manager {
            root: Some(root.into()),
            ..Default::default()
        };
        manager.list(true)?;
        let report = manager.window.take().unwrap().incident.unwrap();
        assert!(!report.primary);
        assert!(report.summary().contains("diagnostic.rs"));
        report.acknowledge(root)?;
        manager.list(true)?;
        assert!(!manager.active());
        manager.list(false)?;
        assert!(manager.window.unwrap().incident.is_some());
        Ok(())
    }

    #[test]
    fn bad_report_cannot_block_the_recovery_list() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut manager = Manager {
            root: Some(dir.path().into()),
            ..Default::default()
        };
        for data in [vec![b'{'], vec![0; 8193]] {
            fs::write(dir.path().join(FILE), data)?;
            manager.list(false)?;
            assert!(manager.window.take().unwrap().incident_error.is_some());
        }
        Ok(())
    }
}
