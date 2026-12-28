use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{App, job::Job, preferences::Recent, projects::Command, theme::*, widgets};
use eframe::egui::*;
use std::time::Duration;

#[derive(Clone)]
enum Edit {
    New(bool),
    Rename(Item),
    Paste(Item, bool),
    Remove(Item),
    Restore(Ticket),
}

impl Edit {
    fn title(&self) -> &'static str {
        match self {
            Self::New(false) => tr("Créer un fichier vide"),
            Self::New(true) => tr("Créer un dossier"),
            Self::Rename(_) => tr("Renommer"),
            Self::Paste(_, true) => tr("Déplacer ici"),
            Self::Paste(_, false) => tr("Copier ici"),
            Self::Remove(_) => tr("Mettre à la corbeille"),
            Self::Restore(_) => tr("Restaurer"),
        }
    }
    fn action(&self, dir: &Path, name: &str) -> io::Result<Action> {
        match self {
            Self::Remove(item) => return Ok(Action::Trash(item.clone())),
            Self::Restore(ticket) => return Ok(Action::Restore(ticket.clone())),
            _ => checked_name(name)?,
        }
        let to = dir.join(name);
        match self {
            Self::New(folder) => Ok(Action::Create(to, *folder)),
            Self::Rename(item) => Ok(Action::Paste(item.clone(), to, true)),
            Self::Paste(item, moving) => Ok(Action::Paste(item.clone(), to, *moving)),
            _ => unreachable!(),
        }
    }
}

pub(in crate::projects) struct Manager {
    root: Root,
    dir: PathBuf,
    listing: Listing,
    selected: Option<PathBuf>,
    scan: Option<Job<Listing>>,
    work: Option<Job<Change>>,
    clipboard: Option<(Item, bool)>,
    edit: Option<Edit>,
    focus: bool,
    name: String,
    filter: String,
    rows: Vec<usize>,
    message: String,
    error: String,
}

fn row(ui: &mut Ui, item: &Item, s: &Session, height: f32, selected: bool) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let p = ui.painter_at(r);
    if selected || response.hovered() {
        p.rect_filled(
            r,
            4.,
            if selected {
                colors().selection
            } else {
                colors().surface
            },
        );
    }
    let status = if item.dir {
        s.data
            .folders
            .iter()
            .any(|f| f.path == item.path)
            .then_some(tr("Synchronisé"))
    } else {
        s.data
            .members
            .iter()
            .find(|m| m.path == item.path)
            .map(|m| {
                if m.id.is_some() {
                    tr("Ouvert")
                } else {
                    "Source"
                }
            })
    };
    let mid = r.center().y;
    let col = r.right() - 258.;
    let right = r.right() - 10.;
    let name = if item.dir {
        format!("▸   {}", item.name())
    } else {
        format!("    {}", item.name())
    };
    let text_area = Rect::from_min_max(r.min, pos2(col - 8., r.bottom()));
    p.with_clip_rect(r.intersect(text_area)).text(
        pos2(r.left() + 6., mid),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(ui_size()),
        if item.dir {
            colors().accent
        } else {
            colors().text
        },
    );
    if let Some(state) = status {
        p.text(
            pos2(col, mid),
            Align2::LEFT_CENTER,
            state,
            FontId::proportional(ui_size() - 1.),
            colors().value,
        );
    }
    let size = if item.dir {
        tr("Dossier").into()
    } else {
        format!("{} o", item.size)
    };
    p.text(
        pos2(right, mid),
        Align2::RIGHT_CENTER,
        size,
        FontId::monospace(ui_size() - 1.),
        colors().muted,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(item.path.display().to_string())
}

