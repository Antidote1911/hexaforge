use crate::interface::say;
use crate::interface::tr;
mod diagnostic;
mod store;
mod window;

use super::*;
use hexaforge_core::recovery::Info;
use serde::{Deserialize, Serialize};
use std::path::Path;
use store::{Category, Entry, Live};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Limits {
    count: usize,
    mib: u64,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    enabled: bool,
    delay: u64,
    pub keep_on_close: bool,
    auto: Limits,
    kept: Limits,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: true,
            delay: 3,
            keep_on_close: false,
            auto: Limits {
                count: 40,
                mib: 512,
            },
            kept: Limits {
                count: 40,
                mib: 512,
            },
        }
    }
}
impl Options {
    pub fn show(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.enabled, tr("Protéger après"));
            ui.add_enabled(
                self.enabled,
                DragValue::new(&mut self.delay).range(1..=600).suffix(" s"),
            );
            ui.label(tr("d’inactivité"));
        });
        ui.checkbox(
            &mut self.keep_on_close,
            tr("Garder pour plus tard par défaut à la fermeture"),
        );
        ui.add_space(6.);
        ui.label(small(tr("Limites de stockage par catégorie")));
        egui::Grid::new("recovery-limits")
            .spacing([14., 6.])
            .show(ui, |ui| {
                for (name, limits) in [
                    (tr("Automatiques"), &mut self.auto),
                    (tr("Conservés"), &mut self.kept),
                ] {
                    ui.label(name);
                    ui.add(
                        DragValue::new(&mut limits.count)
                            .range(1..=10000)
                            .suffix(tr(" fichiers")),
                    );
                    ui.add(
                        DragValue::new(&mut limits.mib)
                            .range(1..=1_048_576)
                            .suffix(tr(" Mio")),
                    );
                    ui.end_row();
                }
            });
        ui.add_space(6.);
        ui.label(small(tr("Les journaux contiennent les modifications en clair. Aucune ancienne récupération n’est supprimée pour faire de la place.")));
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    base: crate::addressing::Base,
    revision: u64,
    last: u64,
    big: bool,
    locked: bool,
}
impl Key {
    fn of(t: &Tab) -> Self {
        Self {
            base: t.base,
            revision: t.doc.revision(),
            last: t
                .doc
                .history_step(t.doc.history_len() - 1)
                .unwrap()
                .revision,
            big: t.big,
            locked: t.doc.locked(),
        }
    }
}
#[derive(Default)]
pub struct Protection {
    live: Option<Live>,
    protected: Option<Key>,
    pending: Option<(Key, Instant)>,
    writing: Option<Job<Live>>,
    error: Option<String>,
    settings: Option<Options>,
}

