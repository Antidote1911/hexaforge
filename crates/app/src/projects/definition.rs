//! Edit the project structure without reading a linked workspace or writing the original XML.
use super::{App, Job, Manifest, Section, Session, exchange, storage};
use crate::interface::say;
use crate::interface::tr;
use crate::{theme::*, widgets};
use eframe::egui::*;
use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    time::Duration,
};

struct Checked {
    data: Manifest,
    added: usize,
    removed: usize,
    missing: usize,
}

impl Checked {
    fn parse(
        root: &Path,
        text: &str,
        previous: &Manifest,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        let mut data = exchange::definition(root, text.as_bytes())?;
        let mut old = HashMap::new();
        for (i, m) in previous.members.iter().enumerate() {
            if old.insert(&m.path, i).is_some() {
                return Err(io::Error::other(tr(
                    "Plusieurs vues du même chemin ne peuvent pas être distinguées en XML",
                )));
            }
        }
        let mut indices = vec![None; previous.members.len()];
        let mut added = 0;
        let mut missing = 0;
        let count = data.members.len() as u64;
        for (i, m) in data.members.iter_mut().enumerate() {
            if !progress(i as u64, count.max(1)) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Vérification annulée"),
                ));
            }
            if let Some(&j) = old.get(&m.path) {
                indices[j] = Some(i);
                let group = std::mem::take(&mut m.group);
                *m = previous.members[j].clone();
                m.group = group;
            } else {
                added += 1;
            }
            if !m.path.is_file() {
                m.issue = Some(tr("Source introuvable").into());
                missing += 1;
            }
        }
        data.active = previous.active;
        data.model = previous.model;
        data.detached.clone_from(&previous.detached);
        for detached in &mut data.detached {
            if !data.groups.contains(&detached.group) {
                detached.group.clear();
            }
        }
        data.remap_links(|old| indices[old]);
        data.validate()?;
        let removed = indices.iter().filter(|v| v.is_none()).count();
        Ok(Self {
            data,
            added,
            removed,
            missing,
        })
    }
}

