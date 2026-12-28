use super::{Kind, MAX_ROOTS, Rule, STATE, Settings, Start};
use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use std::path::PathBuf;

pub(crate) fn folder(ui: &mut Ui, title: &str, path: &mut Option<PathBuf>, default: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_sized([142., 24.], Label::new(title).halign(Align::Min));
        if ui.button(tr("Choisir…")).clicked() {
            let mut dialog = Kind::Directory.dialog().set_title(title);
            if let Some(p) = &path {
                dialog = dialog.set_directory(p);
            }
            if let Some(dir) = dialog.pick_folder() {
                *path = Some(dir);
            }
        }
        if ui
            .add_enabled(path.is_some(), Button::new(tr("Rétablir")))
            .clicked()
        {
            *path = None;
        }
        let name = path
            .as_ref()
            .map_or_else(|| default.to_owned(), |p| p.display().to_string());
        ui.add(Label::new(small(&name)).truncate())
            .on_hover_text(name);
    });
}

fn roots(ui: &mut Ui, name: &str, paths: &mut Vec<PathBuf>, hint: &str) {
    ui.horizontal(|ui| {
        ui.strong(name);
        ui.label(small(format!("{} / {MAX_ROOTS}", paths.len())));
        if ui
            .add_enabled(paths.len() < MAX_ROOTS, Button::new(tr("Ajouter…")))
            .clicked()
            && let Some(path) = Kind::Directory.dialog().set_title(name).pick_folder()
            && !paths.contains(&path)
        {
            paths.push(path);
        }
    });
    ui.label(small(hint));
    let mut change = None;
    for (i, p) in paths.iter().enumerate() {
        ui.horizontal(|ui| {
            if ui
                .add_enabled(i > 0, Button::new("↑"))
                .on_hover_text(tr("Monter"))
                .clicked()
            {
                change = Some((i, Some(i - 1)));
            }
            if ui
                .add_enabled(i + 1 < paths.len(), Button::new("↓"))
                .on_hover_text(tr("Descendre"))
                .clicked()
            {
                change = Some((i, Some(i + 1)));
            }
            if ui.small_button(tr("Retirer")).clicked() {
                change = Some((i, None));
            }
            let name = p.display().to_string();
            ui.add(Label::new(mono(&name, colors().text)).truncate())
                .on_hover_text(name);
        });
    }
    if let Some((i, to)) = change {
        if let Some(j) = to {
            paths.swap(i, j);
        } else {
            paths.remove(i);
        }
    }
}

impl Settings {
    pub fn paths(&mut self, ui: &mut Ui) {
        folder(
            ui,
            tr("Travail"),
            &mut self.working,
            tr("Dossier proposé par le système"),
        );
        ui.separator();
        roots(
            ui,
            tr("Inclusions de modèles"),
            &mut self.includes,
            tr("Le dossier du modèle est prioritaire. Chaque lecture exige votre autorisation."),
        );
        ui.separator();
        roots(
            ui,
            tr("Dossiers de ressources"),
            &mut self.resources,
            tr(
                "HexaForge recherche aussi les modèles .bt, .pat et .hexpat dans ces dossiers et leurs sous-dossiers models.",
            ),
        );
    }
}

impl Start {
    fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatique",
            Self::Working => tr("Dossier de travail"),
            Self::Document => "Document actif",
            Self::Project => tr("Projet actif"),
            Self::Last => tr("Dernier dossier utilisé"),
            Self::Fixed => tr("Dossier fixe"),
            Self::System => tr("Choix du système"),
        }
    }
}

#[derive(Default)]
pub(crate) struct Dialogs {
    filter: String,
    custom: bool,
}
impl Dialogs {
    pub fn show(&mut self, ui: &mut Ui, settings: &mut Settings) {
        ui.horizontal_wrapped(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .hint_text(tr("Filtrer les dialogues…"))
                    .desired_width(214.),
            );
            ui.checkbox(&mut self.custom, tr("Personnalisés"));
            if ui.button(tr("Tout rétablir")).clicked() {
                settings.dialogs.clear();
            }
        });
        ui.label(small(tr("Automatique privilégie le dossier suggéré par la commande, puis celui de travail. Seul « Dernier dossier utilisé » mémorise un chemin après validation.")));
        ui.separator();
        let needle = self.filter.to_lowercase();
        let mut count = 0;
        for &kind in Kind::ALL {
            if !kind.label().to_lowercase().contains(needle.trim())
                || self.custom && !settings.dialogs.contains_key(&kind)
            {
                continue;
            }
            count += 1;
            let mut rule = settings.dialogs.get(&kind).cloned().unwrap_or_default();
            ui.push_id(kind.label(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.add_sized(
                        [250., 25.],
                        Label::new(kind.label()).halign(Align::Min).truncate(),
                    )
                    .on_hover_text(kind.label());
                    ComboBox::from_id_salt("start")
                        .width(176.)
                        .selected_text(rule.start.label())
                        .show_ui(ui, |ui| {
                            for start in [
                                Start::Automatic,
                                Start::Working,
                                Start::Document,
                                Start::Project,
                                Start::Last,
                                Start::Fixed,
                                Start::System,
                            ] {
                                if ui
                                    .selectable_value(&mut rule.start, start, start.label())
                                    .changed()
                                {
                                    rule.folder = None;
                                }
                            }
                        });
                    if rule.start == Start::Fixed
                        && ui.button(tr("Choisir…")).clicked()
                        && let Some(path) = Kind::Directory
                            .dialog()
                            .set_title(kind.label())
                            .pick_folder()
                    {
                        rule.folder = Some(path);
                    }
                    if rule.start != Start::Automatic && ui.small_button(tr("Rétablir")).clicked()
                    {
                        rule = Rule::default();
                    }
                });
                if rule.start == Start::Automatic {
                    settings.dialogs.remove(&kind);
                } else {
                    let fixed = rule.start == Start::Fixed;
                    settings.dialogs.insert(kind, rule);
                    if fixed && settings.dialogs[&kind].folder.is_none() {
                        ui.colored_label(colors().warning, tr("Choisissez le dossier initial."));
                    } else if settings.dialogs[&kind].start != Start::System {
                        let suggested = STATE.with_borrow(|s| {
                            settings
                                .candidates(kind, &s.context, None)
                                .next()
                                .map(PathBuf::from)
                        });
                        let name = suggested.map_or_else(
                            || tr("Dossier de la commande ou du système").into(),
                            |d| d.display().to_string(),
                        );
                        ui.add(Label::new(small(&name)).truncate())
                            .on_hover_text(name);
                    }
                }
            });
        }
        if count == 0 {
            ui.label(small(tr("Aucun dialogue correspondant")));
        }
    }
}
