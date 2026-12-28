use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    Rename,
    Trash,
    Mail,
}
use FileAction::*;
impl FileAction {
    pub fn enabled(self, t: &Tab) -> bool {
        if self == Mail {
            return cfg!(target_os = "linux") && t.source_path().is_some() && t.save.is_none();
        }
        t.doc.path().is_some()
            && t.save.is_none()
            && !t.doc.following()
            && !t.external
            && (self != Trash
                || (cfg!(target_os = "linux")
                    && !t.doc.dirty()
                    && t.cursor.high.is_none()
                    && t.cursor.digits.is_empty()))
    }
}
pub struct FileRequest {
    id: timeline::TabId,
    operation: FileAction,
    path: PathBuf,
    name: String,
}
impl FileRequest {
    pub fn new(operation: FileAction, t: &Tab) -> io::Result<Self> {
        if !operation.enabled(t) {
            return Err(io::Error::other(tr(
                "Vérifiez les modifications, le suivi et la disponibilité du fichier enregistré",
            )));
        }
        let path = system_path(t, false)?;
        Ok(Self {
            id: t.id,
            operation,
            path,
            name: t.source_name(),
        })
    }
    pub fn show(&mut self, ui: &mut Ui, first: bool) -> (&'static str, bool, bool) {
        ui.set_width((ui.ctx().content_rect().width() - 60.).clamp(345., 520.));
        ui.heading(match self.operation {
            Rename => tr("Renommer le fichier sur disque"),
            Trash => tr("Mettre le fichier à la corbeille ?"),
            Mail => tr("Préparer un courriel avec le fichier ?"),
        });
        ui.add_space(6.);
        ui.add(
            Label::new(mono(self.path.display().to_string(), colors().accent))
                .selectable(true)
                .wrap(),
        );
        ui.add_space(8.);
        match self.operation {
            Rename => {
                ui.label(tr("Nouveau nom dans le même dossier"));
                let input = ui.add(
                    TextEdit::singleline(&mut self.name)
                        .desired_width(f32::INFINITY)
                        .char_limit(255),
                );
                if first {
                    input.request_focus();
                }
                ui.label(small(tr("Les octets modifiés restent en mémoire. Aucun fichier existant ne sera remplacé.")));
                (
                    tr("Renommer"),
                    !self.name.trim().is_empty()
                        && self.path.file_name() != Some(self.name.as_ref()),
                    true,
                )
            }
            Trash => {
                ui.label(tr("Le bureau déplacera le fichier dans la corbeille. Toutes ses vues seront fermées et l’historique d’édition sera perdu."));
                ui.label(small(tr(
                    "Vous pourrez le restaurer depuis la corbeille du bureau.",
                )));
                (tr("Mettre à la corbeille"), true, false)
            }
            Mail => {
                ui.label(tr("L’application de messagerie s’ouvrira avec la version enregistrée sur disque en pièce jointe. Les modifications en mémoire restent dans l’éditeur."));
                ui.label(small(tr(
                    "Vous choisissez le destinataire et décidez de l’envoi dans la messagerie.",
                )));
                (tr("Ouvrir la messagerie"), true, false)
            }
        }
    }
}
fn command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    cmd
}
fn compose(path: &Path) -> Command {
    let mut cmd = command("xdg-email");
    cmd.arg("--attach").arg(path);
    cmd
}
fn run(mut cmd: Command) -> io::Result<()> {
    let out = cmd.output()?;
    if out.status.success() {
        return Ok(());
    }
    let reason = String::from_utf8_lossy(&out.stderr);
    Err(io::Error::other(say!(
        "Opération refusée par le bureau ({}) · {}" => "Operation rejected by the desktop ({}) · {}",
        out.status,
        reason.trim().chars().take(350).collect::<String>()
    )))
}
impl App {
    pub fn apply_file(&mut self, request: &FileRequest) -> io::Result<()> {
        let t = &self.tabs[self.active];
        let old = request.path.as_path();
        if request.id != t.id
            || t.source_path() != Some(old)
            || !request.operation.enabled(t)
            || t.doc.changed_on_disk()
        {
            return Err(io::Error::other(tr(
                "La source a changé. Vérifiez le fichier avant de continuer.",
            )));
        }
        if request.operation == Mail {
            let cmd = compose(old);
            self.launches.push(Job::spawn(move |_| run(cmd)));
            return Ok(());
        }
        if self
            .tabs
            .iter()
            .any(|other| other.id != t.id && other.source_path() == Some(old))
        {
            return Err(io::Error::other(tr(
                "Fermez les autres documents liés à ce fichier avant de continuer",
            )));
        }
        if request.operation == Trash {
            self.closing = Some(self.active);
            let path = request.path.clone();
            let mut cmd = command("gio");
            cmd.args(["trash", "--"]).arg(&path);
            self.tabs[self.active].save = Some(Job::finishing(
                tr("Déplacement à la corbeille"),
                move |_| {
                    run(cmd)?;
                    Ok(Completion::Trashed(path))
                },
            ));
            return Ok(());
        }
        let name = Path::new(&request.name);
        if name.file_name() != Some(name.as_os_str())
            || request.name.trim().is_empty()
            || request.name.contains(['/', '\\'])
            || request.name.chars().any(char::is_control)
        {
            return Err(io::Error::other(tr(
                "Saisissez un nom de fichier sans chemin",
            )));
        }
        let next = old.with_file_name(name);
        if next == old {
            return Ok(());
        }
        if self
            .tabs
            .iter()
            .any(|other| other.source_path() == Some(&next))
        {
            return Err(io::Error::other(tr("La destination est déjà ouverte")));
        }
        if self.books.annotated().any(|entry| entry.path == next) {
            return Err(io::Error::other(tr(
                "Ce chemin contient déjà des signets. Choisissez un autre nom pour les conserver.",
            )));
        }
        self.projects.check_rename(old, &next)?;
        self.books.flush(&mut self.tabs[self.active])?;
        let t = &mut self.tabs[self.active];
        let next = t.doc.rename_file(name)?;
        t.protection = Default::default();
        t.language = hexaforge_models::language::Language::from_path(&next);
        self.message = say!("Fichier renommé — {}" => "File renamed — {}", next.display());
        let mut errors = Vec::new();
        for r in [
            self.files.move_path(old, Some(&next)),
            self.books.rename(old, &next),
            self.profiles.rename(old, &next, &mut self.tabs),
            self.projects.rename_source(old, &next),
        ] {
            if let Err(e) = r {
                errors.push(e.to_string());
            }
        }
        if !errors.is_empty() {
            self.message.push_str(&say!(
                " · Métadonnées à vérifier — {}" => " · Metadata to check — {}",
                errors.join(" · ")
            ));
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    #[test]
    fn rename_carries_bookmarks_cursor_and_recent_file_without_writing_edits() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let before = d.path().join("essai.bin");
        fs::write(&before, b"0123456789")?;
        let mut app = App::new(&Context::default());
        app.open(before.clone());
        app.tabs[0].cursor.select(3..6);
        app.tabs[0].toggle_mark()?;
        app.tabs[0].doc.replace(0..1, vec![42], "Test")?;
        let mut request = FileRequest::new(Rename, &app.tabs[0])?;
        request.name = "nouveau nom.dat".into();
        app.apply_file(&request)?;
        let after = d.path().join(&request.name);
        let t = &app.tabs[0];
        assert!(!before.exists() && t.doc.dirty());
        assert_eq!(t.cursor.selection(10), Some(3..6));
        assert_eq!(fs::read(&after)?, b"0123456789");
        assert_eq!(app.files.recent()[0].path, after);
        assert!(app.books.annotated().any(|entry| entry.path == after));
        assert!(FileRequest::new(Trash, t).is_err());
        assert!(app.apply_file(&request).is_err());
        Ok(())
    }
    #[test]
    fn attachment_is_one_argument_and_composer_has_no_recipient() {
        let name = Path::new("/tmp/mes essais #2.bin");
        let cmd = compose(name);
        assert_eq!(cmd.get_program(), "xdg-email");
        assert_eq!(
            cmd.get_args().collect::<Vec<_>>(),
            ["--attach", "/tmp/mes essais #2.bin"]
        );
    }
}
