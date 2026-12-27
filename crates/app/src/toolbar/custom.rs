use super::{menus::Menus, *};
use crate::{config, shortcuts::Keys};
use std::collections::BTreeSet;

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Configuration {
    #[serde(flatten)]
    pub(super) primary: Preferences,
    #[serde(default)]
    pub(super) additional: Vec<Preferences>,
    #[serde(default)]
    pub(super) menus: Menus,
}
impl Configuration {
    pub(super) fn bars(&self) -> impl Iterator<Item = &Preferences> {
        std::iter::once(&self.primary).chain(&self.additional)
    }
    pub(super) fn bars_mut(&mut self) -> impl Iterator<Item = &mut Preferences> {
        std::iter::once(&mut self.primary).chain(&mut self.additional)
    }
    fn at(&mut self, i: usize) -> &mut Preferences {
        if i == 0 {
            &mut self.primary
        } else {
            &mut self.additional[i - 1]
        }
    }
    pub fn load(path: &Path) -> io::Result<Self> {
        let mut prefs: Self = config::load(path)?;
        prefs.normalize()?;
        Ok(prefs)
    }
    pub(crate) fn normalize(&mut self) -> io::Result<()> {
        for p in self.bars_mut() {
            p.normalize();
        }
        self.validate()
    }
    fn validate(&self) -> io::Result<()> {
        let mut names = BTreeSet::new();
        for p in self.bars() {
            if p.name.trim().is_empty() || !names.insert(p.name.trim().to_lowercase()) {
                return Err(io::Error::other("Chaque barre doit avoir un nom distinct"));
            }
        }
        self.menus.validate()
    }
    fn remove(&mut self, i: usize) {
        if i == 0 {
            self.primary = self.additional.remove(0);
        } else {
            self.additional.remove(i - 1);
        }
    }
    fn swap(&mut self, a: usize, b: usize) {
        if a == 0 || b == 0 {
            std::mem::swap(&mut self.primary, &mut self.additional[a.max(b) - 1]);
        } else {
            self.additional.swap(a - 1, b - 1);
        }
    }
    fn append(&mut self, copy: Option<usize>) -> usize {
        let mut bar = match copy {
            None => {
                let mut bar = Preferences::default();
                for b in &mut bar.buttons {
                    b.show = false;
                }
                bar
            }
            Some(i) => self.at(i).clone(),
        };
        let mut num = 2;
        loop {
            let name = format!("Barre {num}");
            if self.bars().all(|b| !b.name.eq_ignore_ascii_case(&name)) {
                bar.name = name;
                break;
            }
            num += 1;
        }
        self.additional.push(bar);
        self.additional.len()
    }
}
pub(super) struct Draft {
    pub settings: Configuration,
    bar: usize,
    menus: bool,
    menu: usize,
    filter: String,
}
impl Draft {
    pub fn new(settings: Configuration, bar: usize) -> Self {
        Self {
            settings,
            bar,
            menus: false,
            menu: 0,
            filter: String::new(),
        }
    }
    fn bars(&mut self, ui: &mut Ui, keys: &Keys, height: f32) {
        let s = &mut self.settings;
        let i = &mut self.bar;
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("toolbars")
                .width(151.)
                .selected_text(&s.at(*i).name)
                .show_ui(ui, |ui| {
                    for (j, p) in s.bars().enumerate() {
                        ui.selectable_value(i, j, &p.name);
                    }
                });
            if ui.button("Nouvelle").clicked() {
                *i = s.append(None);
                self.filter.clear();
            }
            if ui.button("Dupliquer").clicked() {
                *i = s.append(Some(*i));
            }
            if ui.add_enabled(*i > 0, Button::new("Haut")).clicked() {
                s.swap(*i, *i - 1);
                *i -= 1;
            }
            if ui
                .add_enabled(*i < s.additional.len(), Button::new("Bas"))
                .clicked()
            {
                s.swap(*i, *i + 1);
                *i += 1;
            }
            if ui
                .add_enabled(!s.additional.is_empty(), Button::new("Supprimer"))
                .clicked()
            {
                s.remove(*i);
                *i = (*i).min(s.additional.len());
            }
        });
        let p = s.at(*i);
        ui.horizontal_wrapped(|ui| {
            ui.label(small("Nom"));
            ui.add(
                TextEdit::singleline(&mut p.name)
                    .char_limit(48)
                    .desired_width(174.),
            );
            ui.checkbox(&mut p.visible, "Afficher");
            ui.separator();
            ui.label(small("Icônes"));
            for size in [16, 18, 22] {
                ui.selectable_value(&mut p.size, size, size.to_string());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut p.labels, false, "Icônes seules");
            ui.selectable_value(&mut p.labels, true, "Icônes et texte");
            ui.separator();
            ui.add(
                TextEdit::singleline(&mut self.filter)
                    .desired_width(175.)
                    .hint_text("Filtrer les commandes"),
            );
            if ui.button("Effacer").clicked() {
                self.filter.clear();
            }
        });
        ui.label(small(
            "Cochez les boutons à afficher. Déplacez-les par la poignée ou avec les flèches.",
        ));
        ui.separator();
        ScrollArea::vertical()
            .id_salt(("commands", *i, &self.filter))
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                command_list(ui, p, keys, &self.filter);
            });
    }
}
impl Toolbar {
    pub fn modal(&mut self, ctx: &Context, keys: &Keys) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut apply = false;
        let mut cancel = false;
        let result = crate::secondary::modal(
            ctx,
            Id::unique("customize-toolbar"),
            "Personnaliser la barre d’outils",
            |ui| {
                ui.set_width(648f32.min((ctx.content_rect().width() - 48.).max(330.)));
                ui.horizontal_wrapped(|ui| {
                    ui.heading("Personnaliser");
                    ui.separator();
                    ui.selectable_value(&mut draft.menus, false, "Barres d’outils");
                    ui.selectable_value(&mut draft.menus, true, "Menus et clic droit");
                });
                ui.separator();
                let height = (ctx.content_rect().height() - 347.).clamp(90., 380.);
                if draft.menus {
                    draft.settings.menus.edit(ui, &mut draft.menu, keys, height);
                } else {
                    draft.bars(ui, keys, height);
                }
                ui.separator();
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                ui.horizontal(|ui| {
                    if draft.menus {
                        if ui.button("Menus par défaut").clicked() {
                            draft.settings.menus = Default::default();
                            draft.menu = 0;
                        }
                    } else if ui.button("Réinitialiser la barre").clicked() {
                        let p = draft.settings.at(draft.bar);
                        *p = Preferences {
                            name: p.name.clone(),
                            ..Default::default()
                        };
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        apply = ui
                            .add(Button::new("Appliquer").fill(colors().selection))
                            .clicked();
                        cancel = ui.button("Annuler").clicked();
                    });
                });
            },
        );
        if cancel || result.should_close() {
            return;
        }
        if apply {
            let result = draft.settings.validate().and_then(|_| {
                let path = self
                    .path
                    .as_deref()
                    .ok_or_else(|| io::Error::other("Dossier de configuration introuvable"))?;
                config::save(path, &draft.settings)
            });
            match result {
                Ok(()) => {
                    self.settings = draft.settings;
                    ctx.request_repaint();
                    return;
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        self.draft = Some(draft);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migrate_original_toolbar_and_persist_new_bars() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("toolbar.json");
        let primary = Preferences {
            size: 22,
            labels: true,
            ..Default::default()
        };
        primary.save(&path)?;
        let mut current = Configuration::load(&path)?;
        assert_eq!(current.primary, primary);
        let blank = current.append(None);
        assert!(current.at(blank).buttons.iter().all(|b| !b.show));
        assert!(!current.at(blank).labels);
        let copy = current.append(Some(0));
        current.at(copy).name = "Outils".into();
        current.at(copy).visible = false;
        current.swap(0, copy);
        current.remove(blank);
        config::save(&path, &current)?;
        let again = Configuration::load(&path)?;
        assert_eq!(again, current);
        assert_eq!(again.primary.name, "Outils");
        assert_eq!(again.additional[0], primary);
        Ok(())
    }
    #[test]
    fn normalized_names_must_be_unique() {
        let mut c = Configuration::default();
        c.append(None);
        c.additional[0].name = "  PRINCIPALE ".into();
        assert!(c.validate().is_err());
    }
}
