//! Pause only on an actual call to a supported function. The interpreter keeps
//! its stack, debugger and prior output, and never opens a library from a path.
use super::*;
use crate::interface::say;
use crate::interface::tr;
use language::native::{Binding, Consent};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};

#[derive(Default)]
pub(in crate::models) struct Native {
    incoming: Option<Receiver<Prompt>>,
    prompt: Option<Prompt>,
}

struct Prompt {
    request: Binding,
    key: Option<Key>,
    answer: Sender<bool>,
    remember: bool,
}

pub(super) struct Worker {
    send: Sender<Prompt>,
    model: Option<PathBuf>,
    approved: Option<&'static str>,
    pub fingerprint: String,
}

impl Native {
    pub(super) fn connect(&mut self, model: Option<PathBuf>) -> Worker {
        let (send, receive) = mpsc::channel();
        self.incoming = Some(receive);
        self.prompt = None;
        Worker {
            send,
            model,
            approved: None,
            fingerprint: String::new(),
        }
    }

    pub(super) fn waiting(&self) -> bool {
        self.prompt.is_some()
    }

    pub(super) fn show(&mut self, ctx: &Context) -> Option<bool> {
        let request = self.prompt.as_mut()?;
        let mut answer = None;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("model-native"),
            "Autorisation d’appel natif",
            |ui| {
                dialog_width(ui, 615.);
                ui.set_min_height(266.);
                ui.heading(tr("Autoriser les appels à cette bibliothèque ?"));
                ui.label(small(tr("MODÈLE EN COURS")));
                ui.label(mono(
                    request.key.as_ref().map_or_else(
                        || tr("Modèle sans chemin").to_owned(),
                        |k| k.model.display().to_string(),
                    ),
                    colors().text,
                ));
                ui.separator();
                ui.label(mono(
                    format!(
                        "{} · {}()",
                        request.request.library(),
                        request.request.name()
                    ),
                    colors().accent,
                ));
                ui.label(tr("Seules les fonctions ZSTD_versionNumber et ZSTD_compressBound intégrées à HexaForge sont accessibles. Aucun fichier de bibliothèque ne sera ouvert."));
                if let Some(key) = &request.key {
                    ui.label(small(format!("SHA-256 · {}", key.fingerprint)));
                    ui.checkbox(
                        &mut request.remember,
                        tr("Mémoriser pour cette version du modèle et cette bibliothèque"),
                    );
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Refuser")).clicked() {
                        answer = Some(false);
                    }
                    if ui.button(tr("Autoriser les appels")).clicked() {
                        answer = Some(true);
                    }
                });
            },
        );
        if modal.should_close() {
            request.remember = false;
            return Some(false);
        }
        answer
    }
}

impl Consent for Worker {
    fn allow(&mut self, request: Binding, cancelled: &mut dyn FnMut() -> bool) -> bool {
        if self.approved == Some(request.library()) {
            return true;
        }
        let (answer, replies) = mpsc::channel();
        let key = self.model.clone().map(|model| Key {
            model,
            target: request.library().into(),
            action: Action::Native,
            fingerprint: self.fingerprint.clone(),
        });
        if self
            .send
            .send(Prompt {
                request,
                key,
                answer,
                remember: false,
            })
            .is_err()
        {
            return false;
        }
        while !cancelled() {
            match replies.recv_timeout(Duration::from_millis(55)) {
                Ok(true) => {
                    self.approved = Some(request.library());
                    return true;
                }
                Ok(false) | Err(RecvTimeoutError::Disconnected) => return false,
                Err(RecvTimeoutError::Timeout) => (),
            }
        }
        false
    }
}

impl Runner {
    pub(in crate::models) fn poll_native(&mut self, tabs: &[Tab], ctx: &Context) {
        if self.native.waiting() {
            return;
        }
        let Some(prompt) = self
            .native
            .incoming
            .as_ref()
            .and_then(|r| r.try_recv().ok())
        else {
            return;
        };
        self.policy.refresh();
        let decision = self
            .policy
            .rules
            .lookup(Action::Native, prompt.key.as_ref());
        self.native.prompt = Some(prompt);
        self.auto = false;
        match decision {
            Decision::Ask => ctx.request_repaint(),
            Decision::Deny => self.decide_native(tabs, false),
            Decision::Allow => self.decide_native(tabs, true),
        }
    }

