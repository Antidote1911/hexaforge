use super::*;
use crate::interface::say;
use crate::{identify::Library, interface::tr, preferences::Files};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Picker {
    filter: String,
    next: Option<Pick>,
}

enum Pick {
    Link(Option<TabId>, Source),
    Clear(Option<TabId>),
    Browse(TabId),
    Refresh,
}
enum Source {
    Tab(TabId),
    File(PathBuf),
}

pub(super) fn associated<'a>(tabs: &'a [Tab], target: &Tab) -> Option<&'a Tab> {
    let source = target.profile.model_tab;
    let path = target.profile.model_path();
    tabs.iter()
        .find(|t| Some(t.id) == source && t.id != target.id)
        .or_else(|| {
            tabs.iter()
                .find(|t| t.id != target.id && path.is_some() && t.doc.path() == path)
        })
}

struct Sources<'a> {
    tabs: &'a [Tab],
    files: &'a Files,
    library: &'a Library,
    repository: &'a [PathBuf],
    target: Option<&'a Tab>,
    current: Option<TabId>,
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn pick_file(ui: &mut Ui, path: &Path, filter: &str) -> bool {
    let name = file_label(path);
    (filter.is_empty() || name.to_lowercase().contains(filter))
        && ui
            .add(Button::new(name).truncate())
            .on_hover_text(path.display().to_string())
            .clicked()
}

fn pick_tab(ui: &mut Ui, t: &Tab, selected: Option<TabId>, filter: &str) -> bool {
    let title = t.title();
    if !title.to_lowercase().contains(filter) {
        return false;
    }
    let button = ui.add(Button::selectable(Some(t.id) == selected, title).truncate());
    if let Some(path) = t.source_path() {
        button.on_hover_text(path.display().to_string()).clicked()
    } else {
        button.clicked()
    }
}

