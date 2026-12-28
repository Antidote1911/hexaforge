use super::*;
use crate::interface::tr;
use eframe::egui::{Key as EguiKey, Modifiers};
use hexaforge_models::{
    Report,
    language::{self, Language, Request, include, script},
};
use std::time::Duration;

const LAST_EXIT: &str = "scripts-fin.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Start,
    Stop,
    Opened,
    Manual,
}
impl Event {
    fn title(self) -> &'static str {
        match self {
            Self::Start => tr("Démarrage"),
            Self::Stop => tr("Fermeture"),
            Self::Opened => tr("Ouverture"),
            Self::Manual => tr("Exécution"),
        }
    }
}

pub(super) struct Pending {
    name: String,
    rule: Rule,
    event: Event,
    target: Option<TabId>,
}

pub(super) struct Completion {
    log: String,
    action: Effect,
}

enum Effect {
    None,
    Display(PathBuf),
    EditScript(PathBuf, TabId, String),
    Model(TabId, Snapshot, Box<Report>),
}

fn process(source: &str, script: bool) -> io::Result<include::Expanded> {
    let files = include::Sources::new();
    if script {
        include::prepare_script(source, &files)
    } else {
        include::prepare(source, &files, Language::Template)
    }
    .map_err(|e| match e {
        include::Issue::Invalid(e) => invalid(e.to_string()),
        include::Issue::Include(_) => invalid(tr("Inclusion à ouvrir manuellement dans le modèle")),
    })
}

struct Target {
    id: TabId,
    revision: u64,
    data: Snapshot,
    big: bool,
    editor: language::EditorState,
}
impl Target {
    fn get(tabs: &[Tab], id: TabId) -> io::Result<Self> {
        let i = tabs
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| invalid(tr("Cible fermée")))?;
        let t = &tabs[i];
        if t.external || t.doc.following() || t.loading || t.language.is_some() || t.is_script() {
            return Err(invalid(tr("Choisissez un document cible disponible")));
        }
        let range = 0..t.doc.len();
        Ok(Self {
            id,
            big: t.big,
            data: t.doc.snapshot().clone(),
            revision: t.doc.revision(),
            editor: crate::models::environment::capture(tabs, i, None, &range),
        })
    }
}
impl Pending {
    fn run(
        &self,
        profile: &Path,
        target: Option<Target>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Completion> {
        let item = key(&self.name)?;
        let bytes = checked(profile, &item, &self.rule.sha256)?;
        let path = profile.join(item.relative());
        let source = std::str::from_utf8(&bytes)
            .map_err(|_| invalid(tr("Source UTF-8 attendue")))?
            .trim_start_matches('\u{feff}');
        let title = format!("{} · {}", tr(self.event.title()), self.name);
        if self.event == Event::Opened && self.rule.opening == Opening::Show {
            return Ok(Completion {
                log: title,
                action: Effect::Display(path),
            });
        }
        if self.event == Event::Manual && item.kind == Kind::Script {
            let id = target.ok_or_else(|| invalid(tr("Cible fermée")))?.id;
            return Ok(Completion {
                log: title,
                action: Effect::EditScript(path, id, self.rule.sha256.clone()),
            });
        }
        let mut req = Request::new(Language::Template, 0..0);
        let mut data = Snapshot::bytes(vec![]);
        if let Some(t) = target {
            req.revision = t.revision;
            req.big = t.big;
            req.editor = Arc::new(t.editor);
            data = t.data;
            req.range = 0..data.len();
        }
        let editor = Arc::make_mut(&mut req.editor);
        editor.interactive = self.event == Event::Manual;
        editor.read_only = true;
        if item.kind == Kind::Script {
            req.limits.time = Duration::from_secs(1);
            let prepared = process(source, true)?;
            let filename = path.display().to_string();
            let input = script::Input {
                filename: &filename,
                script: &prepared,
                template: None,
                run_before: false,
            };
            let out =
                script::run(input, &data, req, progress).map_err(|e| invalid(e.to_string()))?;
            let mut text = out.output.text;
            if let Some(status) = out.output.status {
                text.push_str(&format!("\n{status}"));
            }
            for warning in out.output.warnings {
                text.push_str(&format!("\n{warning}"));
            }
            let message: String = text.trim().chars().take(4096).collect();
            Ok(Completion {
                log: format!("{title} · {} {}\n{message}", tr("Retour"), out.code),
                action: Effect::None,
            })
        } else {
            editor.template = path.display().to_string();
            let id = self
                .target
                .ok_or_else(|| invalid(tr("Modèle sans document cible")))?;
            req.language =
                Language::from_path(&path).ok_or_else(|| invalid(tr("Modèle inconnu")))?;
            let report = language::evaluate(source, &data, req, progress)
                .map_err(|e| invalid(e.to_string()))?;
            Ok(Completion {
                log: title,
                action: Effect::Model(id, data, Box::new(report)),
            })
        }
    }
}

impl Manager {
    pub(super) fn restore_log(&mut self) {
        if let Ok(bytes) = read_file(&self.profile.join(LAST_EXIT), 1 << 20)
            && let Ok(lines) = serde_json::from_slice::<Vec<String>>(&bytes)
        {
            for line in lines.into_iter().take(MAX_HOOKS) {
                self.record(line);
            }
        }
    }
    pub(super) fn startup(&mut self) {
        if self.enabled {
            for (name, rule) in &self.rules.0 {
                if rule.startup {
                    self.queue.push_back(Pending {
                        name: name.clone(),
                        rule: rule.clone(),
                        event: Event::Start,
                        target: None,
                    });
                }
            }
        }
    }

