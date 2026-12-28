use super::*;
use crate::interface::tr;
use crate::{locations, secondary, theme::*};
use eframe::egui::*;

#[derive(Default)]
pub(super) struct Panel {
    open: bool,
    manage: bool,
    capture: bool,
    notice: String,
    history: bool,
    query: String,
    items: Vec<Item>,
    selected: String,
    draft: Rule,
    error: String,
    scan: Option<Job<Vec<Item>>>,
    confirm: Option<Install>,
    adding: Option<Job<String>>,
}

impl Manager {
    pub(crate) fn capturing(&self) -> bool {
        self.panel.open && self.panel.capture
    }
    pub(crate) fn toggle(&mut self) {
        self.panel.open = !self.panel.open;
        if self.panel.open {
            self.refresh();
        }
    }
    fn refresh(&mut self) {
        let profile = self.profile.clone();
        self.panel.notice.clear();
        self.panel.scan = Some(Job::named(
            "Inventaire des modèles et scripts",
            move |progress| scan(profile, progress),
        ));
    }
    fn poll(&mut self, ctx: &Context) -> bool {
        let mut installed = false;
        if let Some(result) = Job::poll(&mut self.panel.adding) {
            match result {
                Ok(name) => {
                    self.panel.selected = name;
                    self.panel.manage = true;
                    self.panel.query.clear();
                    self.refresh();
                    installed = true;
                }
                Err(e) => self.panel.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.panel.scan) {
            match result {
                Ok(mut items) => {
                    // A removed source must not prevent revoking its old rule.
                    for name in self.rules.0.keys() {
                        if !items.iter().any(|i| i.key.filename == *name)
                            && let Ok(key) = key(name)
                        {
                            items.push(Item {
                                key,
                                sha: String::new(),
                                category: String::new(),
                                masks: String::new(),
                            });
                        }
                    }
                    self.panel.items = items;
                    self.panel.select(&self.rules);
                }
                Err(e) => self.panel.error = e.to_string(),
            }
        }
        if self.panel.scan.is_some() || self.panel.adding.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(55));
        }
        installed
    }
}

enum Command {
    Save,
    Reset,
    Refresh,
    Open,
    Run,
    Choose,
    Install,
}

impl Panel {
    fn select(&mut self, rules: &Rules) {
        self.capture = false;
        self.draft = self
            .items
            .iter()
            .find(|r| r.key.filename == self.selected)
            .map(|r| r.preset(rules))
            .unwrap_or_default();
    }

