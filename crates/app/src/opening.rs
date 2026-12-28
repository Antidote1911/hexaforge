use crate::interface::say;
use crate::{App, views};
use crate::{Tab, documents::Completion, job::Job, theme::*};
use crate::{interface::tr, text_view::Syntax};
use eframe::egui::*;
use hexaforge_core::Document;
use hexaforge_editor::text::Encoding;
use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    #[default]
    Direct,
    Auto,
    Memory,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Duplicate {
    #[default]
    Activate,
    View,
    Reject,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Shortcut {
    #[default]
    Binary,
    ReadOnly,
    Reject,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(default)]
pub struct Opening {
    mode: Mode,
    mib: u64,
    pub writable: bool,
    duplicate: Duplicate,
    draft_missing: bool,
    shortcut: Shortcut,
    repeat_changes: bool,
    /// Show text files as text rather than bytes.
    text: bool,
}
impl Default for Opening {
    fn default() -> Self {
        Self {
            mode: Mode::Direct,
            mib: 64,
            writable: true,
            duplicate: Duplicate::Activate,
            draft_missing: false,
            shortcut: Shortcut::Binary,
            repeat_changes: false,
            text: true,
        }
    }
}
impl Opening {
    fn in_memory(self, size: u64) -> bool {
        match self.mode {
            Mode::Direct => false,
            Mode::Memory => true,
            Mode::Auto => size <= self.mib.saturating_mul(1 << 20),
        }
    }
    pub fn locked_for(self, path: &Path) -> io::Result<bool> {
        if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            match self.shortcut {
                Shortcut::ReadOnly => return Ok(true),
                Shortcut::Reject => {
                    return Err(io::Error::other(tr(
                        "Les raccourcis .lnk sont désactivés dans les préférences d’ouverture",
                    )));
                }
                Shortcut::Binary => {}
            }
        }
        Ok(!self.writable)
    }
    pub fn show(&mut self, ui: &mut Ui) {
        ui.strong(tr("Lecture des fichiers locaux"));
        ui.radio_value(&mut self.mode, Mode::Direct, tr("Accès direct par pages"));
        ui.label(small(tr(
            "Seules les pages consultées sont lues. Choix conseillé pour les grands fichiers.",
        )));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(&mut self.mode, Mode::Auto, tr("Charger en mémoire jusqu’à"));
            ui.add_enabled(
                self.mode == Mode::Auto,
                DragValue::new(&mut self.mib)
                    .range(1..=1_048_576)
                    .suffix(tr(" Mio")),
            );
        });
        ui.radio_value(
            &mut self.mode,
            Mode::Memory,
            tr("Toujours charger en mémoire"),
        );
        ui.label(small(tr("La lecture en arrière-plan consomme la taille du fichier en RAM. Une annulation conserve l’accès direct.")));
        ui.separator();
        ui.checkbox(
            &mut self.writable,
            tr("Autoriser les modifications à l’ouverture"),
        );
        ui.label(small(tr("Les fichiers protégés par le système restent en lecture seule. La commande Lecture seule agit ensuite sur l’onglet actif.")));
        ui.separator();
        ui.checkbox(
            &mut self.text,
            tr("Afficher les fichiers texte en mode texte"),
        );
        ui.label(small(tr(
            "Le contenu décide, pas l’extension. Au-delà de 64 Mio, le fichier s’ouvre en hexadécimal.",
        )));
        ui.separator();
        ui.strong(tr("Si le fichier est déjà ouvert"));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(
                &mut self.duplicate,
                Duplicate::Activate,
                tr("Activer l’onglet"),
            );
            ui.radio_value(&mut self.duplicate, Duplicate::View, tr("Dupliquer la vue"));
            ui.radio_value(&mut self.duplicate, Duplicate::Reject, tr("Refuser"));
        });
        ui.checkbox(
            &mut self.draft_missing,
            tr("Si le fichier est absent, créer un brouillon portant son nom"),
        );
        ui.label(small(tr(
            "Le dossier doit exister. Le premier enregistrement demande de confirmer le chemin.",
        )));
        ui.separator();
        ui.strong(tr("Raccourcis Windows (.lnk)"));
        ui.horizontal_wrapped(|ui| {
            ui.radio_value(
                &mut self.shortcut,
                Shortcut::Binary,
                tr("Ouvrir les octets"),
            );
            ui.radio_value(&mut self.shortcut, Shortcut::ReadOnly, tr("Lecture seule"));
            ui.radio_value(&mut self.shortcut, Shortcut::Reject, tr("Refuser"));
        });
        ui.label(small(tr(
            "Le raccourci est traité comme un fichier. Sa cible n’est jamais lancée.",
        )));
        ui.separator();
        ui.checkbox(
            &mut self.repeat_changes,
            tr("Après « Ignorer », avertir à chaque nouvelle modification sur disque"),
        );
        ui.add_space(6.);
        ui.label(small(tr("Ces réglages s’appliquent aux prochaines ouvertures. Les écritures sur disque nécessitent toujours un enregistrement.")));
    }
}
impl App {
    pub fn open_with(&mut self, path: PathBuf, opening: Opening) -> bool {
        match self.open_local(&path, opening) {
            Ok(()) => {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.journal.push(
                    crate::Severity::Info,
                    tr("Fichier"),
                    &format!("{} · {name}", crate::interface::tr("Ouvrir")),
                );
                true
            }
            Err(e) => {
                self.message = format!("{} — {e}", path.display());
                self.journal
                    .banner(crate::Severity::Error, "Fichier", &self.message);
                false
            }
        }
    }