impl Tab {
    fn journal(&self, root: &Path, category: Category, options: Options) -> io::Result<Job<Live>> {
        let plan = self
            .doc
            .recovery_plan(self.title(), self.cursor.pos, self.big)?
            .with_address_base(self.base.0);
        let root = root.to_owned();
        let old = self.protection.live.as_ref().map(|l| l.path.clone());
        Ok(Job::blocking(
            format!("Journal · {}", self.title()),
            move |progress| store::write(&root, category, plan, &options, old.as_deref(), progress),
        ))
    }
    pub fn protect(&mut self, root: Option<&Path>, options: Options, ctx: &Context) {
        let Some(root) = root else { return };
        if !self.doc.dirty() {
            self.protection = Protection::default();
            return;
        }
        let key = Key::of(self);
        let state = &mut self.protection;
        if state.settings != Some(options) {
            state.settings = Some(options);
            state.error = None;
            state.pending = None;
            state.writing = None;
        }
        if state.protected == Some(key) || !options.enabled {
            state.writing = None;
            state.pending = None;
            state.error = None;
            return;
        }
        if state.pending.is_none_or(|(k, _)| k != key) {
            state.writing = None;
            state.pending = Some((key, Instant::now()));
            state.error = None;
        }
        if let Some(result) = Job::poll(&mut state.writing) {
            match result {
                Ok(live) => {
                    state.live = Some(live);
                    state.protected = Some(key);
                    state.pending = None;
                }
                Err(e) => state.error = Some(e.to_string()),
            }
            return;
        }
        if state.writing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(80));
            return;
        }
        if state.error.is_some() || self.save.is_some() {
            return;
        }
        let delay = Duration::from_secs(options.delay.min(600));
        let elapsed = state.pending.unwrap().1.elapsed();
        if elapsed < delay {
            ctx.request_repaint_after(delay - elapsed);
            return;
        }
        match self.journal(root, Category::Auto, options) {
            Ok(job) => self.protection.writing = Some(job),
            Err(e) => self.protection.error = Some(e.to_string()),
        }
        ctx.request_repaint_after(Duration::from_millis(60));
    }
    pub fn protection_status(&mut self, ui: &mut Ui, options: Option<Options>) -> bool {
        let key = Key::of(self);
        let state = &mut self.protection;
        if let Some(error) = state.error.as_ref() {
            if ui
                .button(RichText::new(tr("Échec du journal")).color(colors().warning))
                .on_hover_text(say!("{error}\nCliquer pour réessayer" => "{error}\nClick to retry"))
                .clicked()
            {
                state.error = None;
            }
            return false;
        }
        let (name, color, hint) = match options {
            None => (
                tr("Journal indisponible"),
                colors().warning,
                tr("Aucun dossier de récupération accessible"),
            ),
            Some(o) if !o.enabled => (
                tr("Journal désactivé"),
                colors().muted,
                tr("La récupération automatique est désactivée"),
            ),
            _ if !self.doc.dirty() => (
                tr("Journal"),
                colors().muted,
                tr("Récupération automatique activée"),
            ),
            _ if state.protected == Some(key) => (
                tr("Protégé"),
                colors().value,
                tr("Modifications inscrites dans le journal local"),
            ),
            _ if state.writing.is_some() => (
                tr("Journal en cours"),
                colors().accent,
                tr("Écriture des modifications dans le journal local"),
            ),
            _ => (
                tr("Journal en attente"),
                colors().muted,
                tr("Les modifications ne sont pas encore protégées"),
            ),
        };
        ui.add(Button::new(RichText::new(name).color(color).size(12.)).frame(false))
            .on_hover_text(say!("{hint}\nOuvrir les préférences de fichiers" => "{hint}\nOpen file preferences"))
            .clicked()
    }
}

type Loaded = (Live, Info, Document);
#[derive(Default)]
pub struct Manager {
    pub root: Option<PathBuf>,
    keeping: Option<Job<Live>>,
    window: Option<List>,
    loading: Option<Job<Loaded>>,
    queue: Vec<PathBuf>,
    errors: Vec<String>,
}
#[derive(Default)]
struct List {
    incident: Option<diagnostic::Diagnostic>,
    incident_error: Option<String>,
    entries: Vec<Entry>,
    confirm: bool,
}
fn folder() -> Option<PathBuf> {
    if let Some(data) = crate::config::portable::data() {
        return Some(data.join("recovery"));
    }
    dirs::data_local_dir().map(|dir| dir.join("hexaforge/recovery"))
}
pub fn install_diagnostics() {
    if let Some(root) = folder() {
        diagnostic::install(root);
    }
}

