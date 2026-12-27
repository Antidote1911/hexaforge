//! Dedicated read-only window. No editing session, recovery or file history.
use super::{Info, Input, Job, Snapshot, config, rules};
use crate::{
    cli::Startup,
    interface::{Language, tr},
    theme::{self, colors, logo, mono, small},
    transfer::format::{Format, Render, Style},
};
use eframe::egui::*;
use std::{io, path::PathBuf, time::Duration};

struct Report {
    info: Info,
    dump: String,
    catalog_error: Option<String>,
}

fn inspect(
    input: Input,
    resources: io::Result<Vec<PathBuf>>,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Report> {
    let catalog = resources.and_then(|resources| {
        let folder: Option<PathBuf> = config::load(&config::path("model-library.json")?)?;
        let root = folder.unwrap_or(config::path("models")?);
        rules::load_all(&root, &resources, progress)
    });
    let (catalog, catalog_error) = match catalog {
        Ok(c) => (c, None),
        Err(e) => (Default::default(), Some(e.to_string())),
    };
    let info = input.analyze(&catalog.rules, progress)?;
    let dump = Render {
        format: Format::Dump,
        style: Style::default(),
        start: 0,
    }
    .text(&input.source.subrange(0..input.source.len().min(256))?)?;
    Ok(Report {
        info,
        dump,
        catalog_error,
    })
}

struct Viewer {
    path: PathBuf,
    size: u64,
    language: Language,
    job: Option<Job<Report>>,
    result: Option<io::Result<Report>>,
}

pub(crate) fn run(startup: Startup, path: PathBuf, source: Snapshot) -> eframe::Result {
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let options = eframe::NativeOptions {
        #[cfg(target_os = "linux")]
        event_loop_builder: startup.display_hook(),
        viewport: ViewportBuilder::default()
            .with_title(format!("{name}  —  HexaForge"))
            .with_inner_size([1130., 740.])
            .with_min_inner_size([480., 300.])
            .with_fullscreen(true),
        ..Default::default()
    };
    eframe::run_native(
        "HexaForge",
        options,
        Box::new(move |cc| {
            theme::setup(&cc.egui_ctx);
            let scale = startup.scaling.unwrap_or_else(|| {
                config::path("appearance.json")
                    .and_then(|path| config::load::<theme::Preferences>(&path))
                    .map(|s| s.zoom_factor())
                    .unwrap_or(1.)
            });
            cc.egui_ctx.set_zoom_factor(scale);
            let language = startup.language.unwrap_or_else(|| {
                let mut views = crate::views::Views::default();
                let _ = views.load();
                views.language()
            });
            let resources = crate::locations::load().map(|()| crate::locations::resources());
            let size = source.len();
            let input = Input {
                source,
                name,
                origin: 0,
                generation: 0,
            };
            Ok(Box::new(Viewer {
                path,
                size,
                language,
                job: Some(Job::spawn(move |progress| {
                    inspect(input, resources, progress)
                })),
                result: None,
            }))
        }),
    )
}

impl eframe::App for Viewer {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let _language = self.language.enter();
        if let Some(r) = Job::poll(&mut self.job) {
            self.result = Some(r);
        }
        let fullscreen = ui.input(|i| i.viewport().fullscreen.unwrap_or(true));
        let mut toggle = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F11));
        let mut close = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        Panel::top("info-controls")
            .frame(theme::strip(colors().panel))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let width = ui.available_width();
                    if width > 320. {
                        logo(ui);
                        ui.strong("HexaForge");
                    }
                    if width > 575. {
                        ui.separator();
                        ui.label(tr("Informations sur le fichier"));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        close |= ui
                            .button(if width > 400. {
                                tr("Fermer  ·  Échap")
                            } else {
                                tr("Fermer")
                            })
                            .clicked();
                        toggle |= ui
                            .button(if width < 400. {
                                "F11"
                            } else if fullscreen {
                                tr("Fenêtré  ·  F11")
                            } else {
                                tr("Plein écran  ·  F11")
                            })
                            .clicked();
                    });
                });
            });
        if toggle {
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::Fullscreen(!fullscreen));
        }
        if close {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        CentralPanel::default()
            .frame(Frame::new().fill(colors().background).inner_margin(16))
            .show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    let width = ui.available_width().min(1024.);
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(width, 0.),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(width);
                                ui.add_space(12.);
                                ui.label(small(tr("Lecture seule")));
                                ui.label(
                                    RichText::new(
                                        self.path.file_name().unwrap_or_default().to_string_lossy(),
                                    )
                                    .size(26.)
                                    .strong(),
                                );
                                ui.label(small(self.path.to_string_lossy()));
                                ui.add_space(18.);
                                match &self.result {
                                    Some(Ok(report)) => report.show(ui, self.size),
                                    Some(Err(e)) => {
                                        ui.colored_label(colors().warning, e.to_string());
                                    }
                                    None => {
                                        ui.horizontal(|ui| {
                                            ui.spinner();
                                            ui.label(tr("Identification en cours…"));
                                        });
                                        ui.ctx().request_repaint_after(Duration::from_millis(40));
                                    }
                                }
                            },
                        )
                    });
                });
            });
    }
}

