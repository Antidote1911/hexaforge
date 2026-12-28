use super::layout::{Drag, Sort};
use super::{Command, Folder, Projects, Section, Session, storage};
use crate::icons::Icon;
use crate::interface::say;
use crate::interface::tr;
use crate::{
    Action, Tab,
    bookmarks::Store,
    preferences::{Files, Recent},
    theme::*,
};
use eframe::egui::*;
use std::path::{Path, PathBuf};

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn icon(cmd: &Command) -> Icon {
    use crate::Action;
    Icon::Command(match cmd {
        Command::Save | Command::SaveLayout => Action::Save,
        Command::SaveAs => Action::SaveAs,
        Command::Bundle | Command::Export010(_) => Action::ExportAs,
        Command::Close(_) => Action::Close,
        Command::ClearRecent => Action::Clear,
        Command::Detach(_) | Command::Detached => Action::OpenRange,
        Command::EditDefinition => Action::ProfileSettings,
        Command::ExplorerOptions => Action::Settings,
        Command::AddCurrent | Command::AddAll | Command::AddFiles | Command::AddPath(_) => {
            Action::New
        }
        Command::Favorite(_) => Action::Bookmark,
        Command::CopySource(_) => Action::Copy,
        Command::Replace(_) => Action::Replace,
        Command::Open(_)
        | Command::Folder(_)
        | Command::ManageFiles
        | Command::ApplyView(_)
        | Command::View(_)
        | Command::File(_)
        | Command::Tab(_) => Action::Open,
    })
}
fn choice(ui: &mut Ui, out: &mut Option<Command>, label: &str, cmd: Command) {
    if ui.button((icon(&cmd).atom(), label)).clicked() {
        *out = Some(cmd);
        ui.close();
    }
}
pub(super) fn project_menu(ui: &mut Ui, out: &mut Option<Command>, named: bool) {
    if named {
        choice(
            ui,
            out,
            tr("Ajouter le fichier courant"),
            Command::AddCurrent,
        );
    }
    choice(
        ui,
        out,
        tr("Ajouter tous les fichiers ouverts"),
        Command::AddAll,
    );
    choice(ui, out, tr("Ajouter des fichiers…"), Command::AddFiles);
}

