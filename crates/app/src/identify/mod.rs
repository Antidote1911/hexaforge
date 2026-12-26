mod rules;
pub(crate) use rules::matches_name;

use crate::{App, Tab, config, job::Job, theme::*};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_models::Model;
use rules::Rule;
use std::{
    io::{self, Write},
    path::PathBuf,
    process::{Command as Process, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

const SAMPLE: u64 = 256 << 10;

#[derive(Default)]
pub struct Library {
    enabled: bool,
    folder: Option<PathBuf>,
    job: Option<Job<Vec<Rule>>>,
    catalog: Arc<Vec<Rule>>,
    generation: u64,
}
impl Library {
    pub fn load(&mut self) -> io::Result<()> {
        self.enabled = true;
        self.folder = config::load(&config::path("model-library.json")?)?;
        self.refresh()
    }
    fn refresh(&mut self) -> io::Result<()> {
        let dir = self.folder.clone().unwrap_or(config::path("models")?);
        self.job = Some(Job::spawn(move |progress| rules::load(&dir, progress)));
        Ok(())
    }
    fn change(&mut self, path: Option<PathBuf>) -> io::Result<()> {
        config::save(&config::path("model-library.json")?, &path)?;
        self.folder = path;
        self.refresh()
    }
    pub fn poll(&mut self, t: &mut Tab, ctx: &Context, message: &mut String) {
        if !self.enabled {
            return;
        }
        if let Some(result) = Job::poll(&mut self.job) {
            self.generation += 1;
            self.catalog = Arc::new(result.unwrap_or_else(|e| {
                *message = format!("Lecture du dossier de modèles impossible — {e}");
                Vec::new()
            }));
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
            return;
        }
        if t.loading {
            return;
        }
        let origin = t.mapping.as_ref().map_or(0, |m| m.regions[0].start);
        let source = t.doc.snapshot();
        let name = t.source_name();
        let detection = &mut t.detection;
        if detection.input.as_ref().is_none_or(|i| {
            i.generation != self.generation
                || !i.source.same_root(source)
                || i.name != name
                || i.origin != origin
        }) {
            detection.job = None;
            detection.result = None;
            detection.input = Some(Input {
                source: source.clone(),
                name,
                origin,
                generation: self.generation,
            });
            detection.delay = if t.doc.dirty() && !detection.visible {
                Some(Instant::now())
            } else {
                None
            };
        }
        if let Some(result) = Job::poll(&mut detection.job) {
            detection.result = Some(result.map_err(|e| e.to_string()));
        }
        if detection.result.is_some() {
            return;
        }
        if let Some(start) = detection.delay {
            let delay = Duration::from_millis(650);
            if start.elapsed() < delay {
                ctx.request_repaint_after(delay.saturating_sub(start.elapsed()));
                return;
            }
            detection.delay = None;
        }
        if detection.job.is_none() {
            let input = detection.input.as_ref().unwrap().clone();
            let catalog = self.catalog.clone();
            detection.job = Some(Job::spawn(move |progress| {
                input.analyze(&catalog, progress)
            }));
        }
        ctx.request_repaint_after(Duration::from_millis(40));
    }
}

#[derive(Clone)]
struct Input {
    source: Snapshot,
    name: String,
    origin: u64,
    generation: u64,
}
#[derive(Default)]
pub struct Detection {
    pub visible: bool,
    delay: Option<Instant>,
    input: Option<Input>,
    job: Option<Job<Info>>,
    result: Option<Result<Info, String>>,
}
struct Suggestion {
    title: String,
    why: String,
    command: Choice,
}
#[derive(Clone)]
pub enum Choice {
    Builtin(Model),
    Template(PathBuf),
    Folder,
    Reset,
    Refresh,
}
#[derive(Default)]
struct Info {
    label: String,
    description: String,
    mime: String,
    extensions: String,
    apple: String,
    sampled: usize,
    fallback: bool,
    suggestions: Vec<Suggestion>,
}

fn magic(data: &[u8], option: Option<&str>) -> io::Result<String> {
    // Feed the bounded prefix of the current revision, including unsaved edits.
    let mut command = Process::new(if cfg!(target_os = "linux") {
        "/usr/bin/file"
    } else {
        "file"
    });
    command
        .arg("--brief")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(opt) = option {
        command.arg(opt);
    }
    let mut child = command.arg("-").spawn()?;
    let written = child.stdin.take().unwrap().write_all(data);
    let output = child.wait_with_output()?;
    if let Err(e) = written
        && e.kind() != io::ErrorKind::BrokenPipe
    {
        return Err(e);
    }
    if !output.status.success() {
        return Err(io::Error::other("Base Magic indisponible"));
    }
    let value = String::from_utf8_lossy(&output.stdout);
    let value = value.trim();
    Ok(if matches!(value, "???" | "UNKNUNKN" | "????????") {
        String::new()
    } else {
        value.chars().take(512).collect()
    })
}

struct Known {
    label: &'static str,
    mime: &'static str,
    ext: &'static str,
    model: Option<Model>,
    reason: &'static str,
}
fn signature(bytes: &[u8]) -> Option<Known> {
    if let Ok(model) = Model::detect(bytes) {
        let (mime, ext, reason) = match model {
            Model::Bmp => ("image/bmp", "bmp", "42 4D"),
            Model::Wave => ("audio/x-wav", "wav", "RIFF à 0 et WAVE à 8"),
            Model::Zip => ("application/zip", "zip", "PK et en-tête ZIP"),
            _ => return None,
        };
        return Some(Known {
            label: model.label(),
            mime,
            ext,
            model: Some(model),
            reason,
        });
    }
    let (label, mime, ext, reason) = match bytes {
        [0x89, b'P', b'N', b'G', 13, 10, 26, 10, ..] => {
            ("PNG", "image/png", "png", "89 50 4E 47 0D 0A 1A 0A")
        }
        [0xff, 0xd8, 0xff, ..] => ("JPEG", "image/jpeg", "jpg/jpeg", "FF D8 FF"),
        [b'G', b'I', b'F', b'8', b'7' | b'9', b'a', ..] => {
            ("GIF", "image/gif", "gif", "GIF87a ou GIF89a")
        }
        [b'%', b'P', b'D', b'F', b'-', ..] => ("PDF", "application/pdf", "pdf", "%PDF-"),
        [0x1f, 0x8b, 8, ..] => ("GZIP", "application/gzip", "gz", "1F 8B 08"),
        [b'f', b'L', b'a', b'C', ..] => ("FLAC", "audio/flac", "flac", "fLaC"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => ("WebP", "image/webp", "webp", "RIFF à 0 et WEBP à 8"),
        _ => return None,
    };
    Some(Known {
        label,
        mime,
        ext,
        model: None,
        reason,
    })
}
impl Input {
    fn analyze(
        &self,
        rules: &[Rule],
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Info> {
        let mut info = Info::default();
        let data = self.source.preview(self.origin, SAMPLE)?;
        info.sampled = data.len();
        if data.is_empty() {
            info.label = "Vide".into();
            info.description = "Aucune donnée à identifier".into();
            return Ok(info);
        }
        let cancel = || io::Error::new(io::ErrorKind::Interrupted, "Identification interrompue");
        let known = signature(&data);
        let total = rules.len() as u64 + 4;
        for (i, opt) in [
            None,
            Some("--mime-type"),
            Some("--extension"),
            Some("--apple"),
        ]
        .into_iter()
        .enumerate()
        {
            if !progress(i as u64, total) {
                return Err(cancel());
            }
            let Ok(value) = magic(&data, opt) else {
                info.fallback = true;
                break;
            };
            match i {
                0 => info.description = value,
                1 => info.mime = value,
                2 => info.extensions = value,
                _ => info.apple = value,
            }
        }
        if let Some(k) = known {
            info.label = k.label.into();
            if info.mime.is_empty() || info.mime == "application/octet-stream" {
                info.mime = k.mime.into();
            }
            if info.extensions.is_empty() {
                info.extensions = k.ext.into();
            }
            if info.description.is_empty() || info.description == "data" {
                info.description = k.label.into();
            }
            info.description
                .push_str(&format!(" · Signature {}", k.reason));
            if let Some(model) = k.model {
                info.suggestions.push(Suggestion {
                    title: format!("{} intégré", model.label()),
                    why: format!("Signature {}", k.reason),
                    command: Choice::Builtin(model),
                });
            }
        } else {
            info.label = if info.mime.starts_with("text/") {
                "Texte".into()
            } else if !info.extensions.is_empty() {
                info.extensions
                    .split('/')
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take(10)
                    .collect::<String>()
                    .to_uppercase()
            } else {
                "Format".into()
            };
            if info.description.is_empty() {
                info.description = "Signature inconnue".into();
            }
        }
        for (i, rule) in rules.iter().enumerate() {
            if !progress(i as u64 + 4, total) {
                return Err(cancel());
            }
            if let Some(why) = rule.reason(&self.name, &self.source, self.origin, &info.mime) {
                let title = rule
                    .path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                info.suggestions.push(Suggestion {
                    title,
                    why,
                    command: Choice::Template(rule.path.clone()),
                });
            }
        }
        Ok(info)
    }
}
impl Detection {
    fn info(&self) -> Option<&Info> {
        self.result.as_ref()?.as_ref().ok()
    }
    pub fn properties(&self, rows: &mut Vec<(&'static str, String)>) {
        let Some(info) = self.info() else {
            return;
        };
        rows.push(("Identification", info.description.clone()));
        for (name, value) in [
            ("Type MIME", &info.mime),
            ("Extensions", &info.extensions),
            ("Créateur / type Apple", &info.apple),
        ] {
            if !value.is_empty() {
                rows.push((name, value.clone()));
            }
        }
    }
    pub fn status(&mut self, ui: &mut Ui) {
        let (label, hint, color) = if let Some(info) = self.info() {
            let n = info.suggestions.len();
            let label = match n {
                0 => info.label.clone(),
                1 => format!("{} · 1 modèle", info.label),
                _ => format!("{} · {n} modèles", info.label),
            };
            (
                label,
                info.description.clone(),
                if n > 0 {
                    colors().value
                } else {
                    colors().muted
                },
            )
        } else {
            (
                "Format".into(),
                "Identification du document".into(),
                colors().muted,
            )
        };
        if ui
            .add(Button::new(RichText::new(label).color(color)).frame(false))
            .on_hover_text(format!("{hint}\nFormat et suggestions de modèles"))
            .clicked()
        {
            self.visible = !self.visible;
        }
    }
    pub fn show(&mut self, ui: &mut Ui, library: &Library) -> Option<Choice> {
        let mut choice = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("×").on_hover_text("Fermer").clicked() {
                self.visible = false;
            }
            ui.label(
                RichText::new("Identification")
                    .strong()
                    .color(colors().accent),
            );
            match &self.result {
                Some(Ok(info)) => {
                    ui.add(Label::new(&info.description).wrap().selectable(true));
                }
                Some(Err(e)) => {
                    ui.colored_label(colors().warning, e);
                }
                None => {
                    ui.spinner();
                    ui.label("Lecture des signatures…");
                }
            }
        });
        if let Some(info) = self.info() {
            ui.horizontal_wrapped(|ui| {
                for (name, value) in [
                    ("MIME", &info.mime),
                    ("Extensions", &info.extensions),
                    ("Apple", &info.apple),
                ] {
                    ui.label(small(name));
                    ui.add(
                        Label::new(mono(
                            if value.is_empty() { "—" } else { value },
                            colors().text,
                        ))
                        .selectable(true),
                    );
                    ui.separator();
                }
                ui.label(small(format!("{} octets examinés", info.sampled)));
                if info.fallback {
                    ui.colored_label(colors().warning, "Magic indisponible · signatures internes");
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("Dossier de modèles", |ui| {
                ui.set_width(350.);
                ui.label(small(library.folder.as_ref().map_or_else(
                    || "Dossier models de la configuration".into(),
                    |p| p.display().to_string(),
                )));
                ui.label(format!(
                    "{} modèles avec critères de détection",
                    library.catalog.len()
                ));
                if ui.button("Choisir un dossier…").clicked() {
                    choice = Some(Choice::Folder);
                    ui.close();
                }
                if ui.button("Actualiser").clicked() {
                    choice = Some(Choice::Refresh);
                    ui.close();
                }
                if ui.button("Rétablir le dossier par défaut").clicked() {
                    choice = Some(Choice::Reset);
                    ui.close();
                }
            });
            if let Some(info) = self.info() {
                if info.suggestions.is_empty() {
                    ui.label(small("Aucun modèle correspondant"));
                }
                for s in info.suggestions.iter().take(3) {
                    ui.separator();
                    if ui.button(&s.title).on_hover_text(&s.why).clicked() {
                        choice = Some(s.command.clone());
                    }
                    ui.add(Label::new(small(&s.why)).truncate())
                        .on_hover_text(&s.why);
                }
                if info.suggestions.len() > 3 {
                    ui.menu_button("Tous les modèles", |ui| {
                        ui.set_width(410.);
                        ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                            for s in &info.suggestions {
                                if ui.button(&s.title).on_hover_text(&s.why).clicked() {
                                    choice = Some(s.command.clone());
                                    ui.close();
                                }
                            }
                        });
                    });
                }
            }
        });
        choice
    }
}
impl App {
    pub fn choose_model(&mut self, choice: Choice) -> io::Result<()> {
        match choice {
            Choice::Folder => {
                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                    self.library.change(Some(folder))?;
                }
            }
            Choice::Reset => self.library.change(None)?,
            Choice::Refresh => self.library.refresh()?,
            Choice::Builtin(model) => {
                let t = &mut self.tabs[self.active];
                let start = t.mapping.as_ref().map_or(0, |m| m.regions[0].start);
                t.structure.recognized(model, start..t.doc.len());
                self.inspector = true;
            }
            Choice::Template(path) => {
                let target = self.active;
                if self.open_with(path, self.files.options().opening) {
                    self.models
                        .suggest(&self.tabs[target], &self.tabs[self.active]);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input(bytes: &[u8]) -> Input {
        Input {
            source: Snapshot::bytes(bytes.to_vec()),
            name: "test.BMP".into(),
            origin: 0,
            generation: 0,
        }
    }
    #[test]
    fn bitmap_suggestions_follow_the_current_bytes() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/models");
        let examples = rules::load(&path, &mut |_, _| true).unwrap();
        let mut bmp = vec![0; 54];
        bmp[..2].copy_from_slice(b"BM");
        bmp[14] = 40;
        let info = input(&bmp).analyze(&examples, &mut |_, _| true).unwrap();
        assert_eq!(info.label, "BMP");
        assert!(info.mime.starts_with("image/"));
        assert_eq!(info.suggestions.len(), 3);
        assert!(matches!(
            info.suggestions[0].command,
            Choice::Builtin(Model::Bmp)
        ));
        bmp[0] = 0;
        assert!(
            input(&bmp)
                .analyze(&examples, &mut |_, _| true)
                .unwrap()
                .suggestions
                .is_empty()
        );
    }
    #[test]
    fn identification_starts_at_first_region_and_stops_before_a_hole() {
        let mut data = input(&[]);
        data.origin = 5 << 30;
        data.source = Snapshot::from_regions(vec![
            (data.origin, b"RIFF1234WAVEdata".to_vec()),
            (data.origin + 200, vec![1; 42]),
        ])
        .unwrap();
        let info = data.analyze(&[], &mut |_, _| true).unwrap();
        assert_eq!(info.sampled, 16);
        assert_eq!(info.label, "WAVE");
        assert!(matches!(
            info.suggestions[0].command,
            Choice::Builtin(Model::Wave)
        ));
    }
    #[test]
    fn cancellation_and_empty_input() {
        assert_eq!(
            input(b"abc")
                .analyze(&[], &mut |_, _| false)
                .err()
                .unwrap()
                .kind(),
            io::ErrorKind::Interrupted
        );
        assert_eq!(
            input(&[]).analyze(&[], &mut |_, _| true).unwrap().sampled,
            0
        );
    }
}
