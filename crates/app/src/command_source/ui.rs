use super::*;
use crate::{
    App,
    interface::tr,
    secondary,
    theme::{colors, mono, small},
};
use eframe::egui::*;
use std::time::Duration;

impl App {
    pub fn show_command_source(&mut self, ctx: &Context, enabled: bool) {
        if !self.command_source.open {
            return;
        }
        if let Some(result) = Job::poll(&mut self.command_source.job) {
            match result {
                Ok((plan, doc)) => {
                    let tab = Tab {
                        alias: plan.name.clone(),
                        provider: Some(plan),
                        doc,
                        explicit_blank: true,
                        ..Default::default()
                    };
                    self.command_source.close();
                    self.add_tab(tab);
                    self.message =
                        tr("Copie chargée · aucune commande ne sera exécutée automatiquement.")
                            .into();
                    return;
                }
                Err(e) => self.command_source.error = e.to_string(),
            }
        }
        let tool = &mut self.command_source;
        let mut open = true;
        let mut execute = false;
        let tab = &mut self.tabs[self.active];
        secondary::tool(
            ctx,
            Id::unique("command-source"),
            "Source par commandes",
            &mut open,
            enabled,
            |w| w.default_size([833., 508.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(560.));
                ui.set_min_height(ui.available_height().min(370.));
                ScrollArea::vertical()
                    .id_salt("command-source-page")
                    .show(ui, |ui| {
                        if let Some(job) = tool.job.as_ref() {
                            ui.heading(tr("Lecture par commandes"));
                            ui.add(ProgressBar::new(job.percent() as f32 / 100.).show_percentage());
                            if ui.button(tr("Annuler")).clicked() {
                                job.cancel();
                            }
                            ctx.request_repaint_after(Duration::from_millis(55));
                        } else if tool.review.is_some() {
                            execute |= tool.review_ui(ui, tab);
                        } else {
                            tool.configure(ui, tab);
                        }
                        if !tool.error.is_empty() {
                            ui.colored_label(colors().warning, &tool.error);
                        }
                    });
            },
        );
        if !open {
            tool.close();
        } else if execute && let Err(e) = tool.execute(tab) {
            tool.error = e.to_string();
        }
    }
}

fn line(ui: &mut Ui, name: &str, text: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.add_sized([144., 24.], Label::new(tr(name)).halign(Align::LEFT));
        ui.add(
            TextEdit::singleline(text)
                .hint_text(hint)
                .font(TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
    });
}

const ARGUMENTS: [&str; 5] = [
    "size",
    "read {address} {size}",
    "write {address} {size}",
    "resize {size}",
    "save",
];

pub(super) fn fixed_commands() -> [String; 5] {
    std::array::from_fn(|i| {
        if i < 3 {
            ARGUMENTS[i].into()
        } else {
            String::new()
        }
    })
}

