use super::*;
use crate::interface::tr;

enum Command {
    New,
    Open(bool),
    Edit(TabId),
    Start,
    Apply,
    Back,
}

fn tabs_menu(
    ui: &mut Ui,
    key: &str,
    choice: &mut Option<TabId>,
    tabs: &[Tab],
    include: impl Fn(&Tab) -> bool,
    optional: bool,
) {
    let absent = if optional {
        tr("Aucun modèle")
    } else {
        tr("Choisir un onglet")
    };
    ComboBox::from_id_salt(key)
        .width((ui.available_width() - 206.).max(130.))
        .truncate()
        .selected_text(find(tabs, *choice).map_or_else(|| absent.to_string(), |i| tabs[i].title()))
        .show_ui(ui, |ui| {
            if optional {
                ui.selectable_value(choice, None, absent);
            }
            for t in tabs.iter().filter(|t| include(t)) {
                ui.selectable_value(choice, Some(t.id), t.title())
                    .on_hover_text(
                        t.source_path()
                            .map_or_else(|| t.title(), |p| p.display().to_string()),
                    );
            }
        });
}

impl Scripts {
    fn setup(&mut self, ui: &mut Ui, tabs: &[Tab], cmd: &mut Option<Command>) {
        self.defaults(tabs);
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Nouveau script")).clicked() {
                *cmd = Some(Command::New);
            }
            if ui.button(tr("Ouvrir un script…")).clicked() {
                *cmd = Some(Command::Open(false));
            }
            if ui.button(tr("Ouvrir un modèle…")).clicked() {
                *cmd = Some(Command::Open(true));
            }
        });
        ui.separator();
        ui.label(small(tr("SCRIPT 010")));
        ui.horizontal_wrapped(|ui| {
            tabs_menu(ui, "script", &mut self.script, tabs, Tab::is_script, false);
            if let Some(id) = self.script
                && ui.button(tr("Éditer")).clicked()
            {
                *cmd = Some(Command::Edit(id));
            }
        });
        ui.label(small(tr("DOCUMENT CIBLE")));
        ui.horizontal_wrapped(|ui| {
            tabs_menu(
                ui,
                "target",
                &mut self.target,
                tabs,
                |t| t.language.is_none() && !t.is_script(),
                false,
            );
            ui.checkbox(&mut self.selection, tr("Sélection seulement"));
        });
        if let Some(i) = find(tabs, self.target) {
            let t = &tabs[i];
            let range = if self.selection {
                t.cursor.selection(t.doc.len())
            } else {
                Some(0..t.doc.len())
            };
            ui.horizontal_wrapped(|ui| {
                if let Some(r) = range {
                    ui.label(small(format!(
                        "0x{:X} · {} {}",
                        r.start,
                        r.end - r.start,
                        tr("octets")
                    )));
                } else {
                    ui.colored_label(colors().warning, tr("Sélection vide dans la cible"));
                }
                if !t.doc.capabilities().editable() {
                    ui.label(tr("Lecture seule"));
                }
            });
        }
        ui.label(small(tr("MODÈLE AUTORISÉ POUR RunTemplate")));
        ui.horizontal_wrapped(|ui| {
            tabs_menu(
                ui,
                "template",
                &mut self.template,
                tabs,
                |t| t.language == Some(Language::Template),
                true,
            );
            if self.template.is_none() {
                self.before = false;
            }
            ui.add_enabled(
                self.template.is_some(),
                Checkbox::new(&mut self.before, tr("Exécuter avant le script")),
            );
        });
        ui.add_space(5.);
        ui.label(tr("Arguments · un par ligne"));
        ui.add(
            TextEdit::multiline(&mut self.arguments)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(65536)
                .font(TextStyle::Monospace),
        );
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.target.is_some() && self.script.is_some(),
                    Button::new(tr("Exécuter le script")),
                )
                .clicked()
            {
                *cmd = Some(Command::Start);
            }
            ui.label(small(tr(
                "Les modifications restent dans l’aperçu jusqu’à confirmation.",
            )));
        });
    }

    fn show(&mut self, ctx: &Context, enabled: bool, tabs: &[Tab]) -> Option<Command> {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(review) => self.review = Some(review),
                Err(e) => self.error = e.to_string(),
            }
        }
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(55));
        }
        let mut open = self.open;
        let mut cmd = None;
        secondary::tool(
            ctx,
            Id::unique("scripts-010"),
            "Scripts 010",
            &mut open,
            enabled,
            |w| w.default_size([692., 492.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(385.));
                ui.set_min_height(ui.available_height().min(310.));
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                if let Some(job) = &self.job {
                    ui.add(
                        ProgressBar::new(job.percent() as f32 / 100.)
                            .text(tr("Exécution du script")),
                    );
                    if ui.button(tr("Annuler")).clicked() {
                        job.cancel();
                    }
                } else if let Some(review) = &self.review {
                    review.show(ui, &mut cmd);
                } else {
                    ScrollArea::vertical()
                        .id_salt("script-settings")
                        .show(ui, |ui| self.setup(ui, tabs, &mut cmd));
                }
            },
        );
        self.open = open;
        cmd
    }
}