    fn header(&mut self, ui: &mut Ui, cmd: &mut Option<Command>) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Installer un fichier…")).clicked() {
                *cmd = Some(Command::Choose);
            }
            if ui.button(tr("Actualiser")).clicked() {
                *cmd = Some(Command::Refresh);
            }
            ui.checkbox(&mut self.manage, tr("Afficher les éléments masqués"));
            ui.toggle_value(&mut self.history, tr("Journal des lancements"));
        });
    }

    fn list(&mut self, ui: &mut Ui, rules: &Rules) {
        ui.add(
            TextEdit::singleline(&mut self.query)
                .desired_width(f32::INFINITY)
                .hint_text(tr("Nom ou catégorie")),
        );
        let query = self.query.trim().to_lowercase();
        let mut rows: Vec<_> = self
            .items
            .iter()
            .filter_map(|item| {
                let rule = item.preset(rules);
                let name = &item.key.filename;
                if !self.manage && (rule.hidden || item.sha.is_empty()) {
                    return None;
                }
                let category = if rule.category.is_empty() {
                    tr(item.key.kind.label()).to_string()
                } else {
                    rule.category
                };
                if !format!("{category} {name}").to_lowercase().contains(&query) {
                    return None;
                }
                Some((
                    category,
                    name,
                    rule.shortcut,
                    rule.hidden,
                    item.sha.is_empty(),
                ))
            })
            .collect();
        rows.sort_by_cached_key(|(group, name, ..)| (group.to_lowercase(), name.to_lowercase()));
        let mut pick = (!rows.iter().any(|r| r.1 == &self.selected))
            .then(|| rows.first().map_or_else(String::new, |r| r.1.clone()));
        ScrollArea::vertical()
            .id_salt("installed-files")
            .show(ui, |ui| {
                let mut last = None;
                if rows.is_empty() {
                    ui.label(tr("Aucune ressource correspondante"));
                }
                for (category, name, shortcut, hidden, missing) in &rows {
                    if last != Some(category) {
                        ui.label(small(category.to_uppercase()));
                        last = Some(category);
                    }
                    let mut label = name.to_string();
                    if *missing {
                        label.push_str(&format!(" · {}", tr("Absent")));
                    } else if *hidden {
                        label.push_str(&format!(" · {}", tr("Masqué")));
                    }
                    if !shortcut.is_empty() {
                        label.push_str(&format!("   {shortcut}"));
                    }
                    if ui
                        .add(Button::selectable(*name == &self.selected, &label).truncate())
                        .on_hover_text(label)
                        .clicked()
                    {
                        pick = Some((*name).clone());
                    }
                }
            });
        if let Some(name) = pick {
            self.selected = name;
            self.select(rules);
            self.error.clear();
        }
    }

    fn detail(&mut self, ui: &mut Ui, rules: &Rules, cmd: &mut Option<Command>) {
        let Some(item) = self.items.iter().find(|r| r.key.filename == self.selected) else {
            ui.label(tr(
                "Installez un modèle ou un script depuis le disque ou le catalogue.",
            ));
            return;
        };
        let draft = &mut self.draft;
        ui.heading(&item.key.filename);
        let exists = !item.sha.is_empty();
        let changed = !draft.sha256.is_empty() && draft.sha256 != item.sha;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(exists, Button::new(tr("Ouvrir"))).clicked() {
                *cmd = Some(Command::Open);
            }
            if ui
                .add_enabled(
                    exists && !changed,
                    Button::new(tr("Exécuter sur l’onglet actif")),
                )
                .clicked()
            {
                *cmd = Some(Command::Run);
            }
        });
        if changed {
            ui.colored_label(
                colors().warning,
                tr("Source absente ou modifiée. Les lancements sont suspendus."),
            );
        }
        if exists {
            ui.add(Label::new(small(format!("SHA-256 · {}", item.sha))).truncate())
                .on_hover_text(&item.sha);
        }
        if !exists {
            if ui.button(tr("Retirer la règle")).clicked() {
                *cmd = Some(Command::Reset);
            }
            return;
        }
        ui.separator();
        Grid::new("organize-source").num_columns(2).show(ui, |ui| {
            ui.label(tr("Catégorie"));
            ui.add(
                TextEdit::singleline(&mut draft.category)
                    .char_limit(64)
                    .desired_width(185.),
            );
            ui.end_row();
            ui.label(tr("Raccourci"));
            ui.horizontal(|ui| {
                let title = if self.capture {
                    tr("Tapez la combinaison…")
                } else if draft.shortcut.is_empty() {
                    tr("Définir…")
                } else {
                    &draft.shortcut
                };
                if ui.button(title).clicked() {
                    self.capture = !self.capture;
                    ui.memory_mut(|m| m.stop_text_input());
                }
                if !draft.shortcut.is_empty() && ui.small_button(tr("Effacer")).clicked() {
                    draft.shortcut.clear();
                    self.capture = false;
                }
            });
            ui.end_row();
        });
        ui.checkbox(
            &mut draft.hidden,
            tr("Masquer dans les listes de lancement"),
        );
        ui.separator();
        ui.label(small(tr("À L’OUVERTURE D’UN DOCUMENT")));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut draft.opening, Opening::Never, tr("Ne rien faire"));
            ui.selectable_value(&mut draft.opening, Opening::Show, tr("Afficher la source"));
            ui.selectable_value(&mut draft.opening, Opening::Run, tr("Exécuter"));
        });
        if draft.opening != Opening::Never {
            ui.add(
                TextEdit::singleline(&mut draft.masks)
                    .hint_text("*.bmp, *.dib")
                    .char_limit(256)
                    .desired_width(f32::INFINITY),
            );
        }
        if item.key.kind == Kind::Script {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut draft.startup, tr("Au démarrage"));
                ui.checkbox(&mut draft.shutdown, tr("À la fermeture"));
            });
            ui.label(small(tr("Démarrage et fermeture utilisent une cible vide. La sortie de fermeture reste dans le profil.")));
        }
        ui.label(small(tr(
            "Les exécutions automatiques sont en lecture seule et liées à cette empreinte.",
        )));
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr(if changed {
                    "Approuver cette version"
                } else {
                    "Enregistrer la règle"
                }))
                .clicked()
            {
                *cmd = Some(Command::Save);
            }
            if rules.0.contains_key(&self.selected) && ui.button(tr("Retirer la règle")).clicked()
            {
                *cmd = Some(Command::Reset);
            }
        });
    }

    fn show(
        &mut self,
        ctx: &Context,
        enabled: bool,
        profile: &Path,
        rules: &Rules,
        log: &VecDeque<String>,
    ) -> Option<Command> {
        let mut cmd = None;
        let mut open = self.open;
        secondary::tool(
            ctx,
            Id::unique("installed-resources"),
            "Mes modèles et scripts",
            &mut open,
            enabled,
            |w| w.default_size([834., 550.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(435.));
                ui.set_min_height(ui.available_height().min(480.));
                if self.capture && !ui.input(|i| i.focused) {
                    self.capture = false;
                }
                if self.capture
                    && let Some((key, m)) =
                        ui.input_mut(|input| shortcuts::capture(&mut input.events))
                {
                    let combo = shortcuts::combo(key, m);
                    self.capture = false;
                    self.error.clear();
                    if key != eframe::egui::Key::Escape {
                        if shortcuts::valid(&combo) {
                            self.draft.shortcut = combo;
                        } else {
                            self.error = tr("Utilisez Ctrl, Alt ou une touche de fonction.").into();
                        }
                    }
                }
                if !self.notice.is_empty() {
                    ui.colored_label(colors().value, &self.notice);
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                if self.adding.is_some() || self.scan.is_some() {
                    ui.spinner();
                    return;
                }
                if let Some(pending) = &self.confirm {
                    ui.heading(tr("Installer un fichier"));
                    ui.label(pending.path.display().to_string());
                    ui.label(
                        profile
                            .join(pending.entry.key.relative())
                            .display()
                            .to_string(),
                    );
                    ui.monospace(&pending.entry.releases[0].digest);
                    ui.label(tr(
                        "La copie ne remplace aucun fichier existant et ne lance aucun code.",
                    ));
                    ui.horizontal(|ui| {
                        if ui.button(tr("Annuler")).clicked() {
                            self.confirm = None;
                        }
                        if ui.button(tr("Installer")).clicked() {
                            cmd = Some(Command::Install);
                        }
                    });
                    return;
                }
                self.header(ui, &mut cmd);
                ui.separator();
                if self.history {
                    ScrollArea::vertical().show(ui, |ui| {
                        if log.is_empty() {
                            ui.label(tr("Aucun lancement enregistré"));
                        }
                        for text in log {
                            ui.monospace(text);
                            ui.separator();
                        }
                    });
                } else if ui.available_width() >= 600. {
                    ui.columns(2, |cols| {
                        self.list(&mut cols[0], rules);
                        ScrollArea::vertical()
                            .id_salt("launch-options")
                            .show(&mut cols[1], |ui| self.detail(ui, rules, &mut cmd));
                    });
                } else {
                    ui.allocate_ui(
                        vec2(ui.available_width(), ui.available_height() * 0.32),
                        |ui| self.list(ui, rules),
                    );
                    ui.separator();
                    ScrollArea::vertical()
                        .id_salt("launch-options")
                        .show(ui, |ui| self.detail(ui, rules, &mut cmd));
                }
            },
        );
        self.open = open;
        if !open || self.history || cmd.is_some() {
            self.capture = false;
        }
        cmd
    }
}