impl Manager {
    fn new(root: Root) -> Self {
        let dir = root.path.clone();
        let mut m = Self {
            root,
            dir,
            listing: Listing::default(),
            selected: None,
            scan: None,
            work: None,
            clipboard: None,
            edit: None,
            focus: false,
            name: String::new(),
            filter: String::new(),
            rows: vec![],
            message: String::new(),
            error: String::new(),
        };
        m.refresh();
        m
    }
    fn refresh(&mut self) {
        let dir = self.dir.clone();
        let root = self.root.clone();
        self.error.clear();
        self.listing = Listing::default();
        self.rows.clear();
        self.scan = Some(Job::named(
            tr("Lecture du dossier du projet"),
            move |progress| root.list(&dir, progress),
        ));
    }
    fn navigate(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.selected = None;
        self.filter.clear();
        self.message.clear();
        self.refresh();
    }
    fn apply_filter(&mut self) {
        let needle = self.filter.to_lowercase();
        self.rows = self
            .listing
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| needle.is_empty() || e.name().to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect();
        if !self
            .rows
            .iter()
            .any(|&i| Some(&self.listing.items[i].path) == self.selected.as_ref())
        {
            self.selected = None;
        }
    }
    fn ask(&mut self, edit: Edit) {
        self.name = match &edit {
            Edit::Rename(item) | Edit::Paste(item, _) => item.name().to_owned(),
            _ => String::new(),
        };
        self.focus = true;
        self.edit = Some(edit);
        self.error.clear();
        self.message.clear();
    }
    fn confirmation(&mut self, ui: &mut Ui) -> Option<Action> {
        let edit = self.edit.as_ref().unwrap();
        ui.strong(edit.title());
        let mut enter = false;
        match edit {
            Edit::Remove(item) => {
                ui.label(mono(item.path.display().to_string(), colors().warning));
                ui.label(tr("Cette entrée et son contenu seront déplacés dans la corbeille locale du projet."));
            }
            Edit::Restore(ticket) => {
                ui.label(mono(ticket.to.display().to_string(), colors().value));
                ui.label(tr("Le chemin d’origine doit être libre."));
            }
            _ => {
                if let Edit::Paste(item, _) | Edit::Rename(item) = edit {
                    ui.label(small(format!("Source   {}", item.path.display())));
                }
                ui.label(small(format!("Destination   {}", self.dir.display())));
                let field = ui.add(
                    TextEdit::singleline(&mut self.name)
                        .char_limit(255)
                        .desired_width(f32::INFINITY)
                        .hint_text(tr("Nom sans chemin")),
                );
                if std::mem::take(&mut self.focus) {
                    field.request_focus();
                }
                enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                ui.label(small(tr(
                    "Un fichier ou un dossier existant ne sera jamais remplacé.",
                )));
            }
        }
        let mut cancel = false;
        ui.horizontal(|ui| {
            enter |= ui.button(edit.title()).clicked();
            cancel = ui.button(tr("Annuler")).clicked();
        });
        if cancel {
            self.dismiss();
        } else if enter {
            match edit.action(&self.dir, &self.name) {
                Ok(a) => return Some(a),
                Err(e) => self.error = e.to_string(),
            }
        }
        None
    }
    fn dismiss(&mut self) {
        self.edit = None;
        self.error.clear();
    }
    fn buttons(&mut self, ui: &mut Ui, open: &mut Option<PathBuf>, add: &mut Option<PathBuf>) {
        let entry = self
            .listing
            .items
            .iter()
            .find(|e| Some(&e.path) == self.selected.as_ref())
            .cloned();
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Nouveau fichier…")).clicked() {
                self.ask(Edit::New(false));
            }
            if ui.button(tr("Nouveau dossier…")).clicked() {
                self.ask(Edit::New(true));
            }
            if ui
                .add_enabled(self.clipboard.is_some(), Button::new(tr("Coller…")))
                .clicked()
                && let Some((item, cut)) = &self.clipboard
            {
                self.ask(Edit::Paste(item.clone(), *cut));
            }
            if ui
                .add_enabled(self.listing.last.is_some(), Button::new(tr("Restaurer…")))
                .on_hover_text(tr("Restaurer la dernière entrée supprimée du projet"))
                .clicked()
                && let Some(ticket) = &self.listing.last
            {
                self.ask(Edit::Restore(ticket.clone()));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(entry.is_some(), |ui| {
                if ui.button(tr("Ouvrir")).clicked()
                    && let Some(item) = &entry
                {
                    *open = Some(item.path.clone());
                }
                if ui.button(tr("Renommer…")).clicked()
                    && let Some(item) = &entry
                {
                    self.ask(Edit::Rename(item.clone()));
                }
                for (cut, title) in [(false, tr("Copier")), (true, tr("Couper"))] {
                    if ui.button(title).clicked()
                        && let Some(item) = &entry
                    {
                        self.clipboard = Some((item.clone(), cut));
                        self.message.clear();
                        self.error.clear();
                    }
                }
                if ui.button(tr("Supprimer…")).clicked()
                    && let Some(item) = &entry
                {
                    self.ask(Edit::Remove(item.clone()));
                }
            });
            if ui
                .add_enabled(
                    entry.as_ref().is_some_and(|e| !e.dir),
                    Button::new(tr("Ajouter au projet")),
                )
                .clicked()
                && let Some(item) = entry
            {
                *add = Some(item.path);
            }
        });
        if let Some((item, cut)) = &self.clipboard {
            let label = if *cut {
                tr("À déplacer")
            } else {
                tr("À copier")
            };
            let path = item.path.display().to_string();
            ui.horizontal(|ui| {
                if ui
                    .small_button("×")
                    .on_hover_text(tr("Vider le presse-papiers du projet"))
                    .clicked()
                {
                    self.clipboard = None;
                }
                ui.add(
                    Label::new(small(format!("{label}   {path}")).color(colors().accent))
                        .truncate(),
                )
                .on_hover_text(path);
            });
        }
    }

    fn browser(
        &mut self,
        ui: &mut Ui,
        s: &Session,
        open: &mut Option<PathBuf>,
        add: &mut Option<PathBuf>,
    ) {
        ui.horizontal(|ui| {
            if ui.button(tr("Racine")).clicked() {
                self.navigate(self.root.path.clone());
            }
            if ui
                .add_enabled(self.dir != self.root.path, Button::new(tr("Parent")))
                .clicked()
                && let Some(parent) = self.dir.parent()
            {
                self.navigate(parent.into());
            }
            if ui.button(tr("Actualiser")).clicked() {
                self.refresh();
            }
            if ui
                .add(
                    TextEdit::singleline(&mut self.filter)
                        .hint_text(tr("Filtrer par nom…"))
                        .desired_width(f32::INFINITY),
                )
                .changed()
            {
                self.apply_filter();
            }
        });
        if self.scan.is_some() {
            ui.spinner();
            return;
        }
        self.buttons(ui, open, add);
        ui.separator();
        let height = ui.spacing().interact_size.y;
        let space = (ui.ctx().content_rect().height() - 387.).clamp(85., 290.);
        let width = ui.available_width();
        let rows = &self.rows;
        Frame::new()
            .fill(colors().background)
            .inner_margin(6.)
            .show(ui, |ui| {
                ui.set_min_width(width - 12.);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                let p = ui.painter_at(r);
                for (title, x, align) in [
                    (tr("NOM"), r.left() + 7., Align2::LEFT_CENTER),
                    (tr("PROJET"), r.right() - 258., Align2::LEFT_CENTER),
                    (tr("TAILLE"), r.right() - 10., Align2::RIGHT_CENTER),
                ] {
                    p.text(
                        pos2(x, r.center().y),
                        align,
                        title,
                        FontId::proportional(ui_size() - 2.),
                        colors().muted,
                    );
                }
                p.hline(r.x_range(), r.bottom(), (1., colors().border));
                ScrollArea::vertical()
                    .id_salt(&self.dir)
                    .min_scrolled_height(85.)
                    .max_height(space)
                    .auto_shrink([false, false])
                    .show_rows(ui, height, rows.len(), |ui, range| {
                        for &i in &rows[range] {
                            let item = &self.listing.items[i];
                            let selected = self.selected.as_ref() == Some(&item.path);
                            let response = row(ui, item, s, height, selected);
                            if response.clicked() {
                                self.selected = Some(item.path.clone());
                            }
                            if response.double_clicked() {
                                *open = Some(item.path.clone());
                            }
                        }
                    });
            });
        ui.horizontal_wrapped(|ui| {
            let n = self.listing.items.len();
            let label = if n > 1 { tr("entrées") } else { tr("entrée") };
            ui.label(small(format!("{} / {n} {label}", self.rows.len())));
            let hidden = self.listing.hidden;
            if hidden > 0 {
                let unit = if hidden == 1 {
                    tr("entrée masquée ou protégée")
                } else {
                    tr("entrées masquées ou protégées")
                };
                ui.label(small(format!("·   {hidden} {unit}"))).on_hover_text(
                    tr("Projets, corbeille, dépôt Git, liens, noms incompatibles et fichiers spéciaux"),
                );
            }
            if self.rows.is_empty() {
                ui.label(small(tr("Aucune entrée à afficher")));
            }
        });
        if let Some(note) = &self.listing.warning {
            ui.colored_label(colors().warning, note);
        }
    }
}

