use super::*;
use crate::{interface::tr, theme::*};
use eframe::egui::*;
use hexaforge_core::comparison::merge::{Choice, Merge};

pub(super) enum Response {
    Stay,
    Back,
    Prepare(Plan),
}
pub(super) struct Review {
    id: usize,
    version: usize,
    filename: String,
    installed: String,
    candidate: String,
    package: Merge,
    previous: Option<(String, Merge)>,
    choices: Vec<Option<Choice>>,
    history: bool,
    block: usize,
    error: String,
}

fn text(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|_| invalid(tr("La fusion exige des fichiers texte UTF-8")))
}

impl Review {
    pub fn load(data: &Contents, id: usize, version: usize) -> io::Result<Self> {
        let row = &data.rows[id];
        let key = &row.entry.key;
        let release = &row.entry.releases[version];
        if !row.local.allows(Action::Merge, release)
            || Local::inspect(&data.roots, &row.entry) != row.local
        {
            return Err(invalid(tr("État local modifié, actualisez la liste")));
        }
        let current = row.local.receipt.current.as_ref().unwrap();
        let limit = key.kind.limit();
        let dir = data.roots.folder(key, false)?;
        let mut original = current.clone();
        if let Some(base) = original.base.take() {
            original.hash = base;
        }
        let base = text(store::pristine(&dir, &original, limit)?)?;
        let bytes = read_file(row.local.file.as_deref().unwrap(), limit)?;
        if Some(digest(&bytes, Algorithm::Sha256)?) != row.local.sha256 {
            return Err(invalid(tr("Le fichier local vient de changer")));
        }
        let local = text(bytes)?;
        let incoming = text(release.read(key.kind)?)?;
        let package = Merge::compare(&base, &local, &incoming)?;
        let choices = package.changes().iter().map(|b| b.automatic).collect();
        let previous = if let Some(prev) = &row.local.receipt.previous {
            let old = text(store::pristine(&dir, prev, limit)?)?;
            Some((
                prev.version.clone(),
                Merge::compare(&old, &local, &incoming)?,
            ))
        } else {
            None
        };
        let block = package
            .changes()
            .iter()
            .position(|c| c.automatic.is_none())
            .unwrap_or_default();
        Ok(Self {
            id,
            version,
            filename: key.filename.clone(),
            installed: current.version.clone(),
            candidate: release.info.version.clone(),
            package,
            previous,
            choices,
            history: false,
            block,
            error: String::new(),
        })
    }

    pub(super) fn plan(&self, action: Action) -> io::Result<Plan> {
        let merged = if action == Action::Merge {
            let result = self.package.resolve(&self.choices)?;
            if result.is_empty() {
                return Err(invalid(tr("Le fichier fusionné serait vide")));
            }
            Some(Arc::from(result))
        } else {
            None
        };
        Ok(Plan {
            action,
            items: vec![(self.id, self.version)],
            merged,
        })
    }