pub(super) struct Editor {
    path: PathBuf,
    text: String,
    initial: String,
    checking: Option<Job<Checked>>,
    checked: Option<Checked>,
    error: String,
    note: String,
    discard: bool,
}
impl Editor {
    pub fn new(s: &Session) -> io::Result<Self> {
        let root = s
            .path
            .parent()
            .ok_or_else(|| io::Error::other(tr("Dossier parent absent")))?;
        let imported = s
            .path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("1pj"))
            && s.pending.is_none();
        let initial = if imported {
            std::str::from_utf8(&s.version)
                .map_err(|_| io::Error::other(tr("XML non UTF-8")))?
                .to_owned()
        } else {
            exchange::project_xml(&s.data, root, s.data.workspace)?
        };
        if initial.len() as u64 > storage::MAX_JSON {
            return Err(io::Error::other(tr("Définition supérieure à 16 Mio")));
        }
        Ok(Self {
            path: s.path.clone(),
            text: initial.clone(),
            initial,
            checking: None,
            checked: None,
            error: String::new(),
            note: String::new(),
            discard: false,
        })
    }

    fn invalidate(&mut self) {
        self.checking = None;
        self.checked = None;
        self.error.clear();
        self.note.clear();
        self.discard = false;
    }

    fn verify(&mut self, data: &Manifest) {
        self.invalidate();
        let previous = data.clone();
        let text = self.text.clone();
        let root = self.path.parent().unwrap().to_owned();
        self.checking = Some(Job::named(
            tr("Définition XML du projet"),
            move |progress| Checked::parse(&root, &text, &previous, progress),
        ));
    }

    fn write_copy(&self, path: &Path) -> io::Result<()> {
        let checked = self
            .checked
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Vérifiez la définition avant la copie")))?;
        if checked.data.members.iter().any(|m| m.mapped.is_some()) {
            return Err(io::Error::other(tr(
                "Convertissez les images importées en binaires pour 010 Editor.",
            )));
        }
        let root = path
            .parent()
            .ok_or_else(|| io::Error::other(tr("Dossier parent absent")))?;
        exchange::stage(root, self.text.clone())?
            .persist_noclobber(path)
            .map_err(|e| e.error)?;
        Ok(())
    }

    fn copy(&mut self) {
        if let Some(mut path) = crate::locations::Xml
            .dialog()
            .set_directory(self.path.parent().unwrap())
            .add_filter(tr("Projet 010 Editor"), &["1pj"])
            .set_file_name("Copie.1pj")
            .save_file()
        {
            if !path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("1pj"))
            {
                path.as_mut_os_string().push(".1pj");
            }
            self.error.clear();
            match self.write_copy(&path) {
                Ok(()) => {
                    self.initial.clone_from(&self.text);
                    self.note = say!("Copie enregistrée · {}" => "Copy saved · {}", path.display());
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                    self.error = tr("Choisissez un nom de fichier libre.").into()
                }
                Err(e) => self.error = e.to_string(),
            }
        }
    }

    fn form(&mut self, ui: &mut Ui, current: &Manifest) -> (bool, bool) {
        ui.heading(tr("Définition XML du projet"));
        let parent = self.path.parent().unwrap().display().to_string();
        ui.add(
            Label::new(small(
                say!("Dossier de référence   {parent}" => "Reference folder   {parent}"),
            ))
            .truncate(),
        )
        .on_hover_text(parent);
        ui.label(small(tr("Les chemins relatifs partent du dossier du projet. Le fichier .1wk associé n’est pas chargé.")));
        ui.separator();
        let height = (ui.ctx().content_rect().height() - 365.).clamp(95., 475.);
        ScrollArea::both()
            .id_salt("xml-text")
            .max_height(height)
            .show(ui, |ui| {
                let edit = TextEdit::multiline(&mut self.text)
                    .code_editor()
                    .desired_width(ui.available_width())
                    .desired_rows(15)
                    .char_limit(storage::MAX_JSON as usize);
                if ui.add(edit).changed() {
                    self.invalidate();
                }
            });
        if let Some(job) = &self.checking {
            ui.horizontal(|ui| widgets::progress(ui, tr("Vérification"), job));
            ui.ctx().request_repaint_after(Duration::from_millis(40));
        }
        if let Some(checked) = &self.checked {
            let color = if checked.removed > 0 || checked.missing > 0 {
                colors().warning
            } else {
                colors().value
            };
            ui.colored_label(color, say!("Sources   {}    ·    Ajouts   {}    ·    Retraits   {}    ·    Introuvables   {}" => "Sources   {}    ·    Added   {}    ·    Removed   {}    ·    Not found   {}",
                checked.data.members.len(), checked.added, checked.removed, checked.missing));
            ui.label(small(tr("Appliquer modifie l’organisation et les options du projet. Les onglets et les fichiers restent en place.")));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if !self.note.is_empty() {
            ui.label(small(&self.note));
        }
        ui.separator();
        let mut apply = false;
        let mut close = false;
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(self.checking.is_none(), Button::new(tr("Vérifier"))).clicked() {
                self.verify(current);
            }
            let valid = self.checked.is_some();
            apply = ui.add_enabled(valid, Button::new(tr("Appliquer au projet"))).clicked();
            if ui.add_enabled(valid, Button::new(tr("Enregistrer une copie .1pj…"))).on_hover_text(
                tr("Copie exacte du texte, sans espace lié. Dans un autre dossier, adaptez les chemins relatifs.")
            ).clicked() {
                self.copy();
            }
            close = ui.button(tr("Fermer")).clicked();
        });
        if self.discard {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(colors().warning, tr("Modifications XML non appliquées."));
                if ui.button(tr("Abandonner")).clicked() {
                    close = true;
                    self.initial.clone_from(&self.text);
                }
                if ui.button(tr("Continuer l’édition")).clicked() {
                    self.discard = false;
                }
            });
        }
        (apply, close)
    }
}