impl Manager {
    fn command(
        &mut self,
        cmd: Command,
        keys: &shortcuts::Keys,
        target: TabId,
    ) -> io::Result<Option<PathBuf>> {
        let panel = &mut self.panel;
        panel.error.clear();
        panel.notice.clear();
        match cmd {
            Command::Refresh => self.refresh(),
            Command::Choose => {
                if let Some(path) = locations::Model
                    .dialog()
                    .add_filter(tr("Modèles et scripts"), &["1sc", "bt", "hexpat", "pat"])
                    .pick_file()
                {
                    panel.confirm = Some(Install::prepare(path)?);
                }
            }
            Command::Install => {
                let install = panel
                    .confirm
                    .take()
                    .ok_or_else(|| invalid(tr("Aucun fichier à installer")))?;
                let profile = self.profile.clone();
                panel.adding = Some(Job::finishing(
                    tr("Installation d’une ressource"),
                    move |_| install.apply(profile),
                ));
                panel.history = false;
            }
            Command::Reset => {
                self.rules
                    .update(&self.profile, &panel.selected, None, keys)?;
                self.refresh();
            }
            Command::Open => return Ok(Some(self.profile.join(key(&panel.selected)?.relative()))),
            Command::Save | Command::Run => {
                let item = panel
                    .items
                    .iter()
                    .find(|i| i.key.filename == panel.selected)
                    .ok_or_else(|| invalid(tr("Ressource introuvable")))?;
                checked(&self.profile, &item.key, &item.sha)?;
                if matches!(cmd, Command::Save) {
                    let mut rule = panel.draft.clone();
                    rule.sha256 = item.sha.clone();
                    rule.shortcut = rule.shortcut.trim().to_string();
                    rule.category = rule.category.trim().to_string();
                    self.rules
                        .update(&self.profile, &panel.selected, Some(rule.clone()), keys)?;
                    panel.draft = rule;
                    panel.notice = tr("Règle enregistrée").into();
                } else {
                    let mut rule = item.preset(&self.rules);
                    rule.sha256 = item.sha.clone();
                    let name = panel.selected.clone();
                    panel.open = false;
                    self.manual(&name, rule, target);
                }
            }
        }
        Ok(None)
    }
}

impl App {
    pub(crate) fn show_launchers(&mut self, ctx: &Context, enabled: bool) {
        if self.launchers.poll(ctx) {
            let _ = self.library.refresh();
            self.models.repository.refresh();
        }
        let m = &mut self.launchers;
        if let Some(cmd) = m.panel.show(ctx, enabled, &m.profile, &m.rules, &m.log) {
            match m.command(cmd, &self.keys, self.tabs[self.active].id) {
                Ok(Some(path)) => self.open(path),
                Ok(None) => self.refresh_launchers(),
                Err(e) => m.panel.error = e.to_string(),
            }
        }
    }
}