    pub fn show(&mut self, ui: &mut Ui) -> Response {
        let mut response = Response::Stay;
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Conserver le fichier local")).clicked() {
                response = Response::Back;
            }
            ui.heading(&self.filename);
            if let Some((version, _)) = &self.previous {
                if ui
                    .selectable_value(&mut self.history, false, tr("Version installée"))
                    .clicked()
                {
                    self.block = 0;
                }
                if ui
                    .selectable_value(
                        &mut self.history,
                        true,
                        format!("{} {version}", tr("Version précédente")),
                    )
                    .clicked()
                {
                    self.block = 0;
                }
            }
        });
        let (base, merge) = match (&self.previous, self.history) {
            (Some((version, previous)), true) => (version, previous),
            _ => (&self.installed, &self.package),
        };
        let changes = merge.changes();
        self.block = self.block.min(changes.len().saturating_sub(1));
        let conflicts = self.choices.iter().filter(|v| v.is_none()).count();
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.block > 0, Button::new("◀")).clicked() {
                self.block -= 1;
            }
            ui.label(format!(
                "{} / {}",
                usize::from(!changes.is_empty()) + self.block,
                changes.len()
            ));
            if ui
                .add_enabled(self.block + 1 < changes.len(), Button::new("▶"))
                .clicked()
            {
                self.block += 1;
            }
            if let Some(c) = changes.get(self.block) {
                let first = c.lines.start + 1;
                ui.label(small(if c.lines.is_empty() {
                    format!("{} {first}", tr("Insertion avant la ligne"))
                } else {
                    format!("{} {first}–{}", tr("Lignes"), c.lines.end)
                }));
            }
            if !self.history && conflicts > 0 {
                ui.colored_label(
                    colors().warning,
                    format!("{} · {conflicts}", tr("Conflits à résoudre")),
                );
                if ui.button(tr("Conflit suivant")).clicked() {
                    let n = self.choices.len();
                    self.block = (1..=n)
                        .map(|k| (self.block + k) % n)
                        .find(|&i| self.choices[i].is_none())
                        .unwrap();
                }
            }
        });
        ui.separator();
        if let Some(change) = changes.get(self.block) {
            let size = (ui.available_height() - 136.).max(95.);
            let id = (self.block, self.history);
            ui.columns(3, |cols| {
                for (i, (title, code, tint)) in [
                    (
                        format!(
                            "{} {base}",
                            tr(if self.history { "Précédente" } else { "Base" })
                        ),
                        &change.base,
                        colors().muted,
                    ),
                    (
                        tr("Fichier local").to_owned(),
                        &change.local,
                        colors().accent,
                    ),
                    (
                        format!("{} {}", tr("Dépôt"), self.candidate),
                        &change.incoming,
                        colors().value,
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let col = &mut cols[i];
                    col.colored_label(tint, title);
                    Frame::new()
                        .fill(colors().background)
                        .corner_radius(4.)
                        .inner_margin(6.)
                        .show(col, |ui| {
                            ScrollArea::both()
                                .id_salt(("side", id, i))
                                .max_height(size)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if code.is_empty() {
                                        ui.label(small(tr("Vide")));
                                    } else {
                                        ui.add(
                                            Label::new(mono(code, colors().text))
                                                .extend()
                                                .selectable(true),
                                        );
                                    }
                                });
                        });
                }
            });
            if !self.history {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr(if change.automatic.is_none() {
                        "Conflit"
                    } else {
                        "Résultat du bloc"
                    }));
                    for (choice, title) in [
                        (Choice::Local, "Local"),
                        (Choice::Incoming, tr("Dépôt")),
                        (Choice::Base, "Base"),
                        (Choice::Both, tr("Local puis dépôt")),
                    ] {
                        ui.selectable_value(&mut self.choices[self.block], Some(choice), tr(title));
                    }
                    if ui.button(tr("Réinitialiser")).clicked() {
                        self.choices[self.block] = change.automatic;
                    }
                });
            }
        } else {
            ui.label(tr("Les trois fichiers sont identiques."));
        }
        ui.separator();
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        let mut action = None;
        ui.horizontal_wrapped(|ui| {
            if self.history {
                if ui.button(tr("Restaurer")).clicked() {
                    action = Some(Action::Restore);
                }
            } else {
                if ui
                    .add_enabled(
                        conflicts == 0 && !changes.is_empty(),
                        Button::new(tr(Action::Merge.label())),
                    )
                    .clicked()
                {
                    action = Some(Action::Merge);
                }
                if !changes.is_empty() && ui.button(tr(Action::Replace.label())).clicked() {
                    action = Some(Action::Replace);
                }
            }
        });
        ui.label(small(tr("Le fichier local sera sauvegardé avant toute modification. La confirmation affiche la destination.")));
        if let Some(action) = action {
            match self.plan(action) {
                Ok(plan) => response = Response::Prepare(plan),
                Err(e) => self.error = e.to_string(),
            }
        }
        response
    }
}
