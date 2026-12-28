//! FPrintf produces a proposal for a specific open document. No name from a
//! template is ever interpreted as a filesystem path.
use super::*;
use crate::interface::say;
use crate::interface::tr;

#[derive(Clone)]
pub(in crate::models) struct Destination {
    pub(super) index: usize,
    id: TabId,
    file: Option<PathBuf>,
    title: String,
    offset: u64,
    revision: u64,
    snapshot: Snapshot,
}

impl Destination {
    fn capture(index: usize, t: &Tab) -> Option<Self> {
        if t.external
            || t.loading
            || t.save.is_some()
            || t.doc.following()
            || t.is_script()
            || t.language.is_some()
            || t.cursor.pos > t.doc.len()
            || !t.doc.capabilities().editable()
        {
            return None;
        }
        Some(Self {
            id: t.id,
            index,
            file: t.doc.path().and_then(|p| std::path::absolute(p).ok()),
            title: t.title(),
            offset: t.cursor.pos,
            revision: t.doc.revision(),
            snapshot: t.doc.snapshot().clone(),
        })
    }

    fn verify(&self, tabs: &[Tab]) -> io::Result<()> {
        let current = tabs
            .get(self.index)
            .and_then(|t| Self::capture(self.index, t));
        if !current.is_some_and(|v| {
            v.id == self.id
                && v.file == self.file
                && v.revision == self.revision
                && v.snapshot.same_root(&self.snapshot)
                && v.offset == self.offset
        }) {
            return Err(io::Error::other(tr(
                "FPrintf · destination modifiée, déplacée ou fermée",
            )));
        }
        self.snapshot.check_sources()
    }
}

impl Input {
    pub(in crate::models) fn capture_destinations(&mut self, tabs: &[Tab]) {
        Arc::make_mut(&mut self.request.editor).propose_output = true;
        self.destinations = tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                t.id != self.target && !self.source.as_ref().is_some_and(|(id, _)| *id == t.id)
            })
            .filter_map(|(i, t)| Destination::capture(i, t))
            .collect();
    }
}

pub(in crate::models) struct PendingWrite {
    pub(super) target: Destination,
    pub(super) model: Option<PathBuf>,
    pub(super) text: String,
    pub(super) report: Arc<Report>,
    pub(super) fingerprint: String,
    pub(in crate::models) answer: Option<bool>,
    pub(in crate::models) remember: bool,
}

impl PendingWrite {
    pub(super) fn key(&self) -> Option<Key> {
        Some(Key {
            model: self.model.clone()?,
            fingerprint: self.fingerprint.clone(),
            action: Action::Write,
            target: self.target.file.clone()?,
        })
    }

    fn end(&self) -> u64 {
        self.target
            .offset
            .saturating_add(self.text.len() as u64)
            .min(self.target.snapshot.len())
    }

    pub(super) fn show(&mut self, ctx: &Context) {
        let mut answer = None;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("model-write"),
            "Autorisation d’écriture",
            |ui| {
                super::dialog_width(ui, 620.);
                ui.set_min_height(360.);
                ui.heading(tr("Écrire dans un autre onglet ?"));
                ui.label(small(tr("MODÈLE EN COURS")));
                ui.label(mono(
                    self.model.as_deref().map_or_else(
                        || tr("Modèle sans chemin").to_owned(),
                        |p| p.display().to_string(),
                    ),
                    colors().text,
                ));
                ui.label(small(tr("ONGLET DE DESTINATION")));
                let title = self
                    .target
                    .file
                    .as_deref()
                    .map_or_else(|| self.target.title.clone(), |p| p.display().to_string());
                ui.label(mono(
                    format!("{} · {title}", self.target.index),
                    colors().accent,
                ));
                let start = self.target.offset;
                ui.label(format!(
                    "0x{start:X} · {} {} · {} → {} o",
                    self.text.len(),
                    tr("octets"),
                    self.target.snapshot.len(),
                    self.target.snapshot.len() - (self.end() - start) + self.text.len() as u64
                ));
                ui.separator();
                ui.label(small(tr("TEXTE PROPOSÉ · UTF-8")));
                ScrollArea::both()
                    .id_salt("proposed-text")
                    .max_height(142.)
                    .show(ui, |ui| {
                        ui.add(Label::new(mono(&self.text, colors().value)).extend());
                    });
                ui.separator();
                ui.label(tr("Le texte remplace les octets au curseur. L’édition est annulable et ne sauvegarde pas le fichier."));
                if self.key().is_some() {
                    ui.checkbox(
                        &mut self.remember,
                        tr("Mémoriser pour cette version du modèle et ce fichier"),
                    );
                    ui.label(small(tr("Une autorisation mémorisée applique les prochaines écritures manuelles sans confirmation.")));
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Refuser")).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(tr("Autoriser cette écriture")).clicked() {
                        answer = Some(true);
                    }
                });
            },
        );
        if modal.should_close() {
            self.remember = false;
            answer = Some(false);
        }
        if answer.is_some() {
            self.answer = answer;
            ctx.request_repaint();
        }
    }
}