impl Picker {
    fn menu(&mut self, ui: &mut Ui, label: &str, src: Sources<'_>) {
        let target = src.target.map(|t| t.id);
        let associated_tab = src.target.and_then(|t| associated(src.tabs, t));
        let associated_path = src.target.and_then(|t| t.profile.model_path());
        let next = &mut self.next;
        let filter = &mut self.filter;
        containers::menu::MenuButton::new(label)
            .config(
                containers::menu::MenuConfig::default()
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside),
            )
            .ui(ui, |ui| {
                ui.set_width(314.);
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(filter)
                            .desired_width(270.)
                            .char_limit(96)
                            .hint_text(tr("Filtrer par nom")),
                    );
                    if ui
                        .button("×")
                        .on_hover_text(tr("Effacer le filtre"))
                        .clicked()
                    {
                        filter.clear();
                    }
                });
                let query = filter.trim().to_lowercase();
                let mut choice = None;
                ScrollArea::vertical()
                    .id_salt(("models", &query))
                    .max_height(340.)
                    .show(ui, |ui| {
                        if let Some(t) = associated_tab {
                            ui.label(small(tr("ASSOCIÉ À CE FICHIER")));
                            if pick_tab(ui, t, src.current, &query) {
                                choice = Some(Source::Tab(t.id));
                            }
                        } else if let Some(path) = associated_path {
                            ui.label(small(tr("ASSOCIÉ À CE FICHIER")));
                            if pick_file(ui, path, &query) {
                                choice = Some(Source::File(path.into()));
                            }
                        }
                        if let Some(path) = src.files.last_model()
                            && Some(path) != associated_path
                            && src.target.and_then(|t| t.doc.path()) != Some(path)
                        {
                            ui.label(small(tr("DERNIER CHOIX")));
                            if pick_file(ui, path, &query) {
                                choice = Some(Source::File(path.into()));
                            }
                        }
                        ui.label(small(tr("OUVERTS")));
                        let mut any = false;
                        for t in src.tabs.iter().filter(|t| {
                            Some(t.id) != target && (t.language.is_some() || t.text.visible)
                        }) {
                            if !t.title().to_lowercase().contains(&query) {
                                continue;
                            }
                            any = true;
                            if pick_tab(ui, t, src.current, &query) {
                                choice = Some(Source::Tab(t.id));
                            }
                        }
                        if !any {
                            ui.label(small("—"));
                        }
                        let recent = src
                            .files
                            .recent()
                            .iter()
                            .filter(|entry| {
                                !entry.mapped && Language::from_path(&entry.path).is_some()
                            })
                            .map(|e| e.path.as_path());
                        let mut installed = src
                            .library
                            .installed()
                            .iter()
                            .chain(src.repository)
                            .filter(|p| src.library.visible(p))
                            .map(PathBuf::as_path)
                            .collect::<Vec<_>>();
                        installed.sort_by_cached_key(|p| file_label(p).to_lowercase());
                        let mut seen = std::collections::HashSet::new();
                        for (title, paths) in [
                            (tr("RÉCENTS"), recent.collect::<Vec<_>>()),
                            (tr("INSTALLÉS"), installed),
                        ] {
                            ui.label(small(title));
                            seen.clear();
                            let mut any = false;
                            for path in paths {
                                if !seen.insert(path)
                                    || src.target.and_then(|t| t.doc.path()) == Some(path)
                                    || !file_label(path).to_lowercase().contains(&query)
                                {
                                    continue;
                                }
                                any = true;
                                if pick_file(ui, path, &query) {
                                    choice = Some(Source::File(path.to_owned()));
                                }
                            }
                            if !any {
                                ui.label(small("—"));
                            }
                        }
                    });
                if let Some(source) = choice {
                    *next = Some(Pick::Link(target, source));
                    filter.clear();
                    ui.close();
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if let Some(t) = target
                        && ui.button(tr("Ouvrir…")).clicked()
                    {
                        *next = Some(Pick::Browse(t));
                        ui.close();
                    }
                    if ui.button(tr("Actualiser")).clicked() {
                        *next = Some(Pick::Refresh);
                        ui.close();
                    }
                    if ui.button(tr("Sans modèle")).clicked() {
                        *next = Some(Pick::Clear(target));
                        ui.close();
                    }
                });
            });
    }
}
impl Runner {
    pub fn file_menu(
        &mut self,
        ui: &mut Ui,
        tab: &Tab,
        tabs: &[Tab],
        files: &Files,
        library: &Library,
    ) {
        if tab.language.is_some() {
            ui.menu_button(tr("Cible ▾"), |ui| {
                ui.set_width(248.);
                ui.label(small(tr("ASSOCIER AU FICHIER")));
                ScrollArea::vertical().max_height(270.).show(ui, |ui| {
                    for target in tabs
                        .iter()
                        .filter(|t| t.id != tab.id && t.language.is_none())
                    {
                        if pick_tab(ui, target, self.target, "") {
                            self.picker.next =
                                Some(Pick::Link(Some(target.id), Source::Tab(tab.id)));
                            ui.close();
                        }
                    }
                    if !tabs.iter().any(|t| t.language.is_none()) {
                        ui.label(tr("Ouvrez un fichier cible."));
                    }
                });
            });
        } else {
            let current = associated(tabs, tab).map(|t| t.id);
            let name = if current.is_some() || tab.profile.model_path().is_some() {
                tr("Modèle lié ▾")
            } else {
                tr("Modèle ▾")
            };
            let left = ui.cursor().min;
            self.picker.menu(
                ui,
                name,
                Sources {
                    tabs,
                    files,
                    library,
                    repository: &self.repository.entries,
                    target: Some(tab),
                    current,
                },
            );
            crate::learning::mark(
                ui.ctx(),
                crate::learning::Spot::Template,
                Rect::from_min_max(left, pos2(ui.cursor().left(), ui.min_rect().bottom()))
                    .expand(3.),
            );
        }
    }
    pub(super) fn source_menu(
        &mut self,
        ui: &mut Ui,
        tabs: &[Tab],
        files: &Files,
        library: &Library,
        target: Option<&Tab>,
    ) {
        let name = find(tabs, self.source)
            .map(|i| tabs[i].title())
            .unwrap_or_else(|| tr("Aucun modèle").into());
        let short = if name.chars().count() > 23 {
            format!("{}…", name.chars().take(21).collect::<String>())
        } else {
            name
        };
        self.picker.menu(
            ui,
            &format!("{short} ▾"),
            Sources {
                tabs,
                files,
                library,
                repository: &self.repository.entries,
                target,
                current: self.source,
            },
        );
    }
}

impl App {
    pub(crate) fn bind_model(
        &mut self,
        target: Option<TabId>,
        source: usize,
        show_target: bool,
    ) -> io::Result<()> {
        let tab = &self.tabs[source];
        if target == Some(tab.id) {
            return Err(io::Error::other(tr("Choisissez deux onglets distincts")));
        }
        let id = tab.id;
        let path = tab.doc.path().map(Path::to_owned);
        if let Some(i) = find(&self.tabs, target) {
            self.models.suggest(&self.tabs[i], tab);
            self.tabs[i].profile.associate_model(Some(id), path.clone());
            if show_target {
                self.active = i;
            }
        } else {
            self.models.stop_automation();
            self.models.visible = true;
            self.models.place = false;
            self.models.select_source(tab);
        }
        if let Some(path) = path
            && Language::from_path(&path).is_some()
        {
            self.files.select_model(Some(&path))?;
        }
        Ok(())
    }