impl App {
    pub(in crate::projects) fn manage_files(&mut self) -> io::Result<()> {
        let root = Root::new(self.projects.current_mut()?)?;
        self.projects.manager = Some(Manager::new(root));
        Ok(())
    }

    pub(super) fn check_disk_action(&self, action: &Action) -> io::Result<()> {
        let (old, new, copy) = match action {
            Action::Create(path, _) => (None, Some(path), false),
            Action::Restore(ticket) => (None, Some(&ticket.to), false),
            Action::Paste(item, to, moving) => (Some(&item.path), Some(to), !*moving),
            Action::Trash(item) => (Some(&item.path), None, false),
        };
        for t in &self.tabs {
            let Some(path) = t.source_path().or(t.suggested_path.as_deref()) else {
                continue;
            };
            if new.is_some_and(|p| path.starts_with(p)) {
                return Err(io::Error::other(tr(
                    "Un onglet utilise déjà le chemin de destination",
                )));
            }
            if old.is_some_and(|p| path.starts_with(p)) {
                if !copy {
                    return Err(io::Error::other(say!(
                        "Fermez l’onglet « {} » avant de déplacer ou supprimer sa source" => "Close the “{}” tab before moving or deleting its source",
                        t.title()
                    )));
                }
                if t.doc.dirty()
                    || t.external
                    || t.doc.changed_on_disk()
                    || t.save.is_some()
                    || t.loading
                {
                    return Err(io::Error::other(say!(
                        "Vérifiez ou enregistrez « {} » avant la copie" => "Check or save “{}” before copying",
                        t.title()
                    )));
                }
            }
        }
        if let Some(new) = new
            && !matches!(action, Action::Restore(_))
        {
            if let Some(s) = &self.projects.current
                && (s.data.members.iter().any(|m| m.path.starts_with(new))
                    || s.data.folders.iter().any(|f| f.path.starts_with(new)))
            {
                return Err(io::Error::other(tr("Ce chemin figure déjà dans le projet")));
            }
            if self
                .books
                .annotated()
                .any(|entry| entry.path.starts_with(new))
            {
                return Err(io::Error::other(tr("Des signets utilisent déjà ce chemin")));
            }
        }
        Ok(())
    }