impl Review {
    fn show(&self, ui: &mut Ui, cmd: &mut Option<Command>) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Retour")).clicked() {
                *cmd = Some(Command::Back);
            }
            if ui.button(tr("Éditer le script")).clicked() {
                *cmd = Some(Command::Edit(self.launch.script.id));
            }
            if let Ok(result) = &self.outcome {
                ui.label(format!("{} · {}", tr("Valeur de retour"), result.code));
                if self.applied {
                    ui.colored_label(colors().value, tr("Modifications appliquées"));
                } else if !result.changes.is_empty()
                    && ui
                        .button(format!(
                            "{} ({})",
                            tr("Appliquer à la cible"),
                            result.changes.len()
                        ))
                        .clicked()
                {
                    *cmd = Some(Command::Apply);
                }
            }
        });
        let file = |v: &Version| {
            std::path::Path::new(&v.name)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        };
        ui.add(
            Label::new(small(format!(
                "{}  →  {}",
                file(&self.launch.script),
                self.launch.target.name
            )))
            .truncate(),
        )
        .on_hover_text(&self.launch.target.name);
        ui.separator();
        ScrollArea::vertical()
            .id_salt("script-result")
            .show(ui, |ui| {
                let output = match &self.outcome {
                    Ok(result) => Some(&result.output),
                    Err(e) => {
                        ui.colored_label(colors().warning, e.to_string());
                        e.output.as_deref()
                    }
                };
                if let Some(output) = output {
                    if let Some(status) = &output.status {
                        ui.label(status);
                    }
                    if !output.text.is_empty() {
                        ui.label(small(tr("SORTIE DU SCRIPT")));
                        ui.monospace(&output.text);
                    }
                    for warning in &output.warnings {
                        ui.colored_label(colors().warning, warning);
                    }
                }
                let Ok(result) = &self.outcome else {
                    return;
                };
                if result.template_runs != 0
                    && let Some(model) = &self.launch.template
                {
                    ui.label(small(format!(
                        "RunTemplate · {} × {}",
                        file(model),
                        result.template_runs
                    )));
                }
                if !result.changes.is_empty() {
                    ui.separator();
                    let before = &self.launch.target.snapshot;
                    let after = &result.snapshot;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(small(tr("MODIFICATIONS · AVANT → APRÈS")));
                        if before.len() != after.len() {
                            ui.separator();
                            ui.label(small(format!(
                                "{} · {} → {} o",
                                tr("Taille du document"),
                                before.len(),
                                after.len()
                            )));
                        }
                    });
                    // Only paint the visible rows, even for thousands of disjoint writes.
                    let height = ui.text_style_height(&TextStyle::Monospace);
                    ScrollArea::vertical()
                        .id_salt("script-edits")
                        .max_height(170.)
                        .show_rows(ui, height, result.changes.len(), |ui, range| {
                            for i in range {
                                let span = &result.changes[i];
                                let render = |s: &Snapshot, range: &std::ops::Range<u64>| match s
                                    .slice(range.clone())
                                {
                                    Ok(bytes) if bytes.is_empty() => "—".into(),
                                    Ok(bytes) => crate::tab::hex_string(&bytes),
                                    Err(_) => "…".into(),
                                };
                                let line = format!(
                                    "0x{:08X}  {:23}  →  0x{:08X}  {}",
                                    span.before.start,
                                    render(before, &span.before),
                                    span.after.start,
                                    render(after, &span.after)
                                );
                                ui.add(Label::new(mono(&line, colors().value)).truncate())
                                    .on_hover_text(line);
                            }
                        });
                } else {
                    ui.label(small(tr("Aucune modification à appliquer")));
                }
                if !result.locals.is_empty() {
                    ui.separator();
                    ui.label(small(tr("VARIABLES DU SCRIPT")));
                    ScrollArea::vertical()
                        .id_salt("script-locals")
                        .max_height(200.)
                        .show_rows(
                            ui,
                            ui.text_style_height(&TextStyle::Monospace),
                            result.locals.len(),
                            |ui, range| {
                                for var in &result.locals[range] {
                                    let value =
                                        var.text.clone().unwrap_or_else(|| var.value.to_string());
                                    ui.add(
                                        Label::new(
                                            RichText::new(format!(
                                                "{} {} = {value}",
                                                var.ty, var.path
                                            ))
                                            .monospace(),
                                        )
                                        .truncate(),
                                    )
                                    .on_hover_text(value);
                                }
                            },
                        );
                }
            });
    }
}