    pub(super) fn decide_native(&mut self, tabs: &[Tab], allow: bool) {
        let Some(prompt) = self.native.prompt.take() else {
            return;
        };
        let decide = || -> io::Result<bool> {
            if !self.follow || !self.visible || self.manual_only || self.job.is_none() {
                return Ok(false);
            }
            self.verify_inputs(tabs)?;
            self.policy.refresh();
            if self
                .policy
                .rules
                .lookup(Action::Native, prompt.key.as_ref())
                == Decision::Deny
            {
                return Ok(false);
            }
            if prompt.remember
                && let Some(key) = prompt.key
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
            Ok(allow)
        };
        let allowed = decide().unwrap_or_else(|e| {
            self.log(
                say!("Appel natif annulé · {e}" => "Native call canceled · {e}"),
                true,
            );
            false
        });
        if prompt.answer.send(allowed).is_ok() && allowed {
            self.log(
                say!("Appels natifs autorisés · {}" => "Native calls allowed · {}", prompt.request.library()),
                false,
            );
        }
    }
}

#[cfg(all(test, target_pointer_width = "64"))]
mod tests {
    use super::*;
    use crate::models::tests::wait;
    use std::fs;

    fn start(ctx: &Context, dir: &Path) -> io::Result<App> {
        fs::write(
            dir.join("thermo.hfm"),
            include_bytes!("../../../../../examples/catalogue/thermo.hfm"),
        )?;
        fs::write(
            dir.join("borne.bt"),
            include_str!("../../../../../examples/models/bibliotheque.bt"),
        )?;
        let mut app = App::new(ctx);
        app.models.policy.load(dir.join("policy.json"))?;
        app.open(dir.join("thermo.hfm"));
        app.open(dir.join("borne.bt"));
        app.model_command(Command::Run)?;
        prompt(&mut app, ctx);
        Ok(app)
    }
    fn prompt(app: &mut App, ctx: &Context) {
        let start = Instant::now();
        while !app.models.native.waiting() {
            app.models
                .poll(&mut app.tabs, &mut app.active, &mut app.inspector, ctx);
            assert!(app.models.job.is_some(), "{:?}", app.models.console);
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(3));
        }
    }

    #[test]
    fn one_native_decision_covers_two_functions_without_replaying_the_template() -> io::Result<()> {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let mut app = start(&ctx, dir.path())?;
        let request = app.models.native.prompt.as_mut().unwrap();
        assert_eq!(request.request, Binding::ZstdVersion);
        let key = request.key.clone().unwrap();
        request.remember = true;
        app.models.decide_native(&app.tabs, true);
        wait(&mut app, &ctx);
        assert!(
            app.models
                .console
                .iter()
                .any(|(s, err)| !err && s.contains("Zstandard ") && s.contains("borne 68 octets")),
            "{:?}",
            app.models.console
        );
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert_eq!(
            app.models
                .console
                .iter()
                .filter(|(s, _)| s.contains("Zstandard "))
                .count(),
            2
        );
        app.models.launch(&mut app.tabs, false)?;
        wait(&mut app, &ctx);
        assert!(app.models.console.back().unwrap().0.contains("manuelle"));
        let mut other = policy::Policy::default();
        other.load(dir.path().join("policy.json"))?;
        other.remember(key.clone(), Decision::Deny)?;
        app.model_command(Command::Run)?;
        wait(&mut app, &ctx);
        assert!(app.models.console.back().unwrap().0.contains("refusé"));
        other.remember(key, Decision::Ask)?;
        app.model_command(Command::Run)?;
        prompt(&mut app, &ctx);
        app.models.decide_native(&app.tabs, false);
        wait(&mut app, &ctx);
        assert!(app.models.console.back().unwrap().0.contains("refusé"));
        Ok(())
    }

    #[test]
    fn stale_model_and_cancellation_drop_the_waiting_worker_without_a_grant() -> io::Result<()> {
        let ctx = Context::default();
        let dir = tempfile::tempdir()?;
        let mut app = start(&ctx, dir.path())?;
        app.models.native.prompt.as_mut().unwrap().remember = true;
        let src = find(&app.tabs, app.models.source).unwrap();
        app.tabs[src]
            .doc
            .replace(0..0, b"// v2\n".to_vec(), "Test")?;
        app.models.decide_native(&app.tabs, true);
        wait(&mut app, &ctx);
        assert!(!dir.path().join("policy.json").exists());
        app.model_command(Command::Run)?;
        prompt(&mut app, &ctx);
        app.models.stop_automation();
        assert!(!app.models.waiting());
        assert!(app.models.job.is_none());
        assert!(!dir.path().join("policy.json").exists());
        Ok(())
    }
}