impl Projects {
    pub fn menu(&self, ui: &mut Ui, out: &mut Option<Command>, named: bool) {
        ui.add_enabled_ui(!self.busy(), |ui| {
            if ui
                .button((
                    Icon::Command(crate::Action::OpenProject).atom(),
                    tr("Ouvrir un dossier comme projet…"),
                ))
                .clicked()
            {
                ui.close();
                if let Some(p) = crate::locations::FolderProject.dialog().pick_folder() {
                    *out = Some(Command::Folder(p));
                }
            }
            ui.menu_button(
                (
                    Icon::Command(crate::Action::History).atom(),
                    tr("Projets récents"),
                ),
                |ui| {
                    if self.recent().is_empty() {
                        ui.label(small(tr("Aucun projet récent")));
                    } else {
                        for p in self.recent() {
                            if ui
                                .button(name(p))
                                .on_hover_text(p.display().to_string())
                                .clicked()
                            {
                                *out = Some(Command::Open(p.clone()));
                                ui.close();
                            }
                        }
                        ui.separator();
                        choice(ui, out, tr("Effacer l’historique"), Command::ClearRecent);
                    }
                },
            );
            if ui
                .button((
                    Icon::Command(crate::Action::Import).atom(),
                    tr("Migrer un ancien projet ImHex…"),
                ))
                .clicked()
            {
                ui.close();
                if let Some(path) = crate::locations::Legacy
                    .dialog()
                    .add_filter(tr("Ancien projet ImHex"), &["hexproj"])
                    .pick_file()
                {
                    *out = Some(Command::Open(path));
                }
            }
            ui.menu_button(
                (
                    Icon::Command(crate::Action::ExportAs).atom(),
                    tr("Exporter vers 010 Editor"),
                ),
                |ui| {
                    use super::Format;
                    choice(
                        ui,
                        out,
                        tr("Projet seul (.1pj)…"),
                        Command::Export010(Format::Project),
                    );
                    choice(
                        ui,
                        out,
                        tr("Projet et espace lié (.1pj + .1wk)…"),
                        Command::Export010(Format::Linked),
                    );
                    choice(
                        ui,
                        out,
                        tr("Onglets ouverts (.1wk)…"),
                        Command::Export010(Format::Workspace),
                    );
                    ui.separator();
                    ui.label(small(tr(
                        "Copie dans de nouveaux fichiers. Les onglets sont réunis dans un groupe.",
                    )));
                },
            );
            choice(
                ui,
                out,
                tr("Réglages de l’explorateur…"),
                Command::ExplorerOptions,
            );
            if self.active() {
                ui.separator();
                project_menu(ui, out, named);
                ui.separator();
                if !self.current.as_ref().is_some_and(|s| s.imported()) {
                    choice(ui, out, tr("Enregistrer le projet"), Command::Save);
                }
                choice(ui, out, tr("Enregistrer le projet sous…"), Command::SaveAs);
                choice(
                    ui,
                    out,
                    tr("Éditer la définition XML…"),
                    Command::EditDefinition,
                );
                choice(ui, out, tr("Gérer les fichiers…"), Command::ManageFiles);
                if self
                    .current
                    .as_ref()
                    .is_some_and(|s| !s.data.detached.is_empty())
                {
                    choice(ui, out, tr("Analyses détachées…"), Command::Detached);
                }
                choice(ui, out, tr("Exporter une copie autonome…"), Command::Bundle);
                choice(ui, out, tr("Fermer le projet"), Command::Close(false));
            }
        });
    }
    fn header(
        &mut self,
        ui: &mut Ui,
        cmd: &mut Option<Command>,
        named: bool,
        action: &mut Option<Action>,
    ) {
        ui.horizontal(|ui| {
            ui.add(Label::new(self.library.layout.label(tr("Explorateur"))).sense(Sense::click()))
                .context_menu(|ui| {
                    choice(
                        ui,
                        cmd,
                        tr("Réglages de l’explorateur…"),
                        Command::ExplorerOptions,
                    );
                });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("×").on_hover_text(tr("Masquer")).clicked() {
                    self.visible = false;
                }
                ui.menu_button(tr("Projet"), |ui| {
                    if ui.button(tr("Créer depuis la session…")).clicked() {
                        *action = Some(Action::NewProject);
                        ui.close();
                    }
                    if ui.button(tr("Ouvrir…")).clicked() {
                        *action = Some(Action::OpenProject);
                        ui.close();
                    }
                    self.menu(ui, cmd, named);
                });
            });
        });
        if let Some(job) = &self.loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(say!("Ouverture   {} %" => "Opening   {} %", job.percent()));
                if ui.small_button(tr("Annuler")).clicked() {
                    job.cancel();
                }
            });
        }
        let Some(s) = &mut self.current else {
            ui.label(small(tr("Session temporaire")));
            if self.explorer.section == Section::Project {
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Créer…")).clicked() {
                        *action = Some(Action::NewProject);
                    }
                    if ui.button(tr("Ouvrir…")).clicked() {
                        *action = Some(Action::OpenProject);
                    }
                });
            }
            return;
        };
        let title = s.path.file_stem().unwrap_or_default().to_string_lossy();
        ui.add(Label::new(RichText::new(title).heading().color(colors().accent)).truncate())
            .on_hover_text(s.path.display().to_string());
        if let Some(e) = &s.error {
            ui.colored_label(colors().warning, tr("Échec de l’enregistrement"));
            ui.add(Label::new(small(e)).truncate()).on_hover_text(e);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Réessayer")).clicked() {
                    *cmd = Some(Command::Save);
                }
                if ui.button(tr("Copie…")).clicked() {
                    *cmd = Some(Command::SaveAs);
                }
            });
            if ui
                .small_button(tr("Fermer sans enregistrer le projet"))
                .clicked()
            {
                *cmd = Some(Command::Close(true));
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                if s.writing.is_some() {
                    ui.spinner();
                    ui.label(small(tr("Enregistrement…")));
                } else if s.pending.is_some() {
                    ui.label(small(tr("Modifications en attente")).color(colors().warning));
                } else if s.imported() {
                    ui.label(
                        small(tr("Import 010 Editor · original préservé")).color(colors().value),
                    );
                } else {
                    ui.label(small(tr("Enregistré")).color(colors().value));
                }
                let missing = s.data.members.iter().filter(|m| m.issue.is_some()).count();
                if missing > 0 {
                    ui.label(
                        small(say!("{missing} à vérifier" => "{missing} to check"))
                            .color(colors().warning),
                    );
                }
            });
        }
        if s.manual() && s.error.is_none() && s.pending.is_some() {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .button(if s.imported() {
                        tr("Enregistrer sous…")
                    } else {
                        tr("Enregistrer")
                    })
                    .clicked()
                {
                    *cmd = Some(Command::Save);
                }
                if ui.small_button(tr("Fermer sans enregistrer")).clicked() {
                    *cmd = Some(Command::Close(true));
                }
            });
        }
    }
    fn section(&mut self, ui: &mut Ui) {
        let section = self.explorer.section;
        let mut next = section;
        let folders = self
            .current
            .as_ref()
            .map_or(&[][..], |s| s.data.folders.as_slice());
        let title = if let Section::Sync(i) = section
            && let Some(f) = folders.get(i)
        {
            name(&f.path)
        } else {
            section.label().into()
        };
        ComboBox::from_id_salt("explorer-section")
            .width(ui.available_width())
            .selected_text(self.library.layout.label(title))
            .show_ui(ui, |ui| {
                for item in Section::MAIN {
                    if self.library.layout.shows(item) {
                        ui.selectable_value(
                            &mut next,
                            item,
                            self.library.layout.label(item.label()),
                        );
                    }
                }
                if !folders.is_empty() {
                    ui.separator();
                    ui.label(small(tr("Dossiers synchronisés")));
                    for (i, d) in folders.iter().enumerate() {
                        ui.selectable_value(&mut next, Section::Sync(i), name(&d.path))
                            .on_hover_text(d.path.display().to_string());
                    }
                }
            });
        if next != section {
            self.select_section(next);
        }
    }
    pub(super) fn select_section(&mut self, next: Section) {
        self.explorer.select(next);
        let folder = match next {
            Section::Directory => self.explorer.root.as_ref(),
            Section::Sync(i) => self.current.as_ref().and_then(|s| s.data.folders.get(i)),
            _ => None,
        };
        if let Some(f) = folder {
            self.explorer.scan(f.clone());
        }
    }
    fn directory(&mut self, ui: &mut Ui) {
        let section = self.explorer.section;
        let sync = if let Section::Sync(i) = section {
            Some(i)
        } else {
            None
        };
        if sync.is_none()
            && ui.button(tr("Choisir la racine…")).clicked()
            && let Some(p) = crate::locations::Root.dialog().pick_folder()
        {
            self.explorer.root = Some(Folder::new(p));
            self.select_section(Section::Directory);
        }
        let folder = if let Some(i) = sync {
            self.current
                .as_mut()
                .and_then(|s| s.data.folders.get_mut(i))
        } else {
            self.explorer.root.as_mut()
        };
        let Some(folder) = folder else {
            return;
        };
        let path = folder.path.display().to_string();
        ui.add(Label::new(small(&path)).truncate())
            .on_hover_text(path);
        let before = folder.clone();
        let mask = ui.add(
            TextEdit::singleline(&mut folder.mask)
                .desired_width(f32::INFINITY)
                .char_limit(128)
                .hint_text("*.bin;*.dat"),
        );
        let recurse = ui
            .checkbox(&mut folder.recursive, tr("Sous-dossiers"))
            .changed();
        let refresh = ui.button(tr("Actualiser")).clicked() || recurse || mask.lost_focus();
        let folder = folder.clone();
        if before != folder {
            self.explorer.reset();
            if sync.is_some()
                && let Some(s) = &mut self.current
            {
                s.changed();
            }
        }
        if refresh {
            self.explorer.scan(folder);
        }
        if let Some(i) = sync
            && ui
                .small_button(tr("Retirer le dossier du projet"))
                .clicked()
            && let Some(s) = &mut self.current
        {
            s.data.folders.remove(i);
            s.changed();
            self.select_section(Section::Project);
        }
        if self.explorer.scanning() {
            ui.spinner();
        }
        if let Some(e) = &self.explorer.issue {
            ui.colored_label(colors().warning, e);
        }
        if self.explorer.results.truncated {
            ui.colored_label(
                colors().warning,
                tr("Résultats limités · affinez le filtre"),
            );
        }
        if self.explorer.results.skipped > 0 {
            ui.label(small(say!(
                "{} entrées inaccessibles" => "Inaccessible entries: {}",
                self.explorer.results.skipped
            )));
        }
    }
    fn organize(&mut self, ui: &mut Ui, cmd: &mut Option<Command>, named: bool) {
        let Some(s) = &mut self.current else {
            return;
        };
        let mut next = None;
        ui.horizontal_wrapped(|ui| {
            containers::menu::MenuButton::new(tr("Ajouter"))
                .config(
                    containers::menu::MenuConfig::default()
                        .close_behavior(PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| {
                    project_menu(ui, cmd, named);
                    ui.separator();
                    if s.data.folders.len() < storage::MAX_FOLDERS
                        && ui.button(tr("Dossier synchronisé…")).clicked()
                    {
                        ui.close();
                        if let Some(path) = crate::locations::Sync.dialog().pick_folder() {
                            let i = s.data.folders.len();
                            s.data.folders.push(Folder::new(path));
                            s.changed();
                            next = Some(Section::Sync(i));
                        }
                    }
                    ui.separator();
                    ui.label(tr("Groupe virtuel"));
                    ui.add(
                        TextEdit::singleline(&mut self.group)
                            .hint_text(tr("Nom du groupe"))
                            .char_limit(100)
                            .desired_width(165.),
                    );
                    let g = self.group.trim().to_owned();
                    if ui
                        .add_enabled(
                            !g.is_empty()
                                && s.data.groups.len() < 512
                                && !s.data.groups.contains(&g),
                            Button::new(tr("Créer le groupe")),
                        )
                        .clicked()
                    {
                        s.data.groups.push(g);
                        s.changed();
                        self.group.clear();
                        ui.close();
                    }
                });
            ui.menu_button(tr("Organiser"), |ui| {
                choice(ui, cmd, tr("Gérer les fichiers…"), Command::ManageFiles);
                choice(
                    ui,
                    cmd,
                    tr("Éditer la définition XML…"),
                    Command::EditDefinition,
                );
                ui.separator();
                if ui
                    .checkbox(&mut s.data.auto_save, tr("Enregistrement automatique"))
                    .changed()
                {
                    s.changed();
                }
                if s.imported() {
                    ui.label(small(tr(
                        "Ce choix s’appliquera à la copie. Le XML d’origine est conservé.",
                    )));
                }
                if ui
                    .checkbox(&mut s.data.relative, tr("Chemins relatifs dans le dossier"))
                    .changed()
                {
                    s.changed();
                }
                let mut remove = None;
                for g in &s.data.groups {
                    ui.horizontal(|ui| {
                        ui.label(g);
                        if ui.small_button(tr("Dissoudre")).clicked() {
                            remove = Some(g.clone());
                        }
                    });
                }
                if let Some(g) = remove {
                    s.data.groups.retain(|v| *v != g);
                    for a in &mut s.data.detached {
                        if a.group == g {
                            a.group.clear();
                        }
                    }
                    for m in &mut s.data.members {
                        if m.group == g {
                            m.group.clear();
                        }
                    }
                    s.changed();
                    ui.close();
                }
            });
        });
        if !s.data.detached.is_empty()
            && ui
                .button(say!("Analyses détachées ({})…" => "Detached analyses ({})…", s.data.detached.len()))
                .clicked()
        {
            *cmd = Some(Command::Detached);
        }
        for (i, d) in s.data.folders.iter().enumerate() {
            if ui
                .add(
                    Button::new(format!("▸   {}", name(&d.path)))
                        .truncate()
                        .frame_when_inactive(false),
                )
                .on_hover_text(d.path.display().to_string())
                .clicked()
            {
                next = Some(Section::Sync(i));
            }
        }
        if let Some(next) = next {
            self.select_section(next);
        }
    }
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        active: usize,
        files: &Files,
        books: &Store,
        action: &mut Option<Action>,
    ) -> Option<Command> {
        let mut cmd = None;
        let named = tabs[active].source_path().is_some();
        let layout = self.library.layout;
        if !layout.shows(self.explorer.section)
            && let Some(section) = layout.first()
        {
            self.select_section(section);
        }
        self.header(ui, &mut cmd, named, action);
        if self.loading.is_some() {
            ui.disable();
        }
        self.explorer.poll(ui.ctx());
        ui.separator();
        self.section(ui);
        match self.explorer.section {
            Section::Project => self.organize(ui, &mut cmd, named),
            Section::Directory | Section::Sync(_) => self.directory(ui),
            _ => {}
        }
        ui.add_space(4.);
        ui.add(
            TextEdit::singleline(&mut self.explorer.filter)
                .desired_width(f32::INFINITY)
                .hint_text(tr("Filtrer par nom ou chemin…")),
        );
        let section = self.explorer.section;
        let prefs = &mut self.library.layout;
        let sort = &mut prefs.sort[section.slot()];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.spacing_mut().button_padding.x = 4.;
            ui.selectable_value(sort, Sort::Name, tr("Nom"));
            ui.selectable_value(sort, Sort::Modified, "Date")
                .on_hover_text(tr(
                    "Dernière modification, de la plus récente à la plus ancienne",
                ));
            ui.selectable_value(
                sort,
                Sort::Original,
                if matches!(section, Section::Projects | Section::Recent) {
                    tr("Accès")
                } else if section == Section::Project {
                    tr("Manuel")
                } else {
                    tr("Ordre")
                },
            )
            .on_hover_text(section.original());
            ui.toggle_value(&mut prefs.paths, tr("Chemins"));
        });
        let sort = *sort;
        let manual = sort == Sort::Original && section == Section::Project;
        if *prefs != layout {
            cmd = Some(Command::SaveLayout);
        }
        let prefs = *prefs;
        if manual {
            ui.label(small(tr("Glisser sur une ligne reprend son groupe.")));
        }
        let mut rows = self.rows(tabs, active, files, books);
        let filter = self.explorer.filter.to_lowercase();
        if !filter.is_empty() {
            rows.retain(|r| {
                r.name.to_lowercase().contains(&filter)
                    || r.path.to_string_lossy().to_lowercase().contains(&filter)
                    || r.group.to_lowercase().contains(&filter)
            });
        }
        if sort == Sort::Modified {
            self.explorer.prepare_dates(rows.iter().map(|r| &r.path));
        }
        if sort != Sort::Original {
            rows.sort_by_cached_key(|r| {
                let date = if sort == Sort::Modified {
                    self.explorer.dates.get(&r.path).copied()
                } else {
                    None
                };
                (
                    r.group.clone(),
                    std::cmp::Reverse(date),
                    r.name.to_lowercase(),
                )
            });
        }
        ui.separator();
        ui.label(small(say!("{} élément(s)" => "Items: {}", rows.len())));
        let mut remove = None;
        let mut movement = None;
        let height = if prefs.paths {
            ui_size() * 2. + 16.
        } else {
            ui_size() + 13.
        };
        ScrollArea::vertical()
            .id_salt("files")
            .auto_shrink([false, false])
            .show_rows(ui, height, rows.len(), |ui, range| {
                for i in range {
                    let r = &rows[i];
                    let response = r.render(ui, height, &prefs, manual);
                    if manual && let Command::View(idx) = r.command {
                        response.dnd_set_drag_payload(Drag(idx));
                        if let Some(from) = response.dnd_hover_payload::<Drag>()
                            && from.0 != idx
                        {
                            let after = ui
                                .ctx()
                                .pointer_interact_pos()
                                .is_some_and(|p| p.y > response.rect.center().y);
                            let y = if after {
                                response.rect.bottom()
                            } else {
                                response.rect.top()
                            };
                            ui.painter()
                                .hline(response.rect.x_range(), y, (2., colors().accent));
                            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
                            if let Some(from) = response.dnd_release_payload::<Drag>() {
                                movement = Some((from.0, idx, after));
                            }
                        }
                    }
                    if response.clicked() {
                        cmd = Some(r.command.clone());
                    }
                    response.context_menu(|ui| {
                        if let Some(e) = &r.issue {
                            ui.colored_label(colors().warning, e);
                            ui.separator();
                        }
                        choice(ui, &mut cmd, tr("Ouvrir"), r.command.clone());
                        let member = if let Command::View(idx) = r.command {
                            Some(idx)
                        } else {
                            None
                        };
                        if !r.path.as_os_str().is_empty() && !matches!(r.command, Command::Open(_))
                        {
                            let file = Recent {
                                path: r.path.clone(),
                                mapped: r.mapped,
                            };
                            let label = if self.library.favorites.contains(&file) {
                                tr("Retirer des favoris")
                            } else {
                                tr("Ajouter aux favoris")
                            };
                            choice(ui, &mut cmd, label, Command::Favorite(file.clone()));
                            if self.current.is_some() && member.is_none() {
                                choice(
                                    ui,
                                    &mut cmd,
                                    tr("Ajouter au projet"),
                                    Command::AddPath(file),
                                );
                            }
                        }
                        if let Some(idx) = member
                            && let Some(s) = &mut self.current
                        {
                            member_menu(ui, &mut cmd, s, idx, &mut remove);
                        }
                        if !r.path.as_os_str().is_empty()
                            && ui.button(tr("Copier le chemin")).clicked()
                        {
                            ui.ctx().copy_text(r.path.display().to_string());
                            ui.close();
                        }
                    });
                }
            });
        if let Some((from, target, after)) = movement
            && let Some(s) = &mut self.current
            && s.data.move_member(from, target, after)
        {
            s.changed();
        }
        if let Some(i) = remove
            && let Some(s) = &mut self.current
        {
            s.data.remove(i);
            s.changed();
        }
        cmd
    }
    fn rows(&self, tabs: &[Tab], active: usize, files: &Files, books: &Store) -> Vec<Row> {
        let mut rows = Vec::new();
        let current = &tabs[active];
        let recent =
            |r: &Recent| Row::new(r.path.clone(), r.mapped, Command::File(r.clone()), current);
        match self.explorer.section {
            Section::Project => {
                if let Some(s) = &self.current {
                    for (i, m) in s.data.members.iter().enumerate() {
                        let mut r = Row::new(
                            m.path.clone(),
                            m.mapped.is_some(),
                            Command::View(i),
                            current,
                        );
                        r.group.clone_from(&m.group);
                        r.issue.clone_from(&m.issue);
                        r.active = m.id == Some(current.id);
                        r.open = m.id.is_some();
                        rows.push(r);
                    }
                }
            }
            Section::Open => {
                for (i, t) in tabs.iter().enumerate() {
                    let mut r = Row::new(
                        t.source_path().unwrap_or(Path::new("")).to_owned(),
                        t.mapping.is_some(),
                        Command::Tab(i),
                        current,
                    );
                    r.active = i == active;
                    r.open = true;
                    r.modified = t.doc.dirty();
                    r.name = t.title();
                    rows.push(r);
                }
            }
            Section::Favorites => rows.extend(self.library.favorites.iter().map(|item| {
                let mut row = recent(item);
                row.favorite = true;
                row
            })),
            Section::Recent => rows.extend(files.recent().iter().map(recent)),
            Section::Annotated => rows.extend(books.annotated().map(recent)),
            Section::Projects => {
                for path in self.recent() {
                    let mut r = Row::new(path.clone(), false, Command::Open(path.clone()), current);
                    r.active = self.current.as_ref().is_some_and(|s| s.path == *path);
                    rows.push(r);
                }
            }
            Section::Sync(_) | Section::Directory => {
                for p in &self.explorer.results.paths {
                    rows.push(recent(&Recent {
                        path: p.clone(),
                        mapped: files.options().records.applies(p),
                    }));
                }
            }
        }
        rows
    }
}
fn member_menu(
    ui: &mut Ui,
    cmd: &mut Option<Command>,
    s: &mut Session,
    i: usize,
    remove: &mut Option<usize>,
) {
    let label = if s.data.members[i].issue.is_some() {
        tr("Relocaliser…")
    } else {
        tr("Remplacer la source…")
    };
    choice(ui, cmd, label, Command::Replace(i));
    if s.data.members[i].view.is_some() {
        choice(
            ui,
            cmd,
            tr("Détacher en gardant l’analyse"),
            Command::Detach(i),
        );
        choice(ui, cmd, tr("Appliquer l’analyse à…"), Command::ApplyView(i));
    }
    choice(
        ui,
        cmd,
        tr("Copier le fichier dans le projet…"),
        Command::CopySource(i),
    );
    if !s.data.groups.is_empty() {
        ui.menu_button(tr("Déplacer dans"), |ui| {
            let mut changed = false;
            let group = &mut s.data.members[i].group;
            changed |= ui
                .selectable_value(group, String::new(), tr("Racine"))
                .changed();
            for g in &s.data.groups {
                changed |= ui.selectable_value(group, g.clone(), g).changed();
            }
            if changed {
                s.changed();
                ui.close();
            }
        });
    }
    if ui.button(tr("Retirer du projet")).clicked() {
        *remove = Some(i);
        ui.close();
    }
}
struct Row {
    path: PathBuf,
    name: String,
    group: String,
    mapped: bool,
    active: bool,
    modified: bool,
    favorite: bool,
    open: bool,
    command: Command,
    issue: Option<String>,
}
impl Row {
    fn new(path: PathBuf, mapped: bool, command: Command, current: &Tab) -> Self {
        let active = current.source_path() == Some(&path) && current.mapping.is_some() == mapped;
        Self {
            name: name(&path),
            path,
            mapped,
            command,
            group: String::new(),
            issue: None,
            active,
            modified: false,
            favorite: false,
            open: false,
        }
    }
    fn render(
        &self,
        ui: &mut Ui,
        height: f32,
        prefs: &super::layout::Layout,
        manual: bool,
    ) -> Response {
        let sense = if manual {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), sense);
        let p = ui.painter_at(rect);
        if self.active || response.hovered() {
            p.rect_filled(
                rect,
                4.,
                if self.active {
                    colors().selection
                } else {
                    colors().surface
                },
            );
        }
        let issue = self.issue.is_some();
        let at = rect.left_top() + vec2(9., ui_size() * 0.5 + 6.);
        let color = if issue {
            colors().warning
        } else if self.active || self.open {
            colors().accent
        } else {
            colors().muted
        };
        if issue {
            p.text(
                at,
                Align2::CENTER_CENTER,
                "!",
                FontId::proportional(ui_size() + 2.),
                color,
            );
        } else if self.favorite && prefs.stars {
            p.text(
                at,
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(ui_size() + 2.),
                colors().warning,
            );
        } else if manual {
            Icon::Grip.draw(&p, at, 16., color);
        } else if self.open || self.active {
            p.circle_filled(at, 3.3, color);
        } else {
            p.circle_stroke(at, 3.3, Stroke::new(1.3, color));
        }
        let mut title = if self.group.is_empty() {
            String::new()
        } else {
            format!("{}  /  ", self.group)
        };
        if self.modified {
            title.push_str("* ");
        }
        title.push_str(&self.name);
        if self.mapped {
            title.push_str(" · image");
        }
        let font = FontId::proportional(ui_size());
        let ink = if issue { color } else { colors().text };
        let pos = at + vec2(12., 0.);
        if self.modified && prefs.modified {
            p.text(
                pos + vec2(0.7, 0.),
                Align2::LEFT_CENTER,
                &title,
                font.clone(),
                ink,
            );
        }
        p.text(pos, Align2::LEFT_CENTER, title, font, ink);
        if prefs.paths {
            p.text(
                at + vec2(12., ui_size() + 3.),
                Align2::LEFT_CENTER,
                self.path.display(),
                FontId::proportional(ui_size() - 1.),
                colors().muted,
            );
        }
        response
            .on_hover_cursor(if manual {
                CursorIcon::Grab
            } else {
                CursorIcon::PointingHand
            })
            .on_hover_ui(|ui| {
                ui.label(self.path.display().to_string());
                if let Some(e) = &self.issue {
                    ui.colored_label(colors().warning, e);
                    ui.label(tr("Clic droit pour relocaliser la source"));
                }
            })
    }
}
