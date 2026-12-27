#[cfg(target_os = "linux")]
mod cups;
mod layout;
mod output;
#[cfg(test)]
mod tests;
mod ui;

use crate::{Tab, interface::tr, job::Job, locations, secondary, theme::*, widgets};
use eframe::egui::*;
use layout::{Layout as Sheet, Page, Paper, Settings, Source};
use output::Batch;
use std::{io, path::PathBuf, time::Duration};

const TITLE: &str = "Impression et aperçu";

enum Target {
    File(PathBuf),
    #[cfg(target_os = "linux")]
    Printer(String, Paper),
}

enum Outcome {
    Done(String),
    #[cfg(target_os = "linux")]
    Destinations(Vec<String>),
    Prepared(Target, Vec<u8>),
}

pub(crate) struct Tool {
    source: Option<Source>,
    settings: Settings,
    inches: bool,
    headers: bool,
    subset: bool,
    batch: Batch,
    number: u64,
    zoom: u16,
    preview: Option<(Settings, u64, io::Result<Page>)>,
    #[cfg(target_os = "linux")]
    printers: Vec<String>,
    #[cfg(target_os = "linux")]
    printer: usize,
    job: Option<Job<Outcome>>,
    message: String,
    error: String,
}

impl Default for Tool {
    fn default() -> Self {
        Self {
            source: None,
            settings: Settings::default(),
            inches: false,
            headers: false,
            subset: false,
            batch: Batch {
                first: 1,
                last: 1,
                copies: 1,
                collate: true,
            },
            number: 1,
            zoom: 0,
            preview: None,
            #[cfg(target_os = "linux")]
            printers: Vec::new(),
            #[cfg(target_os = "linux")]
            printer: 0,
            job: None,
            message: String::new(),
            error: String::new(),
        }
    }
}

impl Tool {
    fn capture(&mut self, tab: &Tab) {
        self.source = Some(Source::capture(tab));
        self.preview = None;
        self.settings.selection = false;
        self.subset = false;
        self.number = 1;
        self.error.clear();
        self.message.clear();
    }
    pub fn toggle(&mut self, tab: &Tab) {
        if self.source.is_some() {
            self.source = None;
            self.preview = None;
        } else {
            self.capture(tab);
        }
    }
    fn poll(&mut self, ctx: &Context, status: &mut String) {
        let cancelled = self.job.as_ref().is_some_and(Job::cancel_requested);
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Err(e) => {
                    self.error = e.to_string();
                    status.clone_from(&self.error);
                }
                Ok(Outcome::Done(msg)) => {
                    status.clone_from(&msg);
                    self.message = msg;
                }
                #[cfg(target_os = "linux")]
                Ok(Outcome::Destinations(names)) => {
                    self.printers = names;
                    self.printer = 0;
                }
                Ok(Outcome::Prepared(_, _)) if cancelled => {
                    self.error = tr("Impression annulée.").into();
                    status.clone_from(&self.error);
                }
                Ok(Outcome::Prepared(target, bytes)) => {
                    let label = match &target {
                        Target::File(_) => tr("Écriture du PDF…"),
                        #[cfg(target_os = "linux")]
                        Target::Printer(_, _) => tr("Envoi à l’imprimante…"),
                    };
                    self.job = Some(Job::finishing(label, move |_| {
                        let description = match target {
                            Target::File(path) => {
                                output::save_new(&path, &bytes)?;
                                format!("PDF · {}", path.display())
                            }
                            #[cfg(target_os = "linux")]
                            Target::Printer(printer, paper) => {
                                let id = output::spool(&bytes, |p| cups::send(&printer, paper, p))?;
                                format!("{printer} · CUPS #{id}")
                            }
                        };
                        Ok(Outcome::Done(description))
                    }));
                }
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
        }
    }
    fn submit(&mut self, source: &Source, target: Target) {
        self.message.clear();
        self.error.clear();
        let data = source.clone();
        let settings = self.settings.clone();
        let batch = self.batch;
        self.job = Some(Job::blocking(
            tr("Préparation des pages…"),
            move |progress| {
                let bytes = output::render(&data, &settings, batch, progress)?;
                Ok(Outcome::Prepared(target, bytes))
            },
        ));
    }
    pub fn show(&mut self, ctx: &Context, tab: &Tab, enabled: bool, status: &mut String) {
        self.poll(ctx, status);
        let Some(source) = self.source.take() else {
            return;
        };
        let mut open = true;
        let mut refresh = false;
        secondary::tool(
            ctx,
            Id::unique("print-preview"),
            TITLE,
            &mut open,
            enabled,
            |window| window.default_size([950., 655.]).resizable(true),
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(tr("Instantané"));
                    ui.add(Label::new(mono(&source.name, colors().accent)).truncate());
                    ui.label(small(format!("{} {}", source.data.len(), tr("octets"))));
                    if ui
                        .add_enabled(
                            self.job.is_none() && !tab.doc.is_empty(),
                            Button::new(tr("Reprendre l’onglet actif")),
                        )
                        .on_hover_text(tr(
                            "Actualiser le contenu, la sélection et la date de l’aperçu.",
                        ))
                        .clicked()
                    {
                        refresh = true;
                    }
                });
                ui.separator();
                self.content(ui, &source);
            },
        );
        if !open {
            self.preview = None;
        } else if refresh {
            self.capture(tab);
        } else {
            self.source = Some(source);
        }
    }
}