impl Manager {
    pub fn active(&self) -> bool {
        self.window.is_some() || self.loading.is_some() || self.keeping.is_some()
    }
    pub fn keeping(&self) -> bool {
        self.keeping.is_some()
    }
    fn folder(&self) -> io::Result<&Path> {
        self.root
            .as_deref()
            .ok_or_else(|| io::Error::other(tr("Répertoire de récupération indisponible")))
    }
    pub fn list(&mut self, startup: bool) -> io::Result<()> {
        let entries = store::list(self.folder()?)?;
        let (incident, incident_error) = match diagnostic::Diagnostic::read(self.folder()?, startup)
        {
            Ok(report) => (report, None),
            Err(err) => (
                None,
                Some(say!("Diagnostic illisible · {err}" => "Unreadable diagnostics · {err}")),
            ),
        };
        if startup && entries.is_empty() && incident.is_none() {
            return Ok(());
        }
        self.window = Some(List {
            incident,
            incident_error,
            entries,
            confirm: false,
        });
        Ok(())
    }
    pub fn startup(&mut self) -> io::Result<()> {
        self.root = folder();
        self.list(true)
    }
}
impl App {
    pub fn keep(&mut self) -> io::Result<()> {
        let t = &mut self.tabs[self.active];
        t.protection.writing = None;
        self.recovery.keeping = Some(t.journal(
            self.recovery.folder()?,
            Category::Kept,
            self.files.options().recovery,
        )?);
        Ok(())
    }
    pub fn close_dirty(&mut self) {
        if !self.files.options().recovery.keep_on_close {
            self.prompt = Some(Dialog::Close.into());
        } else if let Err(e) = self.keep() {
            self.stop_close(e);
            self.prompt = Some(Dialog::Close.into());
        }
    }
    pub fn stop_close(&mut self, e: io::Error) {
        self.quitting = false;
        self.batch = None;
        self.message = e.to_string();
    }
    fn recovered(&mut self, (mut live, info, doc): Loaded) -> io::Result<()> {
        let matching = doc
            .path()
            .and_then(|path| self.tabs.iter().position(|t| t.doc.path() == Some(path)));
        if let Some(i) = matching
            && (self.tabs[i].doc.dirty()
                || self.tabs[i].save.is_some()
                || self.tabs[i].doc.history_len() > 1)
        {
            return Err(io::Error::other(say!(
                "{} contient déjà des modifications ou un historique. Fermez d’abord cet onglet." => "{} already contains changes or history. Close that tab first.",
                info.title
            )));
        }
        let mut tab = Tab {
            doc,
            big: info.big,
            base: crate::addressing::Base(info.base),
            ..Default::default()
        };
        if tab.doc.path().is_none() {
            self.serial += 1;
            tab.untitled = self.serial;
        }
        tab.cursor.go(info.cursor, false, tab.doc.len());
        live.retain = false;
        tab.protection.live = Some(live);
        tab.protection.protected = Some(Key::of(&tab));
        if let Some(i) = matching {
            self.books.attach(&mut tab);
            self.tabs[i] = tab;
            self.active = i;
        } else {
            self.add_tab(tab);
        }
        Ok(())
    }
    pub fn poll_recovery(&mut self, ctx: &Context) {
        if let Some(result) = Job::poll(&mut self.recovery.keeping) {
            match result {
                Ok(mut live) => {
                    live.retain = true;
                    self.remove();
                }
                Err(e) => self.stop_close(e),
            }
        }
        if let Some(result) = Job::poll(&mut self.recovery.loading)
            && let Err(e) = result.and_then(|data| self.recovered(data))
        {
            if e.kind() == io::ErrorKind::Interrupted {
                self.recovery.queue.clear();
            }
            self.recovery.errors.push(e.to_string());
        }
        if self.recovery.loading.is_none() {
            if let Some(path) = self.recovery.queue.pop() {
                self.recovery.loading = Some(Job::named(
                    tr("Restauration du document"),
                    move |progress| store::load(&path, progress),
                ));
            } else if !self.recovery.errors.is_empty() {
                self.message = std::mem::take(&mut self.recovery.errors).join("  ·  ");
            }
        }
        if self.recovery.loading.is_some() || self.recovery.keeping.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, thread};