    fn picked_model(&mut self, target: Option<TabId>, source: Source) -> io::Result<()> {
        if target.is_some() && find(&self.tabs, target).is_none() {
            return Err(io::Error::other(tr("La cible est fermée")));
        }
        let index = match source {
            Source::Tab(id) => find(&self.tabs, Some(id))
                .ok_or_else(|| io::Error::other(tr("Le modèle est fermé")))?,
            Source::File(path) => {
                // Reuse an open editor, including unsaved edits, regardless of the duplicate-view setting.
                let resolved = path.canonicalize().unwrap_or_else(|_| path.clone());
                if let Some(i) = self
                    .tabs
                    .iter()
                    .position(|t| t.doc.path() == Some(&resolved))
                {
                    i
                } else {
                    if !path.is_file() {
                        return Err(io::Error::other(say!(
                            "Modèle introuvable — {}" => "Template not found — {}",
                            path.display()
                        )));
                    }
                    if !self.open_with(path, self.files.options().opening) {
                        return Ok(());
                    }
                    self.active
                }
            }
        };
        self.bind_model(target, index, true)
    }

    pub(crate) fn apply_model_pick(&mut self) -> io::Result<()> {
        let Some(pick) = self.models.picker.next.take() else {
            return Ok(());
        };
        match pick {
            Pick::Link(target, source) => self.picked_model(target, source)?,
            Pick::Browse(target) => {
                if let Some(path) = crate::locations::Model
                    .dialog()
                    .add_filter(tr("Modèles binaires"), &["hexpat", "pat", "bt"])
                    .pick_file()
                {
                    self.picked_model(Some(target), Source::File(path))?;
                }
            }
            Pick::Clear(target) => {
                if let Some(i) = find(&self.tabs, target) {
                    self.tabs[i].profile.associate_model(None, None);
                }
                if target == self.models.target {
                    self.models.stop_automation();
                    self.models.source = None;
                    self.models.place = false;
                }
            }
            Pick::Refresh => {
                self.models.repository.refresh();
                self.library.refresh()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn file_bar_reuses_edited_source_and_never_runs_on_selection() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("values.bin");
        let path = dir.path().join("values.bt");
        fs::write(&file, [12, 34, 56, 78])?;
        fs::write(&path, "ushort word;")?;
        let mut app = App::new(&Context::default());
        app.open(file);
        let target = app.tabs[app.active].id;
        app.models.auto = true;
        app.models.picker.next = Some(Pick::Link(Some(target), Source::File(path.clone())));
        app.apply_model_pick()?;
        assert_eq!(app.tabs.len(), 2);
        let source = app.tabs[1].id;
        assert_eq!(app.active, 0);
        assert_eq!(app.models.link(), Some((source, target)));
        assert_eq!(app.models.language, Language::Template);
        assert!(!app.models.auto && app.models.job.is_none());
        assert_eq!(app.files.last_model(), Some(path.as_path()));
        assert_eq!(app.tabs[0].profile.model_path(), Some(path.as_path()));
        app.tabs[1].doc.replace(0..6, b"ubyte".to_vec(), "Essai")?;
        app.picked_model(Some(target), Source::File(path))?;
        assert_eq!(app.tabs.len(), 2);
        let input = app.models.capture(&app.tabs)?;
        assert_eq!(input.source.unwrap().1.slice(0..5)?, b"ubyte");
        app.models.picker.next = Some(Pick::Clear(Some(target)));
        app.apply_model_pick()?;
        assert!(app.models.link().is_none() && app.tabs[0].profile.model_path().is_none());
        Ok(())
    }

    #[test]
    fn targets_restore_their_own_models_when_the_panel_reopens() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(&Context::default());
        for name in ["a.bin", "b.bin", "a.bt", "b.pat"] {
            let path = dir.path().join(name);
            fs::write(&path, "1234")?;
            app.open(path);
        }
        let ids = app.tabs.iter().map(|t| t.id).collect::<Vec<_>>();
        app.picked_model(Some(ids[0]), Source::Tab(ids[2]))?;
        app.picked_model(Some(ids[1]), Source::Tab(ids[3]))?;
        for i in [0, 1] {
            app.models.visible = false;
            app.active = i;
            app.toggle_models();
            assert_eq!(app.models.link(), Some((ids[i + 2], ids[i])));
        }
        app.tabs.remove(3);
        app.models.initialize(&app.tabs, 1);
        assert!(app.models.link().is_none());
        assert!(app.picked_model(Some(ids[0]), Source::Tab(ids[0])).is_err());
        assert!(
            app.picked_model(Some(ids[0]), Source::File(dir.path().join("missing.bt")))
                .is_err()
        );
        assert_eq!(app.tabs.len(), 3);
        assert_eq!(associated(&app.tabs, &app.tabs[0]).unwrap().id, ids[2]);
        Ok(())
    }
}