    fn after_move(&mut self, old: &Path, next: &Path) -> io::Result<()> {
        let mut paths = std::collections::BTreeSet::new();
        let s = self.projects.current_mut()?;
        for m in &s.data.members {
            if m.path.starts_with(old) {
                paths.insert(m.path.clone());
            }
        }
        let mut moved = false;
        for folder in &mut s.data.folders {
            if let Ok(rel) = folder.path.strip_prefix(old) {
                folder.path = if rel.as_os_str().is_empty() {
                    next.into()
                } else {
                    next.join(rel)
                };
                moved = true;
            }
        }
        if moved {
            s.changed();
        }
        for source in self
            .files
            .recent()
            .iter()
            .chain(self.books.annotated())
            .chain(&self.projects.library.favorites)
        {
            if source.path.starts_with(old) {
                paths.insert(source.path.clone());
            }
        }
        if next.is_file() {
            paths.insert(old.into());
        }
        let mut error = None;
        for path in paths {
            let rel = path.strip_prefix(old).unwrap();
            let dest = if rel.as_os_str().is_empty() {
                next.into()
            } else {
                next.join(rel)
            };
            for result in [
                self.projects.rename_source(&path, &dest),
                self.files.move_path(&path, Some(&dest)),
                self.books.rename(&path, &dest),
                self.profiles.rename(&path, &dest, &mut self.tabs),
            ] {
                if let Err(e) = result {
                    error = Some(e);
                }
            }
        }
        if let Some(e) = error {
            return Err(e);
        }
        Ok(())
    }