impl App {
    pub fn project_definition_modal(&mut self, ctx: &Context) {
        let Some(mut edit) = self.projects.definition.take() else {
            return;
        };
        let Some(s) = &mut self.projects.current else {
            return;
        };
        if s.path != edit.path {
            return;
        }
        if let Some(r) = Job::poll(&mut edit.checking) {
            match r {
                Ok(v) => edit.checked = Some(v),
                Err(e) => edit.error = e.to_string(),
            }
        }
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("project-definition"),
            tr("Définition XML du projet"),
            |ui| {
                ui.set_width((ctx.content_rect().width() - 72.).clamp(280., 820.));
                edit.form(ui, &s.data)
            },
        );
        let (apply, close) = modal.inner;
        if apply && let Some(checked) = edit.checked {
            s.data = checked.data;
            s.changed();
            self.projects.explorer.select(Section::Project);
            self.message = tr("Définition XML appliquée · originaux conservés").into();
            return;
        }
        if close || modal.should_close() {
            if edit.initial == edit.text {
                return;
            }
            edit.discard = true;
        }
        self.projects.definition = Some(edit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projects::storage::{Detached, View};
    use std::fs;

    #[test]
    fn checking_definition_preserves_views_and_repairs_references_without_loading_the_workspace()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut data = Manifest::default();
        for file in ["sample.bin", "deleted.bin", "model.bt"] {
            fs::write(root.join(file), "old")?;
            data.add(root.join(file), None)?;
        }
        data.groups.push("Ancien".into());
        data.active = Some(0);
        data.model = Some((2, 0));
        data.members[0].view = Some(View::positioned(3, Some(1), true));
        data.detached.push(Detached {
            name: "saved".into(),
            mapped: None,
            group: "Ancien".into(),
            view: Some(View::positioned(7, None, false)),
            peer: Some((1, true)),
        });
        fs::write(root.join("test.1wk"), "invalid")?;
        let xml = r#"<_010editor_project version="1.0">
            <include_workspace>true</include_workspace>
            <folder name="Mesures"><file>model.bt</file><file>sample.bin</file></folder>
            <file>nouveau.bin</file>
        </_010editor_project>"#;
        let check = Checked::parse(root, xml, &data, &mut |_, _| true)?;
        assert_eq!((check.added, check.removed, check.missing), (1, 1, 1));
        assert_eq!(check.data.active, Some(1));
        assert_eq!(check.data.model, Some((0, 1)));
        assert_eq!(check.data.detached[0].peer, None);
        assert_eq!(check.data.detached[0].group, "");
        assert_eq!(check.data.members[1].view, data.members[0].view);
        assert_eq!(check.data.members[1].group, "Mesures");
        assert!(check.data.members[2].issue.is_some());
        assert_eq!(data.active, Some(0));
        assert_eq!(fs::read(root.join("deleted.bin"))?, b"old");
        assert_eq!(fs::read(root.join("test.1wk"))?, b"invalid");
        Ok(())
    }

    #[test]
    fn materializes_edited_xml_only_after_validation_and_never_clobbers_the_original()
    -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("test.1pj");
        let text = r#"<_010editor_project version="1.0"><!-- test --><file>one.bin</file></_010editor_project>"#;
        fs::write(&path, text)?;
        let (data, version) = storage::read(&path)?;
        let session = Session::new(path.clone(), data, version);
        let mut editor = Editor::new(&session)?;
        assert_eq!(editor.text, text);
        editor.text = editor.text.replace("one.bin", "two.bin");
        let copy = dir.path().join("copy.1pj");
        assert!(editor.write_copy(&copy).is_err());
        editor.verify(&session.data);
        editor.checked = Some(editor.checking.take().unwrap().join()?);
        assert!(editor.write_copy(&path).is_err());
        editor.write_copy(&copy)?;
        assert_eq!(fs::read_to_string(copy)?, editor.text);
        assert_eq!(fs::read_to_string(path)?, text);
        editor.invalidate();
        assert!(editor.checked.is_none());
        Ok(())
    }

    #[test]
    fn rejects_invalid_or_cancelled_edits() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let data = Manifest::default();
        for xml in [
            "<missing>",
            "<wrong/>",
            r#"<!DOCTYPE x [<!ENTITY a "value">]><_010editor_project version="1.0"><file>&a;</file></_010editor_project>"#,
        ] {
            assert!(Checked::parse(dir.path(), xml, &data, &mut |_, _| true).is_err());
        }
        let xml = r#"<_010editor_project version="1.0"><file>a.bin</file></_010editor_project>"#;
        assert!(Checked::parse(dir.path(), xml, &data, &mut |_, _| false).is_err());
        Ok(())
    }
}
