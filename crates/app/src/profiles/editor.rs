use super::Link;
use super::*;
use crate::interface::say;
use crate::interface::tr;
use eframe::egui::*;

fn choose(ui: &mut Ui, id: &str, value: &mut Choice, items: &[Profile]) {
    let label = match value {
        Choice::Automatic => tr("Automatique"),
        Choice::Global => tr("Réglages généraux"),
        Choice::Profile(n) => items
            .iter()
            .find(|p| p.id == *n)
            .map_or(tr("Automatique"), |p| p.name.as_str()),
    };
    ComboBox::from_id_salt(id)
        .width(191.)
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.selectable_value(value, Choice::Automatic, tr("Automatique"));
            ui.selectable_value(value, Choice::Global, tr("Réglages généraux"));
            for p in items {
                ui.selectable_value(value, Choice::Profile(p.id), &p.name);
            }
        });
}
fn override_rule<T>(ui: &mut Ui, title: &str, rule: &mut Option<T>, default: impl FnOnce() -> T) {
    let mut enabled = rule.is_some();
    if ui
        .checkbox(&mut enabled, RichText::new(title).strong())
        .changed()
    {
        *rule = enabled.then(default);
    }
}
fn typography(ui: &mut Ui, f: &mut DocumentFont) {
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Grille"));
        ui.add(DragValue::new(&mut f.grid).range(10..=28).suffix(" pt"));
        ui.label(tr("Texte"));
        ui.add(DragValue::new(&mut f.text).range(10..=28).suffix(" pt"));
        if ui.button(tr("Police…")).clicked()
            && let Some(path) = crate::locations::ProfileFont
                .dialog()
                .add_filter(tr("Police monospace"), &["ttf", "otf"])
                .pick_file()
        {
            f.path = Some(path);
        }
        if let Some(path) = &f.path {
            ui.label(small(
                path.file_name().unwrap_or_default().to_string_lossy(),
            ))
            .on_hover_text(path.display().to_string());
            if ui.button(tr("Retirer")).clicked() {
                f.path = None;
            }
        } else {
            ui.label(small(tr("Police intégrée")));
        }
    });
}
fn text_options(ui: &mut Ui, t: &mut super::Text) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut t.visible, false, tr("Grille"));
        ui.selectable_value(&mut t.visible, true, tr("Texte"));
        ui.separator();
        crate::encodings::chooser("encoding", 151., &t.encoding).show_ui(ui, |ui| {
            let cur = Encoding::ALL.into_iter().find(|e| e.name() == t.encoding);
            if let Some(e) = crate::encodings::menu(ui, cur, &Encoding::ALL) {
                t.encoding = e.name().to_owned();
            }
        });
        ComboBox::from_id_salt("syntax")
            .width(152.)
            .selected_text(t.syntax.map_or(tr("Syntaxe auto"), Syntax::name))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut t.syntax, None, tr("Syntaxe auto"));
                for s in Syntax::ALL {
                    ui.selectable_value(&mut t.syntax, Some(s), s.name());
                }
            });
        ui.add(DragValue::new(&mut t.tab).range(1..=64).prefix(tr("Tab. ")));
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut t.numbers, tr("Numéros de ligne"));
        ui.checkbox(&mut t.ruler, tr("Règle"));
        ui.checkbox(&mut t.wrap, tr("Renvoi à la ligne"));
        ui.checkbox(&mut t.whitespace, tr("Espaces visibles"));
    });
}
fn edit_rules(ui: &mut Ui, r: &mut Rules, base: &Rules, layout: LayoutOptions) {
    override_rule(ui, tr("Vue, encodage et syntaxe"), &mut r.text, || {
        base.text.clone().unwrap_or_default()
    });
    if let Some(t) = &mut r.text {
        text_options(ui, t);
    }
    ui.horizontal_wrapped(|ui| {
        override_rule(ui, tr("Grille et mini-carte"), &mut r.layout, || {
            base.layout.unwrap_or(layout)
        });
        if let Some(l) = &mut r.layout {
            let width = if l.columns == 0 {
                "Auto".into()
            } else {
                say!("{} octets" => "{} bytes", l.columns)
            };
            ui.menu_button(say!("Grille · {width}" => "Grid · {width}"), |ui| {
                l.menu(ui)
            });
            ui.checkbox(&mut l.map.enabled, tr("Mini-carte"));
            ui.menu_button("Options", |ui| l.map.menu(ui));
        }
    });
    override_rule(ui, tr("Règles de couleur"), &mut r.colors, || {
        base.colors.clone().unwrap_or_default()
    });
    if let Some(set) = &mut r.colors {
        ui.push_id("profile-colors", |ui| set.edit(ui));
    }
    override_rule(ui, tr("Police du document"), &mut r.look.font, || {
        base.look.font.clone().unwrap_or_default()
    });
    if let Some(f) = &mut r.look.font {
        typography(ui, f);
    }
    override_rule(ui, tr("Couleurs"), &mut r.look.palette, || {
        base.look.palette.unwrap_or(THEMES[0].1)
    });
    if let Some(c) = &mut r.look.palette {
        swatches(ui, c);
    }
    override_rule(
        ui,
        tr("À la création ou à l’ouverture"),
        &mut r.initial,
        || base.initial.clone().unwrap_or_default(),
    );
    if let Some(o) = &mut r.initial {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut o.locked, tr("Lecture seule"));
            ui.checkbox(&mut o.insert, tr("Insertion"));
            ui.checkbox(&mut o.big, "Big endian");
            ui.label("Base");
            ui.add(
                DragValue::new(&mut o.base)
                    .hexadecimal(8, false, true)
                    .prefix("0x"),
            );
        });
    }
}
impl Draft {
    fn add(&mut self, mut p: Profile) {
        if self.data.profiles.len() >= 64 {
            self.error = tr("Limite de 64 profils").into();
            return;
        }
        let stem = p.name.chars().take(55).collect::<String>();
        let mut i = 2;
        while self
            .data
            .profiles
            .iter()
            .any(|a| a.name.eq_ignore_ascii_case(&p.name))
        {
            p.name = format!("{stem} {i}");
            i += 1;
        }
        while self.data.get(self.data.next_id).is_some() {
            self.data.next_id = self.data.next_id.wrapping_add(1);
        }
        p.id = self.data.next_id;
        self.data.next_id = self.data.next_id.wrapping_add(1);
        p.mask.clear();
        self.selected = self.data.profiles.len();
        self.data.profiles.push(p);
    }
    fn remove(&mut self) {
        let old = self.data.profiles.remove(self.selected);
        for p in &mut self.data.profiles {
            if p.parent == Some(old.id) {
                p.parent = old.parent;
            }
        }
        for value in [&mut self.choice, &mut self.data.new] {
            if *value == Choice::Profile(old.id) {
                *value = Choice::Automatic;
            }
        }
        self.selected = self
            .selected
            .min(self.data.profiles.len().saturating_sub(1));
    }
    fn profiles(&mut self, ui: &mut Ui, layout: LayoutOptions) {
        ui.horizontal_wrapped(|ui| {
            let list = &self.data.profiles;
            ComboBox::from_id_salt("edit-profile")
                .width(196.)
                .selected_text(
                    list.get(self.selected)
                        .map_or(tr("Aucun profil"), |p| &p.name),
                )
                .show_ui(ui, |ui| {
                    for (i, p) in list.iter().enumerate() {
                        ui.selectable_value(&mut self.selected, i, &p.name);
                    }
                });
            let n = list.len();
            if ui.button(tr("Nouveau")).clicked() {
                self.add(Profile {
                    name: tr("Profil").into(),
                    ..Default::default()
                });
            }
            if ui
                .add_enabled(n > 0, Button::new(tr("Dupliquer")))
                .clicked()
            {
                self.add(self.data.profiles[self.selected].clone());
            }
            if ui
                .add_enabled(self.selected > 0, Button::new(tr("Haut")))
                .clicked()
            {
                self.data.profiles.swap(self.selected, self.selected - 1);
                self.selected -= 1;
            }
            if ui
                .add_enabled(self.selected + 1 < n, Button::new(tr("Bas")))
                .clicked()
            {
                self.data.profiles.swap(self.selected, self.selected + 1);
                self.selected += 1;
            }
            if ui
                .add_enabled(n > 0, Button::new(tr("Supprimer")))
                .clicked()
            {
                self.remove();
            }
        });
        let Some(p) = self.data.profiles.get(self.selected) else {
            return;
        };
        let mut parent = p.parent;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Nom"));
            ui.add(
                TextEdit::singleline(&mut self.data.profiles[self.selected].name)
                    .desired_width(191.),
            );
            ui.label(tr("Hérite de"));
            ComboBox::from_id_salt("parent")
                .width(176.)
                .selected_text(
                    parent
                        .and_then(|id| self.data.get(id))
                        .map_or(tr("Réglages généraux"), |p| &p.name),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut parent, None, tr("Réglages généraux"));
                    for (i, a) in self.data.profiles.iter().enumerate() {
                        if i != self.selected {
                            ui.selectable_value(&mut parent, Some(a.id), &a.name);
                        }
                    }
                });
            if ui.button(tr("Utiliser ici")).clicked() {
                self.choice = Choice::Profile(self.data.profiles[self.selected].id);
            }
        });
        let base = parent
            .and_then(|id| self.data.rules(id).ok())
            .unwrap_or_default();
        let p = &mut self.data.profiles[self.selected];
        p.parent = parent;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Masques"));
            ui.add(
                TextEdit::singleline(&mut p.mask)
                    .desired_width(243.)
                    .hint_text("*.txt ; journal-??.log"),
            );
            ui.label(small(tr("Le premier profil compatible est prioritaire.")));
        });
        ui.separator();
        ui.label(small(tr(
            "Les options décochées conservent les réglages hérités.",
        )));
        ui.push_id(p.id, |ui| edit_rules(ui, &mut p.rules, &base, layout));
    }
    fn memory(&mut self, ui: &mut Ui) -> Option<(Link, PathBuf)> {
        let k = &mut self.data.keep;
        ui.label(tr("À mémoriser par fichier"));
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut k.cursor, tr("Curseur"));
            ui.checkbox(&mut k.selection, tr("Sélection"));
            ui.checkbox(&mut k.profile, tr("Profil"));
            ui.checkbox(&mut k.syntax, tr("Vue texte et syntaxe"));
        });
        ui.label(small(tr("Jusqu’à 256 fichiers. Les chemins et les options sont enregistrés en clair dans profiles.json.")));
        ui.add_space(6.);
        let mut open = None;
        Grid::new("associations")
            .spacing(vec2(12., 7.))
            .show(ui, |ui| {
                for (key, enabled) in [
                    (Link::Project, &mut k.project),
                    (Link::Model, &mut k.model),
                    (Link::Script, &mut k.script),
                ] {
                    ui.checkbox(enabled, key.label());
                    let path = self.links.path(key);
                    let label = path
                        .as_ref()
                        .and_then(|p| p.file_name())
                        .map_or_else(|| tr("Aucun fichier").into(), |n| n.to_string_lossy());
                    ui.add_sized([224., 22.], Label::new(small(label)).truncate())
                        .on_hover_text(
                            path.as_ref()
                                .map_or_else(String::new, |p| p.display().to_string()),
                        );
                    if ui.button(tr("Choisir…")).clicked() {
                        let dlg = crate::locations::Association.dialog();
                        let dlg = match key {
                            Link::Project => {
                                dlg.add_filter(tr("Projet"), &["hfproj", "1pj", "1wk"])
                            }
                            Link::Model => dlg.add_filter(tr("Modèle"), &["bt", "pat", "hexpat"]),
                            Link::Script => dlg,
                        };
                        if let Some(p) = dlg.pick_file() {
                            *path = Some(p);
                            *enabled = true;
                        }
                    }
                    if ui
                        .add_enabled(path.is_some(), Button::new(tr("Ouvrir")))
                        .clicked()
                        && let Some(p) = path.clone()
                    {
                        open = Some((key, p));
                    }
                    if ui
                        .add_enabled(path.is_some(), Button::new(tr("Retirer")))
                        .clicked()
                    {
                        *path = None;
                    }
                    ui.end_row();
                }
            });
        ui.label(small(tr("Les liens s’ouvrent sur demande. Les scripts s’affichent comme texte. Aucun code n’est lancé.")));
        ui.separator();
        ui.horizontal(|ui| {
            let n = self.data.documents.len();
            ui.label(say!("{n} fichier(s) mémorisé(s)" => "Files remembered: {n}"));
            if ui
                .add_enabled(n != 0, Button::new(tr("Effacer la mémoire")))
                .clicked()
            {
                self.data.documents.clear();
            }
        });
        open
    }
}
impl App {
    pub fn suggest_links(&mut self) {
        let (p, m) = self.linked_paths(&self.tabs[self.active]);
        if let Some(d) = &mut self.profiles.draft {
            d.links.project = d.links.project.take().or(p);
            d.links.model = d.links.model.take().or(m);
        }
    }
    fn accept_profiles(&mut self, d: &mut Draft) -> io::Result<()> {
        d.data.normalize()?;
        for p in &d.data.profiles {
            if let Some(f) = &p.rules.look.font
                && self
                    .profiles
                    .data
                    .get(p.id)
                    .and_then(|p| p.rules.look.font.as_ref())
                    != Some(f)
            {
                f.check()?;
            }
        }
        if let Some(path) = &self.profiles.path {
            config::save(path, &d.data)?;
        }
        for t in &mut self.tabs {
            let mut choice = if t.id == d.tab {
                if t.profile.links.model != d.links.model {
                    t.profile.model_tab = None;
                }
                t.profile.links = d.links.clone();
                d.choice
            } else {
                t.profile.choice
            };
            t.profile.links.restrict(&d.data.keep);
            if matches!(choice,Choice::Profile(id) if d.data.get(id).is_none()) {
                choice = Choice::Automatic;
            }
            let next = d.data.resolve(choice, t);
            let before = t
                .profile
                .id
                .and_then(|id| self.profiles.data.rules(id).ok());
            let after = next.and_then(|id| d.data.rules(id).ok());
            if t.profile.choice != choice || t.profile.id != next || before != after {
                d.data.apply(t, choice, false)?;
            }
        }
        self.profiles.data = std::mem::take(&mut d.data);
        Ok(())
    }
    pub fn profile_modal(&mut self, ctx: &Context) {
        let Some(mut d) = self.profiles.draft.take() else {
            return;
        };
        let mut accept = false;
        let mut cancel = false;
        let mut open = None;
        let rect = ctx.content_rect();
        let result = crate::secondary::modal(
            ctx,
            Id::unique("file-profile"),
            "Éditer en tant que",
            |ui| {
                ui.set_width((rect.width() - 66.).clamp(345., 704.));
                ui.horizontal_wrapped(|ui| {
                    ui.heading(tr("Éditer en tant que"));
                    if let Some(t) = self.tabs.iter().find(|t| t.id == d.tab) {
                        ui.label(mono(t.title(), colors().accent));
                    }
                });
                ui.separator();
                ScrollArea::both()
                    .max_height((rect.height() - 170.).clamp(165., 665.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(tr("Ce document"));
                            choose(ui, "current", &mut d.choice, &d.data.profiles);
                            ui.label(tr("Nouveaux documents"));
                            choose(ui, "new", &mut d.data.new, &d.data.profiles);
                        });
                        ui.add_space(6.);
                        ui.horizontal_wrapped(|ui| {
                            ui.selectable_value(&mut d.page, 0, tr("Profils de fichier"));
                            ui.selectable_value(&mut d.page, 1, tr("Mémoire et associations"));
                        });
                        ui.separator();
                        if d.page == 0 {
                            d.profiles(ui, self.layout);
                        } else {
                            open = d.memory(ui);
                        }
                    });
                ui.separator();
                if !d.error.is_empty() {
                    ui.colored_label(colors().warning, &d.error);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    accept = ui
                        .add(Button::new(tr("Appliquer")).fill(colors().selection))
                        .clicked();
                    cancel = ui.button(tr("Annuler")).clicked();
                });
            },
        );
        if accept || open.is_some() {
            match self.accept_profiles(&mut d) {
                Ok(()) => {
                    if let Some((kind, path)) = open
                        && let Err(e) = self.open_link(kind, path, d.tab)
                    {
                        self.message = e.to_string();
                    }
                    ctx.request_repaint();
                    return;
                }
                Err(e) => d.error = e.to_string(),
            }
        } else if cancel || result.should_close() {
            return;
        }
        self.profiles.draft = Some(d);
    }
}