impl Tool {
    fn configure(&mut self, ui: &mut Ui, tab: &Tab) {
        if let Some(plan) = &tab.provider {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&plan.name);
                ui.label(small(tr("Copie locale de la source")));
                if ui
                    .add_enabled(
                        tab.doc.dirty() && tab.doc.capabilities().save && tab.save.is_none(),
                        Button::new(tr("Vérifier l’envoi…")),
                    )
                    .clicked()
                    && let Err(e) = self.review_write(tab)
                {
                    self.error = e.to_string();
                }
            });
            ui.separator();
        }
        ui.heading(tr("Ouvrir une nouvelle source"));
        ui.label(tr("Utilisez des programmes de confiance. Ils s’exécutent avec vos droits. Aucune commande n’est mémorisée au redémarrage."));
        ui.add_space(6.);
        let draft = &mut self.draft;
        line(ui, tr("Nom"), &mut draft.name, tr("Nom de l’onglet"));
        line(
            ui,
            tr("Programme commun"),
            &mut draft.program,
            tr("Facultatif · exécutable et arguments communs"),
        );
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr(
                "Chaque ligne complète le programme commun ou contient une commande entière.",
            )));
            let empty =
                !draft.program.trim().is_empty() && draft.commands.iter().all(String::is_empty);
            ui.add_enabled_ui(empty, |ui| {
                if ui.button(tr("Exemple de commandes")).clicked() {
                    draft.commands = ARGUMENTS.map(String::from);
                }
                if ui
                    .button(tr("Exemple à taille fixe"))
                    .on_hover_text(tr("Taille, lecture et écrasement uniquement"))
                    .clicked()
                {
                    draft.commands = fixed_commands();
                }
            });
        });
        for (i, (cmd, hint)) in draft.commands.iter_mut().zip(ARGUMENTS).enumerate() {
            if i == 2 {
                ui.separator();
                ui.label(small(tr(
                    "Facultatif · laissez les trois lignes vides pour une source en lecture seule.",
                )));
            }
            line(ui, LABELS[i], cmd, hint);
        }
        ui.add_space(6.);
        ui.label(small(tr("{address} et {size} sont en octets décimaux. Lecture sur la sortie standard, écriture sur l’entrée standard. Limite de 64 Mio.")));
        if ui.button(tr("Vérifier les commandes…")).clicked() {
            self.error.clear();
            match draft.prepare() {
                Ok(plan) => {
                    self.review = Some(Review {
                        plan: Arc::new(plan),
                        target: None,
                    })
                }
                Err(e) => self.error = e.to_string(),
            }
        }
    }

    fn review_ui(&mut self, ui: &mut Ui, tab: &Tab) -> bool {
        let review = self.review.as_ref().unwrap();
        let sending = review.target.is_some();
        let valid = review.target.is_none_or(|(id, revision)| {
            tab.id == id
                && tab.doc.revision() == revision
                && tab.doc.dirty()
                && tab.save.is_none()
                && tab.doc.capabilities().save
                && tab
                    .provider
                    .as_ref()
                    .is_some_and(|p| Arc::ptr_eq(p, &review.plan))
        });
        let plan = &review.plan;
        ui.horizontal_wrapped(|ui| {
            ui.heading(&plan.name);
            ui.label(mono(
                tr(match plan.access() {
                    Access::ReadOnly => "Lecture seule",
                    Access::FixedSize => "Taille fixe",
                    Access::Resizable => "Taille modifiable",
                }),
                colors().value,
            ));
        });
        if sending {
            if valid {
                ui.label(mono(
                    format!(
                        "{}  ·  {} → {} {}",
                        tab.title(),
                        tab.doc.saved().len(),
                        tab.doc.len(),
                        tr("octets")
                    ),
                    colors().text,
                ));
            } else {
                ui.colored_label(
                    colors().warning,
                    tr("Onglet ou données modifiés. Vérifiez à nouveau l’envoi."),
                );
            }
            ui.colored_label(colors().warning, tr("Écriture externe sans annulation"));
            ui.label(tr("La source sera relue avant et après l’envoi. Une erreur peut laisser des écritures partielles. Annuler dans l’éditeur ne les retire pas."));
        } else {
            ui.label(tr("L’ouverture lance uniquement les commandes de taille et de lecture. Ctrl+S permet de vérifier un futur envoi."));
        }
        ui.separator();
        for (i, cmd) in plan.calls().into_iter().enumerate() {
            if let Some(cmd) = cmd {
                ui.label(small(tr(LABELS[i])));
                ui.add(
                    Label::new(mono(
                        cmd.preview(),
                        if i < 2 || sending {
                            colors().text
                        } else {
                            colors().muted
                        },
                    ))
                    .wrap()
                    .selectable(true),
                );
            }
        }
        ui.separator();
        let mut back = false;
        let mut go = false;
        ui.horizontal_wrapped(|ui| {
            back = ui.button(tr("Retour")).clicked();
            go = ui
                .add_enabled(
                    valid,
                    Button::new(tr(if sending {
                        "Confirmer l’écriture"
                    } else {
                        "Lire dans un nouvel onglet"
                    })),
                )
                .clicked();
        });
        if back {
            self.review = None;
        }
        go && !back
    }
}
