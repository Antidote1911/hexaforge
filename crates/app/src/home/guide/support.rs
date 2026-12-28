//! Local draft with no access to tabs, file paths, the journal or application
//! settings. Only a fixed destination can be passed to the desktop browser.
use super::*;
use crate::interface::tr;
use crate::job::Job;
use std::fmt::Write as _;

const ISSUES: &str = "https://github.com/Antidote1911/hexaforge/issues";
const FORUM: &str = "https://github.com/orgs/community/discussions";

#[derive(Default)]
struct Draft {
    title: String,
    steps: String,
    expected: String,
    actual: String,
    platform: bool,
}

impl Draft {
    fn markdown(&self) -> String {
        let mut text = String::new();
        if !self.title.trim().is_empty() {
            let _ = writeln!(text, "# {}\n", self.title.trim());
        }
        for (name, value) in [
            (tr("Étapes pour reproduire"), &self.steps),
            (tr("Résultat attendu"), &self.expected),
            (tr("Résultat obtenu"), &self.actual),
        ] {
            if !value.trim().is_empty() {
                let _ = writeln!(text, "## {}\n\n{}\n", tr(name), value.trim());
            }
        }
        if self.platform {
            let _ = writeln!(
                text,
                "HexaForge {} · {} · {}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            );
        }
        text
    }
    fn edit(&mut self, ui: &mut Ui) {
        ui.label(tr("Résumé"));
        ui.add(
            TextEdit::singleline(&mut self.title)
                .char_limit(180)
                .desired_width(f32::INFINITY),
        );
        for (label, field, rows) in [
            (tr("Étapes pour reproduire"), &mut self.steps, 4),
            (tr("Résultat attendu"), &mut self.expected, 2),
            (tr("Résultat obtenu"), &mut self.actual, 2),
        ] {
            ui.label(tr(label));
            ui.add(
                TextEdit::multiline(field)
                    .char_limit(8192)
                    .desired_rows(rows)
                    .desired_width(f32::INFINITY),
            );
        }
        ui.checkbox(
            &mut self.platform,
            tr("Inclure la version, le système et l’architecture"),
        );
    }
    fn preview(&self, ui: &mut Ui) {
        let text = self.markdown();
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Aperçu Markdown"));
            if ui
                .add_enabled(!text.is_empty(), Button::new(tr("Copier le signalement")))
                .clicked()
            {
                ui.ctx().copy_text(text.clone());
            }
        });
        if text.is_empty() {
            ui.label(small(tr("La fiche apparaîtra ici pendant la saisie.")));
        } else {
            ui.add(
                Label::new(RichText::new(text).monospace().color(colors().value))
                    .wrap()
                    .selectable(true),
            );
        }
    }
}

#[derive(Default)]
pub(super) struct Support {
    draft: Draft,
    opening: Option<Job<bool>>,
    failed: bool,
}

impl Support {
    fn link(&mut self, ui: &mut Ui, online: bool, label: &'static str, url: &'static str) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr(label));
            ui.add(
                Label::new(mono(url, colors().value))
                    .wrap()
                    .selectable(true),
            );
            if ui.small_button(tr("Copier le lien")).clicked() {
                ui.ctx().copy_text(url.to_owned());
            }
            if ui
                .add_enabled(
                    online && self.opening.is_none(),
                    Button::new(tr("Ouvrir dans le navigateur")),
                )
                .clicked()
            {
                self.failed = false;
                self.opening = Some(Job::spawn(move |_| {
                    crate::documents::open_with_system(url.as_ref())
                }));
            }
        });
    }

    pub(super) fn show(&mut self, ui: &mut Ui, height: f32, online: bool) {
        if let Some(result) = Job::poll(&mut self.opening) {
            self.failed = !matches!(result, Ok(true));
        }
        if self.opening.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        ScrollArea::vertical().id_salt("support").max_height(height).auto_shrink([false,false]).show(ui, |ui| {
            ui.heading(tr("Assistance et signalements"));
            ui.label(tr("Pour une question sur HexaForge, consultez les tickets du projet. Le forum concerne l’utilisation de GitHub."));
            self.link(ui,online,tr("Tickets HexaForge"),ISSUES);
            self.link(ui,online,tr("Forum GitHub"),FORUM);
            if !online {
                ui.label(small(tr("Mode hors ligne. Vous pouvez copier les liens ou activer les services en ligne dans les préférences.")));
            }
            if self.failed {
                ui.colored_label(colors().warning,tr("Impossible d’ouvrir le navigateur."));
            }
            ui.separator();
            ui.strong(tr("Préparer un signalement"));
            ui.label(tr("Le brouillon est effacé à la fermeture de l’aide. Aucun document, chemin ou journal n’est joint."));
            ui.label(small(tr("Relisez le texte, copiez-le puis collez-le dans un ticket. L’ouverture du navigateur transmet uniquement l’adresse affichée.")));
            ui.add_space(7.);
            if ui.available_width() > 610. {
                ui.columns(2, |cols| {
                    self.draft.edit(&mut cols[0]);
                    self.draft.preview(&mut cols[1]);
                });
            } else {
                self.draft.edit(ui);
                ui.separator();
                self.draft.preview(ui);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_only_contains_explicit_input_and_optional_platform() {
        let mut d = Draft::default();
        assert_eq!(d.markdown(), "");
        d.title = "Barre de titre".into();
        d.steps = "Ouvrir une vue\nChanger d’écran".into();
        d.actual = "Texte coupé".into();
        let base = d.markdown();
        assert!(base.starts_with("# Barre de titre\n\n"));
        assert!(base.contains("Ouvrir une vue\nChanger d’écran"));
        assert!(base.contains("Texte coupé"));
        assert!(!base.contains("HexaForge"));
        d.platform = true;
        assert_eq!(
            d.markdown(),
            format!(
                "{base}HexaForge {} · {} · {}\n",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            )
        );
        d.platform = false;
        assert_eq!(d.markdown(), base);
    }
    #[test]
    fn browser_targets_are_fixed_and_never_contain_query_parameters() {
        for target in [ISSUES, FORUM] {
            assert!(target.starts_with("https://github.com/"));
            assert!(!target.contains(['?', '#', '@']));
        }
    }
}