    fn open_local(&mut self, path: &Path, opening: Opening) -> io::Result<()> {
        let locked = opening.locked_for(path)?;
        let (resolved, missing) = match path.canonicalize() {
            Ok(p) => (p, false),
            Err(e) if e.kind() == io::ErrorKind::NotFound && opening.draft_missing => {
                let Some(name) = path.file_name() else {
                    return Err(e);
                };
                if !matches!(path.symlink_metadata(), Err(err) if err.kind() == io::ErrorKind::NotFound)
                {
                    return Err(e);
                }
                let parent = path
                    .parent()
                    .filter(|dir| !dir.as_os_str().is_empty())
                    .unwrap_or(Path::new("."))
                    .canonicalize()?;
                if !parent.is_dir() {
                    return Err(e);
                }
                (parent.join(name), true)
            }
            Err(e) => return Err(e),
        };
        let locked = opening.locked_for(&resolved)? || locked;
        if let Some(index) = self.tabs.iter().position(|t| {
            t.doc.path() == Some(&resolved) || t.suggested_path.as_ref() == Some(&resolved)
        }) {
            if opening.duplicate == Duplicate::Reject {
                return Err(io::Error::other(tr("Ce fichier est déjà ouvert")));
            }
            self.active = index;
            self.home.hide();
            if opening.duplicate == Duplicate::View {
                self.view_command(views::Command::Duplicate)?;
            }
            return Ok(());
        }
        let mut doc = if missing {
            Document::default()
        } else {
            Document::open(&resolved)?
        };
        doc.set_locked(locked);
        let mut tab = Tab {
            doc,
            opening,
            suggested_path: missing.then_some(resolved),
            ..Default::default()
        };
        tab.language = hexaforge_models::language::Language::from_path(path);
        if (tab.language.is_some() || tab.is_script())
            && tab.doc.len() <= hexaforge_models::language::MAX_SOURCE as u64
            && let Err(e) = tab.toggle_text()
        {
            self.message = e.to_string();
        }
        if opening.text
            && !missing
            && !tab.text.visible
            && let Err(e) = tab.show_if_text()
        {
            self.message = e.to_string();
        }
        if missing {
            self.message = say!("Fichier absent · Brouillon en mémoire — {}" => "File not found · Draft in memory — {}", path.display());
        } else if let Err(e) = tab.prepare_open() {
            self.message = e.to_string();
        }
        if !missing && self.projects.project_dir().is_none() && !self.models.manual_only {
            self.launchers.opened(&tab);
        }
        self.add_tab(tab);
        Ok(())
    }
}
/// Encoding of a file that reads as text from its first bytes.
fn text_encoding(head: &[u8], whole: bool, known: bool) -> Option<Encoding> {
    if head.is_empty() {
        return None;
    }
    if let Some(encoding) = Encoding::detect(head) {
        return Some(encoding);
    }
    let control = |b: &u8| matches!(b, 0..=8 | 11 | 14..=26 | 28..=31 | 127);
    if head.iter().any(control) {
        return None;
    }
    match std::str::from_utf8(head) {
        Ok(_) => Some(Encoding::Utf8),
        // The sample may cut the last character.
        Err(e) if !whole && e.error_len().is_none() => Some(Encoding::Utf8),
        // Older text files: trust the name, but not bytes unused in Latin-1.
        Err(_) if known && !head.iter().any(|b| (0x80..0xa0).contains(b)) => Some(Encoding::Latin1),
        Err(_) => None,
    }
}
impl Tab {
    fn show_if_text(&mut self) -> io::Result<()> {
        const SAMPLE: u64 = 1 << 16;
        let len = self.doc.len();
        if len > 64 << 20 || self.doc.snapshot().has_gaps() {
            return Ok(());
        }
        let head = self.doc.snapshot().preview(0, SAMPLE)?;
        let path = self.source_path();
        let known = Syntax::detect(path) != Syntax::Plain
            || path.and_then(Path::extension).is_some_and(|e| {
                ["txt", "log", "csv", "ini", "cfg", "conf", "nfo"]
                    .iter()
                    .any(|x| e.eq_ignore_ascii_case(x))
            });
        if let Some(encoding) = text_encoding(&head, len <= SAMPLE, known) {
            self.text.open_as(encoding);
            self.toggle_text()?;
        }
        Ok(())
    }
    fn after_refresh(&mut self) {
        let len = self.doc.len();
        self.clear_columns();
        self.cursor.pos = self.cursor.pos.min(len);
        self.cursor.anchor = self.cursor.anchor.map(|i| i.min(len));
        self.cursor.cancel_partial();
        self.cursor.reveal = true;
        self.nav.job = None;
        self.external = false;
        self.disk_change = None;
        self.ignored = false;
        self.invalidate();
    }
    pub fn toggle_follow(&mut self) -> io::Result<()> {
        if self.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        let revision = self.doc.revision();
        self.doc.follow(!self.doc.following())?;
        if revision != self.doc.revision() {
            self.after_refresh();
        }
        self.cursor.cancel_partial();
        self.follow_error = None;
        self.external = self.doc.changed_on_disk();
        Ok(())
    }
    pub fn poll_file(&mut self) {
        if self.doc.following() {
            self.follow_error = None;
            match self.doc.poll_source() {
                Ok(true) => self.after_refresh(),
                Ok(false) => {}
                Err(e) => {
                    self.follow_error = Some(match e.kind() {
                        io::ErrorKind::NotFound => tr("Le fichier est introuvable").into(),
                        io::ErrorKind::PermissionDenied => {
                            tr("La lecture du fichier est interdite").into()
                        }
                        _ => e.to_string(),
                    })
                }
            }
        } else {
            let change = self.doc.disk_change();
            self.external = change.is_some();
            if !self.external || (self.opening.repeat_changes && self.disk_change != change) {
                self.ignored = false;
            }
            self.disk_change = change;
        }
    }
    pub fn prepare_open(&mut self) -> io::Result<()> {
        if self.opening.in_memory(self.doc.len()) {
            let plan = self.doc.preload()?;
            self.save = Some(Job::named(tr("Chargement en mémoire"), move |progress| {
                plan.run(progress).map(Completion::Loaded)
            }));
            self.loading = true;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    use std::time::{Duration, Instant};
    #[test]
    fn auto_uses_inclusive_threshold_and_respects_read_only_on_reload() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("file");
        std::fs::write(&path, vec![55; 1 << 20])?;
        let pref = Opening {
            mode: Mode::Auto,
            mib: 1,
            writable: false,
            ..Default::default()
        };
        assert!(pref.in_memory(1 << 20));
        assert!(!pref.in_memory((1 << 20) + 1));
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.open_with(path.clone(), pref);
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.tabs[0].loading {
            assert!(Instant::now() < deadline);
            app.poll(&ctx);
            std::thread::sleep(Duration::from_millis(1));
        }
        let t = &mut app.tabs[0];
        assert!(!t.doc.direct() && t.doc.locked() && !t.doc.dirty());
        assert_eq!(t.doc.snapshot().slice(0..2)?, [55; 2]);
        t.doc.set_locked(false);
        assert!(t.doc.capabilities().editable());
        let other = dir.path().join("large");
        std::fs::File::create(&other)?.set_len(1 << 30)?;
        app.open_with(other, pref);
        assert!(app.tabs[1].doc.direct() && app.tabs[1].doc.locked());
        Ok(())
    }

    #[test]
    fn old_preferences_and_duplicate_views_share_one_document() -> io::Result<()> {
        let mut opening: Opening = serde_json::from_str(r#"{"writable":true}"#)?;
        let d = tempfile::tempdir()?;
        let path = d.path().join("a.bin");
        std::fs::write(&path, b"x")?;
        let mut app = App::new(&Context::default());
        app.open_local(&path, opening)?;
        app.tabs[0].doc.replace(0..1, vec![8], "Test")?;
        app.new_tab();
        opening.duplicate = Duplicate::Reject;
        assert!(app.open_local(&path, opening).is_err());
        assert_eq!(app.active, 1);
        opening.duplicate = Duplicate::Activate;
        app.open_local(&path, opening)?;
        assert_eq!(app.active, 0);
        opening.duplicate = Duplicate::View;
        app.open_local(&path, opening)?;
        assert!(app.views.has_multiple(app.tabs[0].id));
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs[0].doc.dirty());
        Ok(())
    }

    #[test]
    fn missing_path_is_a_draft_until_save_and_shortcuts_respect_the_policy() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("absent.bin");
        let mut app = App::new(&Context::default());
        let mut options = Opening::default();
        assert!(app.open_local(&path, options).is_err());
        options.draft_missing = true;
        app.open_local(&path, options)?;
        app.open_local(&path, options)?;
        assert_eq!(app.tabs.len(), 1);
        assert_eq!(app.tabs[0].title(), "absent.bin");
        assert_eq!(app.tabs[0].source_path(), None);
        assert!(!path.exists());
        assert!(app.open_local(&path.join("nested"), options).is_err());
        let link = d.path().join("Windows.LnK");
        std::fs::write(&link, b"example")?;
        options.shortcut = Shortcut::Reject;
        assert!(app.open_local(&link, options).is_err());
        options.shortcut = Shortcut::ReadOnly;
        app.open_local(&link, options)?;
        assert_eq!(app.tabs.len(), 2);
        assert!(app.tabs[1].doc.locked());
        assert_eq!(app.tabs[1].doc.snapshot().slice(0..7)?, b"example");
        Ok(())
    }