impl App {
    pub(crate) fn show_scripts(&mut self, ctx: &Context, enabled: bool) {
        if let Some(cmd) = self.scripts.show(ctx, enabled, &self.tabs) {
            self.scripts.error.clear();
            if let Err(e) = self.script_command(cmd) {
                self.scripts.error = e.to_string();
            }
        }
    }

    fn script_command(&mut self, cmd: Command) -> io::Result<()> {
        match cmd {
            Command::New => {
                self.new_tab();
                let t = &mut self.tabs[self.active];
                t.alias = format!("Script-{}.1sc", t.untitled);
                t.doc.replace(
                    0..0,
                    include_bytes!("../../../../../examples/scripts/lecture.1sc").to_vec(),
                    tr("Nouveau script"),
                )?;
                t.toggle_text()?;
                t.text.model_syntax(Language::Template);
                self.scripts.script = Some(t.id);
            }
            Command::Open(model) => {
                let dialog = crate::locations::Model.dialog();
                let path = if model {
                    dialog.add_filter("Binary Template", &["bt"])
                } else {
                    dialog.add_filter(tr("Script 010"), &["1sc"])
                }
                .pick_file();
                if let Some(path) = path
                    && self.open_with(path, self.files.options().opening)
                {
                    let t = &self.tabs[self.active];
                    if model {
                        self.scripts.template = Some(t.id);
                    } else {
                        self.scripts.script = Some(t.id);
                    }
                }
            }
            Command::Edit(id) => {
                self.active = find(&self.tabs, Some(id))
                    .ok_or_else(|| io::Error::other(tr("Script fermé")))?;
                let t = &mut self.tabs[self.active];
                if !t.text.visible {
                    t.toggle_text()?;
                }
                t.text.model_syntax(Language::Template);
                self.scripts.review = None;
                self.scripts.open = false;
            }
            Command::Start => {
                let launch = self.scripts.capture(&self.tabs)?;
                self.scripts.review = None;
                self.scripts.job = Some(Job::named("Exécution du script", move |progress| {
                    launch.run(progress)
                }));
            }
            Command::Apply => {
                if let Some(review) = &mut self.scripts.review {
                    self.active = review.apply(&mut self.tabs)?;
                    self.message = tr("Modifications appliquées").to_owned();
                }
            }
            Command::Back => self.scripts.review = None,
        }
        Ok(())
    }
}