impl Runner {
    pub(in crate::models) fn resolve_write(
        &mut self,
        tabs: &mut [Tab],
    ) -> Option<io::Result<Step>> {
        let proposal = self.write.as_ref()?;
        let key = proposal.key();
        if proposal.answer.is_some()
            || self.policy.rules.lookup(Action::Write, key.as_ref()) != Decision::Ask
        {
            self.policy.refresh();
        }
        let allow = match (
            self.policy.rules.lookup(Action::Write, key.as_ref()),
            proposal.answer,
        ) {
            (Decision::Deny, _) | (_, Some(false)) => false,
            (Decision::Allow, _) | (_, Some(true)) => true,
            (Decision::Ask, None) => return None,
        };
        let request = self.write.take().unwrap();
        Some((|| {
            if !self.follow || !self.visible || self.manual_only {
                return Err(io::Error::other(tr("FPrintf · exécution manuelle requise")));
            }
            self.verify_inputs(tabs)?;
            request.target.verify(tabs)?;
            let start = request.target.offset;
            let end = request.end();
            let len = request.text.len() as u64;
            if allow {
                tabs[request.target.index]
                    .doc
                    .capabilities()
                    .check_edit(end - start, len)?;
            }
            if request.remember
                && let Some(key) = key
            {
                self.policy.remember(
                    key,
                    if allow {
                        Decision::Allow
                    } else {
                        Decision::Deny
                    },
                )?;
            }
            if !allow {
                return Err(io::Error::other(say!(
                    "Écriture refusée · {}" => "Write denied · {}",
                    request.target.title
                )));
            }
            let dest = &mut tabs[request.target.index];
            let data = Snapshot::bytes(request.text.into_bytes());
            let next = start
                .checked_add(len)
                .ok_or_else(|| io::Error::other(tr("FPrintf · adresse hors limites")))?;
            dest.doc.replace_snapshot(start..end, data, "FPrintf")?;
            dest.cursor.go(next, false, dest.doc.len());
            dest.invalidate();
            self.log(
                say!("FPrintf · {len} o · {} · 0x{start:X}" => "FPrintf · {len} B · {} · 0x{start:X}", dest.title()),
                false,
            );
            Ok(Step::Evaluate(Ok(request.report)))
        })())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::tests::wait;
    use std::fs;

    fn session(ctx: &Context, dir: &Path, code: &str) -> io::Result<App> {
        fs::write(dir.join("journal.txt"), b"##")?;
        fs::write(
            dir.join("mesure.hfm"),
            include_bytes!("../../../../../examples/catalogue/thermo.hfm"),
        )?;
        fs::write(dir.join("journal.bt"), code)?;
        let mut app = App::new(ctx);
        app.models.policy.load(dir.join("access.json"))?;
        for file in ["journal.txt", "mesure.hfm", "journal.bt"] {
            app.open(dir.join(file));
        }
        app.tabs[0].cursor.go(2, false, 2);
        app.model_command(Command::Run)?;
        wait(&mut app, ctx);
        Ok(app)
    }
    const JOURNAL: &str = include_str!("../../../../../examples/models/journal.bt");

    #[test]
    fn one_approval_covers_a_single_undoable_in_memory_write_and_advances_the_other_cursor()
    -> io::Result<()> {
        let ctx = Context::default();
        let d = tempfile::tempdir()?;
        let mut app = session(&ctx, d.path(), JOURNAL)?;
        let proposal = app.models.write.as_mut().expect("proposition");
        assert_eq!(proposal.text, "Capteur v1 · 21.5 °C\n");
        assert_eq!(proposal.target.index, 0);
        assert_eq!(proposal.target.offset, 2);
        proposal.answer = Some(true);
        assert!(!app.tabs[0].doc.dirty());
        wait(&mut app, &ctx);
        let t = &mut app.tabs[0];
        assert_eq!(
            t.doc.snapshot().slice(0..t.doc.len())?,
            "##Capteur v1 · 21.5 °C\n".as_bytes()
        );
        assert_eq!(t.cursor.pos, t.doc.len());
        assert_eq!(fs::read(d.path().join("journal.txt"))?, b"##");
        assert!(!d.path().join("access.json").exists());
        t.history(false);
        assert_eq!(t.doc.snapshot().slice(0..2)?, b"##");
        assert!(!t.doc.dirty());
        assert!(!app.tabs[1].doc.dirty());
        Ok(())
    }

    #[test]
    fn write_consent_is_revocable_scoped_and_never_grants_background_access() -> io::Result<()> {
        let ctx = Context::default();
        let d = tempfile::tempdir()?;
        let mut app = session(&ctx, d.path(), JOURNAL)?;
        let proposal = app.models.write.as_mut().unwrap();
        let key = proposal.key().unwrap();
        proposal.remember = true;
        proposal.answer = Some(true);
        wait(&mut app, &ctx);
        assert_eq!(
            app.models.policy.rules.lookup(Action::Write, Some(&key)),
            Decision::Allow
        );
        let n = app.tabs[0].doc.len();
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        wait(&mut app, &ctx);
        assert_eq!(app.tabs[0].doc.len(), 2 * n - 2);
        app.models.launch(&mut app.tabs, false)?;
        wait(&mut app, &ctx);
        assert!(app.models.write.is_none());
        assert_eq!(app.tabs[0].doc.len(), 2 * n - 2);
        app.models.policy.remember(key, Decision::Ask)?;
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        let proposal = app.models.write.as_mut().unwrap();
        proposal.answer = Some(false);
        wait(&mut app, &ctx);
        assert!(
            app.models
                .console
                .back()
                .unwrap()
                .0
                .contains("Écriture refusée")
        );
        assert_eq!(app.tabs[0].doc.len(), 2 * n - 2);
        Ok(())
    }

    #[test]
    fn stale_destinations_and_failed_runs_do_not_write_or_save_an_approval() -> io::Result<()> {
        let ctx = Context::default();
        for change in 0..6 {
            let d = tempfile::tempdir()?;
            let mut app = session(&ctx, d.path(), JOURNAL)?;
            let proposal = app.models.write.as_mut().unwrap();
            proposal.answer = Some(true);
            proposal.remember = true;
            match change {
                0 => app.tabs[0].cursor.go(0, false, 2),
                1 => app.tabs[0].doc.set_locked(true),
                2 => app.tabs[0].doc.replace(0..1, vec![42], "Autre édition")?,
                3 => {
                    app.tabs.remove(0);
                }
                4 => app.tabs[1]
                    .doc
                    .replace(0..1, vec![42], "Mesures modifiées")?,
                _ => app.tabs.swap(0, 1),
            }
            wait(&mut app, &ctx);
            assert!(!app.models.waiting());
            assert!(!d.path().join("access.json").exists());
            assert_eq!(fs::read(d.path().join("journal.txt"))?, b"##");
            assert!(
                app.tabs
                    .iter()
                    .all(|t| t.doc.len() != ("##Capteur v1 · 21.5 °C\n".len() as u64))
            );
        }
        for code in [
            r#"FPrintf(0,"ok"); Assert(false);"#,
            r#"FPrintf(1,"source");"#,
            r#"FPrintf(2,"modèle");"#,
            r#"FPrintf(9,"absent");"#,
        ] {
            let d = tempfile::tempdir()?;
            let app = session(&ctx, d.path(), code)?;
            assert!(!app.models.waiting());
            assert!(app.tabs.iter().all(|t| !t.doc.dirty()));
        }
        Ok(())
    }
}