    fn plan() -> hexaforge_core::recovery::Plan {
        let mut doc = Document::default();
        doc.replace(0..0, vec![42], "Collage").unwrap();
        doc.recovery_plan("Exemple".into(), 0, false).unwrap()
    }
    #[test]
    fn concurrent_instances_quota_and_explicit_deletion() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let options = Options {
            auto: Limits { count: 1, mib: 1 },
            ..Default::default()
        };
        let write = |category, old: Option<&Path>| {
            store::write(root, category, plan(), &options, old, |_, _| true)
        };
        let first = write(Category::Auto, None)?;
        assert!(store::list(root)?.is_empty());
        assert_eq!(
            store::delete(&first.path).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        assert!(write(Category::Auto, None).is_err());
        let next = write(Category::Auto, Some(&first.path))?;
        drop(first);
        let mut kept = write(Category::Kept, None)?;
        kept.retain = true;
        drop(kept);
        let list = store::list(root)?;
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].category, Category::Kept);
        let (live, _, restored) = store::load(&list[0].path, |_, _| true)?;
        assert!(store::list(root)?.is_empty());
        assert_eq!(restored.snapshot().slice(0..1)?, [42]);
        drop(restored);
        drop(live);
        store::delete(&list[0].path)?;
        assert!(store::list(root)?.is_empty());
        assert!(next.path.is_file());
        Ok(())
    }

    fn wait(mut ready: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn auto_journal_tracks_latest_revision_and_cleans_up_after_undo() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut t = Tab::default();
        let options = Options {
            delay: 0,
            ..Default::default()
        };
        t.doc.replace(0..0, vec![1, 2], "Collage")?;
        for i in 1..=2 {
            wait(|| {
                t.protect(Some(dir.path()), options, &ctx);
                t.protection.protected == Some(Key::of(&t))
            });
            assert_eq!(t.doc.revision(), i);
            if i == 1 {
                t.doc.replace(0..1, vec![5], "Collage")?;
            }
        }
        let path = t.protection.live.as_ref().unwrap().path.clone();
        assert!(path.exists());
        t.doc.restore(0)?;
        t.protect(Some(dir.path()), options, &ctx);
        assert!(!path.exists());
        assert!(store::list(dir.path())?.is_empty());
        Ok(())
    }

    #[test]
    fn keep_all_and_restore_untitled_tabs_with_undo() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        let root = dir.path();
        app.recovery.root = Some(root.to_owned());
        for i in 0..2 {
            if i == 1 {
                app.new_tab();
            }
            app.tabs[i]
                .doc
                .replace(0..0, vec![i as u8 + 10], "Collage")?;
        }
        app.files.set_keep_for_tests();
        app.begin_batch(Action::CloseAll)?;
        wait(|| {
            app.poll(&ctx);
            !app.recovery.keeping() && app.batch.is_none()
        });
        let entries = store::list(root)?;
        assert_eq!(entries.len(), 2);
        assert_eq!(app.tabs.len(), 1);
        assert!(!app.tabs[0].doc.dirty());
        app.recovery.queue = entries.iter().map(|e| e.path.clone()).collect();
        wait(|| {
            app.poll(&ctx);
            !app.recovery.active() && app.recovery.queue.is_empty()
        });
        assert_eq!(app.tabs.len(), 2);
        assert!(
            app.tabs
                .iter()
                .all(|t| t.doc.dirty() && t.doc.path().is_none())
        );
        assert!(store::list(root)?.is_empty());
        for t in &mut app.tabs {
            t.doc.undo();
            assert!(t.doc.is_empty() && !t.doc.dirty());
        }
        app.poll(&ctx);
        assert!(entries.iter().all(|e| !e.path.exists()));
        Ok(())
    }

    #[test]
    fn keep_failure_keeps_the_tab_and_cancels_exit() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let ctx = Context::default();
        let root = dir.path().join("not-a-directory");
        fs::write(&root, b"occupied")?;
        let mut app = App::new(&ctx);
        app.recovery.root = Some(root);
        app.files.set_keep_for_tests();
        app.tabs[0].doc.replace(0..0, b"xx".to_vec(), "Collage")?;
        app.quit(&ctx);
        wait(|| {
            app.poll(&ctx);
            !app.recovery.keeping()
        });
        assert!(!app.exit && !app.quitting && !app.message.is_empty());
        assert!(app.tabs[0].doc.dirty());
        Ok(())
    }
}