    pub(super) fn disk_changed(&mut self, manager: &mut Manager, change: Change) {
        let mut warning = None;
        let (label, path) = match change {
            Change::Created(path) => (tr("Création terminée"), path),
            Change::Moved(old, path) => {
                if let Err(e) = self.after_move(&old, &path) {
                    warning = Some(
                        say!("Métadonnées à vérifier · {e}" => "Metadata needs checking · {e}"),
                    );
                }
                if manager
                    .clipboard
                    .as_ref()
                    .is_some_and(|(entry, _)| entry.path.starts_with(&old))
                {
                    manager.clipboard = None;
                }
                (tr("Déplacement terminé"), path)
            }
            Change::Removed(path) => {
                if let Some(s) = &mut self.projects.current {
                    for m in &mut s.data.members {
                        if m.path.starts_with(&path) {
                            m.issue = Some(tr("Source dans la corbeille du projet").into());
                        }
                    }
                }
                if manager
                    .clipboard
                    .as_ref()
                    .is_some_and(|(entry, _)| entry.path.starts_with(&path))
                {
                    manager.clipboard = None;
                }
                (tr("Dans la corbeille locale"), path)
            }
            Change::Restored(path) => {
                if let Some(s) = &mut self.projects.current {
                    for m in &mut s.data.members {
                        if m.path.starts_with(&path) && m.path.is_file() {
                            m.issue = None;
                        }
                    }
                }
                (tr("Restauration terminée"), path)
            }
        };
        let section = self.projects.explorer.section;
        self.projects.select_section(section);
        manager.navigate(path.parent().unwrap().into());
        manager.message = format!("{label} · {}", path.file_name().unwrap().to_string_lossy());
        manager.selected = Some(path);
        if let Some(e) = warning {
            manager.error = e;
        }
    }

    pub fn project_files_modal(&mut self, ctx: &Context) {
        let Some(mut m) = self.projects.manager.take() else {
            return;
        };
        if let Some(result) = Job::poll(&mut m.scan) {
            match result {
                Ok(listing) => {
                    m.listing = listing;
                    m.apply_filter();
                }
                Err(e) => m.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut m.work) {
            match result {
                Ok(change) => {
                    m.edit = None;
                    self.disk_changed(&mut m, change);
                }
                Err(e) => m.error = e.to_string(),
            }
        }
        let mut close = false;
        let mut action = None;
        let mut open = None;
        let mut add = None;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("project-disk"),
            tr("Fichiers du projet"),
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(340., 760.));
                ui.horizontal(|ui| {
                    ui.heading(tr("Fichiers du projet"));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(m.work.is_none(), Button::new(tr("Fermer")))
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                let path = m.dir.display().to_string();
                ui.add(Label::new(mono(&path, colors().accent)).truncate())
                    .on_hover_text(&path);
                ui.separator();
                if let Some(job) = &m.work {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Opération sur disque"), job));
                } else if m.edit.is_some() {
                    action = m.confirmation(ui);
                } else if let Some(s) = &self.projects.current {
                    m.browser(ui, s, &mut open, &mut add);
                }
                if !m.error.is_empty() {
                    ui.colored_label(colors().warning, &m.error);
                }
                if !m.message.is_empty() {
                    ui.label(small(&m.message).color(colors().value));
                }
            },
        );
        if close {
            return;
        }
        if modal.should_close() {
            if let Some(job) = &m.work {
                job.cancel();
            } else if m.edit.is_some() {
                m.dismiss();
            } else {
                return;
            }
        } else if let Some(task) = action {
            match self.check_disk_action(&task) {
                Err(e) => m.error = e.to_string(),
                Ok(()) => {
                    m.error.clear();
                    let root = m.root.clone();
                    m.work = Some(Job::blocking(tr("Fichiers du projet"), move |progress| {
                        root.execute(task, progress)
                    }));
                }
            }
        } else if let Some(path) = open.or_else(|| add.clone()) {
            let result = (|| -> io::Result<bool> {
                m.root.validate(&path)?;
                let item = m
                    .listing
                    .items
                    .iter()
                    .find(|e| e.path == path)
                    .ok_or_else(|| io::Error::other(tr("Entrée introuvable")))?;
                item.check()?;
                if item.dir {
                    m.navigate(path);
                    return Ok(false);
                }
                let recent = Recent {
                    mapped: self.files.options().records.applies(&path),
                    path,
                };
                if add.is_some() {
                    self.project_command(Command::AddPath(recent))?;
                    m.message = tr("Source ajoutée au projet").into();
                    Ok(false)
                } else {
                    self.project_command(Command::File(recent))?;
                    Ok(true)
                }
            })();
            match result {
                Ok(true) => return,
                Err(e) => m.error = e.to_string(),
                _ => {}
            }
        }
        if m.scan.is_some() || m.work.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        self.projects.manager = Some(m);
    }
}