    pub(crate) fn opened(&mut self, t: &Tab) {
        if !self.enabled || t.language.is_some() || t.is_script() || t.doc.path().is_none() {
            return;
        }
        let filename = t.source_name();
        for (name, rule) in &self.rules.0 {
            if self.queue.len() >= 128 {
                break;
            }
            if rule.accepts(&filename) {
                self.queue.push_back(Pending {
                    name: name.clone(),
                    rule: rule.clone(),
                    event: Event::Opened,
                    target: Some(t.id),
                });
            }
        }
    }

    pub(super) fn manual(&mut self, name: &str, rule: Rule, target: TabId) {
        self.queue.push_front(Pending {
            name: name.into(),
            rule,
            event: Event::Manual,
            target: Some(target),
        });
    }
    pub(crate) fn shortcut(&mut self, key: EguiKey, mods: Modifiers, target: TabId) -> bool {
        let text = shortcuts::combo(key, mods);
        if let Some((name, rule)) = self.rules.0.iter().find(|(_, r)| r.shortcut == text) {
            self.manual(&name.clone(), rule.clone(), target);
            return true;
        }
        false
    }

    // Only called after all save/close prompts have completed. Exit scripts
    // receive an empty, immutable snapshot and cannot keep the editor alive.
    pub(crate) fn finish(&mut self, ctx: &Context) -> bool {
        if !self.enabled {
            return true;
        }
        if !self.exiting {
            self.exiting = true;
            let pending = self
                .rules
                .0
                .iter()
                .filter(|(_, r)| r.shutdown)
                .map(|(name, rule)| Pending {
                    name: name.clone(),
                    rule: rule.clone(),
                    event: Event::Stop,
                    target: None,
                })
                .collect::<Vec<_>>();
            if pending.is_empty() {
                return true;
            }
            let profile = self.profile.clone();
            self.exit_job = Some(Job::finishing("Scripts de fermeture", move |_| {
                let mut log = Vec::new();
                for task in pending {
                    log.push(match task.run(&profile, None, &mut |_, _| true) {
                        Ok(result) => result.log,
                        Err(e) => format!("{} · {} · {e}", tr("Fermeture"), task.name),
                    });
                }
                config::save(&profile.join(LAST_EXIT), &log)
            }));
        }
        if let Some(Err(e)) = Job::poll(&mut self.exit_job) {
            self.record(e.to_string());
        }
        if self.exit_job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
            return false;
        }
        true
    }

    fn next(&mut self, tabs: &[Tab]) {
        while let Some(task) = self.queue.pop_front() {
            if task.event != Event::Manual
                && (!self.enabled || self.rules.0.get(&task.name) != Some(&task.rule))
            {
                continue;
            }
            if let Some(id) = task.target
                && tabs.iter().any(|t| t.id == id && t.loading)
            {
                self.queue.push_front(task);
                return;
            }
            let target = task.target.map(|id| Target::get(tabs, id)).transpose();
            let profile = self.profile.clone();
            self.running = Some(Job::named("Lancement de ressource", move |progress| {
                task.run(&profile, target?, progress)
                    .map_err(|e| invalid(format!("{} · {e}", task.name)))
            }));
            break;
        }
    }
}

impl App {
    fn launch_effect(&mut self, action: Effect) -> io::Result<()> {
        match action {
            Effect::None => (),
            Effect::Display(path) => {
                self.open_with(path, self.files.options().opening);
            }
            Effect::EditScript(path, id, sha) => {
                let canonical = path.canonicalize()?;
                let source = if let Some(i) = self
                    .tabs
                    .iter()
                    .position(|t| t.doc.path() == Some(&canonical))
                {
                    i
                } else if self.open_with(path, self.files.options().opening) {
                    self.active
                } else {
                    return Err(invalid(tr("Impossible d’ouvrir le script")));
                };
                let doc = &self.tabs[source].doc;
                if doc.len() > Kind::Script.limit()
                    || digest(&doc.snapshot().slice(0..doc.len())?, Algorithm::Sha256)? != sha
                {
                    return Err(invalid(tr(
                        "Le script ouvert diffère de la version choisie",
                    )));
                }
                self.scripts
                    .run_installed(&self.tabs, id, self.tabs[source].id)?;
            }
            Effect::Model(id, data, report) => {
                let Some(t) = self.tabs.iter_mut().find(|t| {
                    t.id == id
                        && t.doc.revision() == report.revision
                        && t.doc.snapshot().same_root(&data)
                        && !t.external
                }) else {
                    return Err(invalid(tr("Cible modifiée pendant le lancement")));
                };
                t.structure.origin = None;
                t.structure.apply(*report);
                self.inspector = true;
            }
        }
        Ok(())
    }

    pub(crate) fn poll_launchers(&mut self, ctx: &Context) {
        if self.quitting || self.recovery.active() {
            return;
        }
        if let Some(result) = Job::poll(&mut self.launchers.running) {
            let text = match result.and_then(|c| {
                self.launch_effect(c.action)?;
                Ok(c.log)
            }) {
                Ok(text) => text,
                Err(e) => format!("{} · {e}", tr("Lancement interrompu")),
            };
            self.message = text.lines().next().unwrap_or_default().into();
            self.launchers.record(text);
        }
        if self.launchers.running.is_none() && !self.launchers.queue.is_empty() {
            self.launchers.next(&self.tabs);
        }
        if self.launchers.running.is_some() || !self.launchers.queue.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(45));
        }
    }
}
