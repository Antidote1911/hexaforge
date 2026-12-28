use super::*;
use crate::interface::say;
use crate::interface::tr;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub(super) enum Warnings {
    #[default]
    Show,
    Hide,
    Deny,
}
impl Warnings {
    pub(super) fn apply(
        self,
        source: &mut language::include::Expanded,
    ) -> Result<(), language::Error> {
        match self {
            Self::Show => Ok(()),
            Self::Hide => {
                source.warnings.clear();
                Ok(())
            }
            Self::Deny => source.deny_warnings(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
enum Automatic {
    #[default]
    Never,
    Error,
    Message,
    Always,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub(crate) struct Execution {
    pub(super) warnings: Warnings,
    output: Automatic,
    pub(super) return_target: bool,
    locate_error: bool,
    stop_auto: bool,
}

impl Default for Execution {
    fn default() -> Self {
        Self {
            warnings: Warnings::Show,
            output: Automatic::Never,
            return_target: true,
            locate_error: false,
            stop_auto: false,
        }
    }
}
impl Execution {
    pub(crate) fn show(&mut self, ui: &mut Ui) {
        ui.strong(tr("Préparation du modèle"));
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Avertissements #warning"));
            ui.selectable_value(&mut self.warnings, Warnings::Show, tr("Afficher"));
            ui.selectable_value(&mut self.warnings, Warnings::Hide, tr("Masquer"));
            ui.selectable_value(
                &mut self.warnings,
                Warnings::Deny,
                tr("Traiter comme erreurs"),
            );
        });
        ui.label(small(tr(
            "Les erreurs et les messages émis par Warning() pendant l’exécution restent visibles.",
        )));
        ui.add_space(5.);
        let roots = crate::locations::includes();
        ui.label(say!(
            "Dossiers d’inclusion · {} en plus du dossier du modèle" => "Include folders · {} in addition to the template folder",
            roots.len()
        ));
        for path in roots {
            let path = path.display().to_string();
            ui.add(Label::new(mono(&path, colors().muted)).truncate())
                .on_hover_text(path);
        }
        ui.label(small(tr("Modèles → Réglages donne accès aux dossiers d’inclusion et aux autorisations de lecture, d’écriture et d’appel natif.")));
        ui.separator();
        ui.strong(tr("À la fin de l’analyse"));
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Ouvrir la fenêtre de sortie"));
            let choices = [
                (Automatic::Never, tr("Manuellement")),
                (Automatic::Error, tr("En cas d’erreur")),
                (Automatic::Message, tr("Si le modèle émet un message")),
                (Automatic::Always, tr("Toujours")),
            ];
            ComboBox::from_id_salt("model-output-option")
                .width(240.)
                .selected_text(choices.iter().find(|c| c.0 == self.output).unwrap().1)
                .show_ui(ui, |ui| {
                    for (key, label) in choices {
                        ui.selectable_value(&mut self.output, key, label);
                    }
                });
        });
        ui.checkbox(
            &mut self.return_target,
            tr("Après une exécution réussie, revenir au document cible"),
        );
        ui.separator();
        ui.strong(tr("En cas d’erreur"));
        ui.checkbox(
            &mut self.locate_error,
            tr("Ouvrir la source à la ligne du diagnostic"),
        );
        ui.checkbox(
            &mut self.stop_auto,
            tr("Désactiver la relance automatique après une erreur"),
        );
        ui.label(small(tr("Seules les exécutions manuelles peuvent changer d’onglet. La console reste accessible dans le panneau Modèles.")));
    }
}

impl Runner {
    pub(super) fn show_after_success(&mut self, report: &Report) {
        let v = &report.variables;
        let message = !v.warnings.is_empty()
            || !v.output.warnings.is_empty()
            || !v.output.text.is_empty()
            || v.output.status.is_some()
            || !v.externals.is_empty();
        self.output_open |= self.visible
            && match self.settings.output {
                Automatic::Always => true,
                Automatic::Message => message,
                Automatic::Never | Automatic::Error => false,
            };
    }