impl Report {
    fn show(&self, ui: &mut Ui, size: u64) {
        let c = colors();
        let info = &self.info;
        Frame::new()
            .fill(c.panel)
            .corner_radius(6)
            .inner_margin(16)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(tr(&info.label))
                            .size(20.)
                            .color(c.accent)
                            .strong(),
                    );
                    ui.separator();
                    ui.label(mono(info.mime_or_default(), c.value));
                    ui.separator();
                    ui.label(format!("{size} {}", tr("octets")));
                });
                ui.add_space(6.);
                ui.label(tr(&info.description));
                if !info.extensions.is_empty() {
                    ui.label(small(format!(
                        "{}    {}",
                        tr("Extensions du fichier"),
                        info.extensions
                    )));
                }
                if !info.apple.is_empty() {
                    ui.label(small(format!("Apple    {}", info.apple)));
                }
                ui.add_space(6.);
                ui.label(small(format!(
                    "{}    {} {}",
                    tr("Échantillon analysé"),
                    info.sampled,
                    tr("octets")
                )));
                if !info.suggestions.is_empty() {
                    ui.add_space(12.);
                    ui.strong(tr("Modèles compatibles"));
                    for suggestion in &info.suggestions {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(mono(&suggestion.title, c.value));
                            ui.label(small(&suggestion.why));
                        });
                    }
                }
                if let Some(error) = &self.catalog_error {
                    ui.colored_label(
                        c.warning,
                        format!("{} — {error}", tr("Catalogue indisponible")),
                    );
                }
            });
        if !self.dump.is_empty() {
            ui.add_space(20.);
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr("Début du fichier"));
                ui.label(small(format!("{} {}", size.min(256), tr("octets"))));
                if ui.button(tr("Copier l’aperçu")).clicked() {
                    ui.ctx().copy_text(self.dump.clone());
                }
            });
            ui.add_space(6.);
            Frame::new()
                .fill(c.panel)
                .corner_radius(6)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ScrollArea::horizontal().show(ui, |ui| {
                        ui.add(
                            Label::new(mono(&self.dump, c.text))
                                .extend()
                                .selectable(true),
                        );
                    });
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_is_bounded_even_if_the_model_directory_is_unavailable() -> io::Result<()> {
        for length in [0, 1, 256, 400_000] {
            let input = Input {
                source: Snapshot::bytes(vec![0x41; length]),
                name: "test".into(),
                origin: 0,
                generation: 0,
            };
            let report = inspect(input, Err(io::Error::other("absent")), &mut |_, _| true)?;
            assert_eq!(
                report.info.sampled,
                length.min(super::super::SAMPLE as usize)
            );
            assert_eq!(report.dump.lines().count(), length.min(256).div_ceil(16));
            assert_eq!(report.catalog_error.as_deref(), Some("absent"));
            if length == 0 {
                assert_eq!(report.info.mime_or_default(), "application/x-empty");
            }
        }
        Ok(())
    }
}