    #[test]
    fn text_files_open_as_text_whatever_their_name() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut app = App::new(&Context::default());
        let mut long = vec![b'a'; (1 << 16) - 1];
        long.extend("é fin".as_bytes());
        for (name, data, expected) in [
            ("notes.md", "# Été\n".as_bytes(), Some(Encoding::Utf8)),
            ("sans-extension", b"un\r\ndeux\tfin", Some(Encoding::Utf8)),
            ("coupe.txt", &long, Some(Encoding::Utf8)),
            ("large.txt", b"\xff\xfea\0", Some(Encoding::Utf16Le)),
            ("ancien.txt", b"\xe9t\xe9", Some(Encoding::Latin1)),
            ("ancien.bin", b"\xe9t\xe9", None),
            ("faux.txt", b"abc\0def", None),
            ("vide.txt", b"", None),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, data)?;
            app.open_local(&path, Opening::default())?;
            let t = &app.tabs[app.active];
            let shown = t.text.visible.then_some(t.text.encoding);
            assert!(shown == expected, "{name}");
            assert!(!t.doc.dirty());
        }
        let path = dir.path().join("octets.md");
        std::fs::write(&path, b"texte")?;
        let bytes = Opening {
            text: false,
            ..Default::default()
        };
        app.open_local(&path, bytes)?;
        assert!(!app.tabs[app.active].text.visible);
        Ok(())
    }

    #[test]
    fn ignored_change_only_reappears_for_a_different_stamp_if_configured() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("suivi");
        std::fs::write(&path, b"1")?;
        for repeat in [false, true] {
            let mut t = Tab {
                doc: Document::open(&path)?,
                ..Default::default()
            };
            t.opening.repeat_changes = repeat;
            let original = t.doc.len();
            std::fs::write(&path, vec![1; original as usize + 1])?;
            t.poll_file();
            assert!(t.external && !t.ignored);
            t.ignored = true;
            t.poll_file();
            assert!(t.external && t.ignored);
            std::fs::write(&path, vec![2; original as usize + 2])?;
            t.poll_file();
            assert_eq!(t.ignored, !repeat);
            assert!(t.external && t.doc.changed_on_disk());
            assert_eq!(t.doc.len(), original);
        }
        Ok(())
    }

    #[test]
    fn following_a_file_cancels_stale_matches_and_bounds_the_caret() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("tracked.bin");
        std::fs::write(&path, b"0123456789")?;
        let mut app = App::new(&Context::default());
        app.open(path.clone());
        let t = &mut app.tabs[0];
        t.toggle_follow()?;
        t.cursor.select(7..10);
        t.search.query = "31".into();
        t.start_search()?;
        std::fs::write(&path, b"12")?;
        t.poll_file();
        assert_eq!(t.cursor.pos, 2);
        assert!(t.cursor.selection(2).is_none());
        assert!(t.search.job.is_none());
        std::fs::remove_file(&path)?;
        t.poll_file();
        assert!(t.follow_error.is_some());
        std::fs::write(&path, b"1234")?;
        t.poll_file();
        assert!(t.follow_error.is_none());
        assert_eq!(t.doc.len(), 4);
        t.toggle_follow()?;
        std::fs::write(&path, b"12345")?;
        t.poll_file();
        assert!(t.external);
        assert_eq!(t.doc.len(), 4);
        Ok(())
    }
}