    pub(super) fn after_error(&mut self, has_location: bool) {
        if self.settings.stop_auto {
            self.auto = false;
            self.pending = None;
        }
        if self.visible {
            self.output_open |= self.settings.output != Automatic::Never;
            if self.follow && self.settings.locate_error && has_location {
                self.diagnostic = self.target;
            }
        }
    }
}

impl App {
    pub(crate) fn follow_model_error(&mut self) {
        if let Some(id) = self.models.diagnostic.take()
            && let Some(i) = find(&self.tabs, Some(id))
            && let Err(e) = self.open_origin(i, true)
        {
            self.models
                .log(say!("Source du diagnostic indisponible · {e}" => "Diagnostic source unavailable · {e}"), true);
        }
    }
    pub(crate) fn model_output(&mut self, ctx: &Context, enabled: bool) {
        if !self.models.output_open {
            return;
        }
        let mut copy = false;
        let console = &mut self.models.console;
        let size = ctx.content_rect().size();
        crate::secondary::tool(
            ctx,
            Id::unique("model-output"),
            tr("Sortie des modèles"),
            &mut self.models.output_open,
            enabled,
            |window| {
                window
                    .resizable(true)
                    .default_size(vec2(620., 250.).min(size * 0.85))
                    .default_pos(pos2(32., (size.y - 344.).max(40.)))
            },
            |ui| {
                ui.horizontal_wrapped(|ui| {
                    copy = ui
                        .add_enabled(!console.is_empty(), Button::new(tr("Copier")))
                        .clicked();
                    if ui
                        .add_enabled(!console.is_empty(), Button::new(tr("Effacer")))
                        .clicked()
                    {
                        console.clear();
                    }
                    ui.label(small(format!("{} / 40 messages", console.len())));
                });
                ui.separator();
                ScrollArea::vertical()
                    .stick_to_bottom(true)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if console.is_empty() {
                            ui.label(small(tr("Aucun message.")));
                        }
                        for (text, error) in console.iter() {
                            ui.add(
                                Label::new(mono(
                                    text,
                                    if *error {
                                        colors().warning
                                    } else {
                                        colors().text
                                    },
                                ))
                                .wrap()
                                .selectable(true),
                            );
                        }
                    });
            },
        );
        if copy {
            let lines = console
                .iter()
                .map(|(text, _)| text.as_str())
                .collect::<Vec<_>>()
                .join("\n");
            if let Err(e) = self.clipboard.set_text(ctx, lines) {
                self.message = e.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn session(code: &str, options: Execution, manual: bool) -> App {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs[0].doc = Document::from_bytes(vec![1, 2], Access::Resizable);
        app.model_command(Command::New(Language::Template)).unwrap();
        app.tabs[1].doc = Document::from_bytes(code.as_bytes().to_vec(), Access::Resizable);
        app.models.settings = options;
        app.models.auto = true;
        app.models.launch(&mut app.tabs, manual).unwrap();
        super::super::tests::wait(&mut app, &ctx);
        app
    }
    #[test]
    fn old_preferences_keep_the_existing_behaviour_and_new_options_round_trip() {
        let options: crate::preferences::Options = serde_json::from_str("{}").unwrap();
        assert_eq!(options.execution, Execution::default());
        let custom = Execution {
            warnings: Warnings::Deny,
            output: Automatic::Message,
            return_target: false,
            locate_error: true,
            stop_auto: true,
        };
        let json = serde_json::to_string(&custom).unwrap();
        assert_eq!(serde_json::from_str::<Execution>(&json).unwrap(), custom);
    }
    #[test]
    fn hidden_preprocessor_messages_do_not_hide_runtime_warnings() {
        let app = session(
            "#warning \"compilation\"\nWarning(\"exécution\"); ubyte v;",
            Execution {
                warnings: Warnings::Hide,
                output: Automatic::Message,
                return_target: false,
                ..Default::default()
            },
            true,
        );
        assert!(app.models.output_open);
        assert_eq!(app.active, 1);
        assert!(app.tabs[0].structure.report().is_some());
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, err)| *err && s.contains("exécution"))
        );
        assert!(
            !app.models
                .console
                .iter()
                .any(|(s, _)| s.contains("compilation"))
        );
    }
    #[test]
    fn error_policy_preserves_include_locations_and_stops_before_execution() {
        let files = [("child.bt".into(), "\n#warning \"test\"\n".to_string())].into();
        let mut src =
            language::include::prepare("\n\n#include \"child.bt\"", &files, Language::Template)
                .unwrap();
        let error = Warnings::Deny.apply(&mut src).unwrap_err();
        assert_eq!(error.line, 3);
        assert_eq!(error.included, Some(("child.bt".into(), 2)));
        let app = session(
            "#warning \"stop\"\nAssert(0,\"too late\"); ubyte a;",
            Execution {
                warnings: Warnings::Deny,
                output: Automatic::Error,
                stop_auto: true,
                ..Default::default()
            },
            true,
        );
        assert!(app.models.output_open && !app.models.auto);
        assert_eq!(app.models.line, Some(1));
        assert!(app.models.console.back().unwrap().0.contains("stop"));
        assert!(app.tabs[0].structure.report().is_none());
    }
    #[test]
    fn error_navigation_requires_a_manual_run_and_jumps_only_once() {
        let options = Execution {
            locate_error: true,
            stop_auto: true,
            ..Default::default()
        };
        let mut app = session("ubyte a;\nAssert(0);", options, true);
        app.active = 0;
        app.follow_model_error();
        assert_eq!(app.active, 1);
        let t = &app.tabs[1];
        let range = t.cursor.selection(t.doc.len()).unwrap();
        assert_eq!(t.doc.snapshot().slice(range).unwrap(), b"Assert(0);");
        app.active = 0;
        app.follow_model_error();
        assert_eq!(app.active, 0);
        let mut app = session("ubyte a;\nAssert(0);", options, false);
        app.active = 0;
        app.follow_model_error();
        assert_eq!(app.active, 0);
        assert!(!app.models.auto);
    }
    #[test]
    fn automatic_window_conditions_ignore_the_runners_own_messages() {
        for (output, open) in [
            (Automatic::Never, false),
            (Automatic::Error, false),
            (Automatic::Message, false),
            (Automatic::Always, true),
        ] {
            let app = session(
                "ubyte v;",
                Execution {
                    output,
                    ..Default::default()
                },
                true,
            );
            assert_eq!(app.active, 0);
            assert_eq!(app.models.output_open, open);
        }
    }
}
