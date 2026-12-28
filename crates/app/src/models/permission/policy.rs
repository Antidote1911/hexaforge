//! Permissions only affect manual runs. Code and already resolved includes
//! form the identity of the requester, independent of the model's revision id.
use super::*;
use crate::{config, interface::tr};
use hexaforge_core::checksum::{self, Algorithm};
use serde::{Deserialize, Serialize};

const MAX_RULES: usize = 512;
const LIMIT: u64 = 1 << 20;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::models) enum Action {
    Read,
    Write,
    Native,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Read => tr("Lecture"),
            Self::Write => tr("Écriture"),
            Self::Native => tr("Bibliothèque native"),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::models) struct Key {
    pub model: PathBuf,
    pub fingerprint: String,
    pub action: Action,
    pub target: PathBuf,
}

pub(in crate::models) fn fingerprint(source: &str, files: &Sources) -> io::Result<String> {
    let mut bytes = Vec::new();
    let mut append = |data: &[u8]| {
        bytes.extend_from_slice(&(data.len() as u64).to_le_bytes());
        bytes.extend_from_slice(data);
    };
    append(source.as_bytes());
    for (name, code) in files {
        append(name.as_os_str().as_encoded_bytes());
        append(code.as_bytes());
    }
    let source = Snapshot::bytes(bytes);
    let sum = checksum::calculate(
        &source,
        0..source.len(),
        &[],
        &[Algorithm::Sha256],
        &mut |_, _| true,
    )?;
    Ok(sum.values[0].format(false))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::models) enum Decision {
    Ask,
    Deny,
    Allow,
}

#[derive(Clone, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
struct Rule {
    key: Key,
    decision: Decision,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(in crate::models) struct Rules {
    deny_read: bool,
    deny_write: bool,
    deny_native: bool,
    entries: Vec<Rule>,
}

impl Rules {
    pub fn blocked(&self, action: Action) -> bool {
        match action {
            Action::Read => self.deny_read,
            Action::Write => self.deny_write,
            Action::Native => self.deny_native,
        }
    }

    pub fn lookup(&self, action: Action, key: Option<&Key>) -> Decision {
        if self.blocked(action) {
            return Decision::Deny;
        }
        let Some(key) = key.filter(|k| k.action == action) else {
            return Decision::Ask;
        };
        self.entries
            .iter()
            .find(|r| r.key == *key)
            .map_or(Decision::Ask, |r| r.decision)
    }

    fn validate(&self) -> io::Result<()> {
        let invalid =
            || io::Error::other(tr("Règles d’autorisation incorrectes ou trop nombreuses"));
        if self.entries.len() > MAX_RULES {
            return Err(invalid());
        }
        for (i, rule) in self.entries.iter().enumerate() {
            let k = &rule.key;
            if !k.model.is_absolute()
                || k.model.to_str().is_none()
                || k.target.to_str().is_none()
                || k.target.as_os_str().is_empty()
                || (k.action != Action::Native && !k.target.is_absolute())
                || k.fingerprint.len() != 64
                || !k.fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
                || self.entries[..i].iter().any(|r| r.key == *k)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
}

#[derive(Default)]
pub(in crate::models) struct Policy {
    pub rules: Rules,
    path: Option<PathBuf>,
    pub draft: Option<Rules>,
    error: String,
}

impl Policy {
    pub fn load(&mut self, path: PathBuf) -> io::Result<()> {
        self.path = Some(path.clone());
        let load = || -> io::Result<Rules> {
            match path.symlink_metadata() {
                Ok(m) if m.is_file() => (),
                Ok(_) => {
                    return Err(io::Error::other(tr(
                        "Fichier d’autorisations non ordinaire",
                    )));
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Rules::default()),
                Err(e) => return Err(e),
            }
            let file = File::open(&path)?;
            let mut data = Vec::new();
            file.take(LIMIT + 1).read_to_end(&mut data)?;
            if data.len() as u64 > LIMIT {
                return Err(io::Error::other(tr("Autorisations limitées à 1 Mio")));
            }
            let rules: Rules = serde_json::from_slice(&data)?;
            rules.validate()?;
            Ok(rules)
        };
        match load() {
            Ok(r) => {
                self.rules = r;
                self.error.clear();
                Ok(())
            }
            Err(e) => {
                self.rules = Rules {
                    deny_read: true,
                    deny_write: true,
                    deny_native: true,
                    entries: vec![],
                };
                self.error = e.to_string();
                Err(e)
            }
        }
    }

    // A revocation made by another instance must apply to the next request.
    // On an unreadable profile load() disables every external action.
    pub fn refresh(&mut self) {
        if let Some(path) = self.path.clone() {
            let _ = self.load(path);
        }
    }

    fn save(&mut self, mut rules: Rules) -> io::Result<()> {
        rules.entries.retain(|r| r.decision != Decision::Ask);
        rules.validate()?;
        if serde_json::to_vec_pretty(&rules)?.len() as u64 >= LIMIT {
            return Err(io::Error::other(tr("Autorisations limitées à 1 Mio")));
        }
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let lock_path = path.with_extension("lock");
            if lock_path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
                return Err(io::Error::other(tr("Verrou d’autorisations incorrect")));
            }
            let lock = File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(lock_path)?;
            lock.try_lock().map_err(|_| {
                io::Error::other(tr("Enregistrement des autorisations déjà en cours"))
            })?;
            let mut current = Self::default();
            let _ = current.load(path.clone());
            let result = if current.rules != self.rules {
                Err(io::Error::other(tr(
                    "Les autorisations ont changé dans une autre fenêtre. Fermez puis rouvrez les réglages.",
                )))
            } else {
                config::save(path, &rules)
            };
            // Explicitly release before returning. A concurrently forked
            // process may still hold a duplicate descriptor until exec.
            let _ = lock.unlock();
            result?;
        }
        self.rules = rules;
        self.error.clear();
        Ok(())
    }

    pub fn remember(&mut self, key: Key, decision: Decision) -> io::Result<()> {
        let mut rules = self.rules.clone();
        rules.entries.retain(|r| r.key != key);
        if decision != Decision::Ask {
            rules.entries.push(Rule { key, decision });
        }
        self.save(rules)
    }

    pub fn open(&mut self) {
        self.refresh();
        self.draft = Some(self.rules.clone());
    }

    pub fn show(&mut self, ctx: &Context) {
        let Some(draft) = &mut self.draft else {
            return;
        };
        let mut apply = false;
        let mut close = false;
        let modal = crate::secondary::modal(
            ctx,
            Id::unique("model-permissions"),
            "Autorisations des modèles",
            |ui| {
                super::dialog_width(ui, 765.);
                ui.set_min_height(312.);
                ui.heading(tr("Autorisations des modèles"));
                ui.label(small(tr(
                    "Un refus global prime sur toutes les décisions individuelles.",
                )));
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut draft.deny_read, tr("Refuser les lectures externes"));
                    ui.checkbox(&mut draft.deny_write, tr("Refuser les écritures externes"));
                    ui.checkbox(&mut draft.deny_native, tr("Refuser les appels natifs"));
                });
                ui.label(small(tr("Les appels natifs se limitent à deux fonctions Zstandard intégrées à HexaForge.")));
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.strong(tr("Décisions individuelles"));
                    ui.label(format!("({})", draft.entries.len()));
                    if ui
                        .add_enabled(!draft.entries.is_empty(), Button::new(tr("Tout révoquer")))
                        .clicked()
                    {
                        draft.entries.clear();
                    }
                });
                ui.label(small(tr("Chaque décision vaut pour cette version du code et cette destination. Demander efface la décision à la validation.")));
                let mut remove = None;
                ScrollArea::vertical()
                    .id_salt("access-rules")
                    .max_height((ctx.content_rect().height() - 380.).clamp(100., 390.))
                    .show(ui, |ui| {
                        if draft.entries.is_empty() {
                            ui.label(tr("Aucune décision enregistrée"));
                        }
                        for (i, r) in draft.entries.iter_mut().enumerate() {
                            ui.push_id(i, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.strong(r.key.action.label());
                                    for (choice, label) in [
                                        (Decision::Ask, tr("Demander")),
                                        (Decision::Deny, tr("Refuser")),
                                        (Decision::Allow, tr("Autoriser")),
                                    ] {
                                        ui.selectable_value(&mut r.decision, choice, tr(label));
                                    }
                                    if ui.button(tr("Révoquer")).clicked() {
                                        remove = Some(i);
                                    }
                                });
                                ui.add(
                                    Label::new(mono(
                                        r.key.model.display().to_string(),
                                        colors().text,
                                    ))
                                    .wrap(),
                                );
                                ui.add(
                                    Label::new(mono(
                                        format!("→ {}", r.key.target.display()),
                                        colors().accent,
                                    ))
                                    .wrap(),
                                );
                                ui.label(small(format!("SHA-256 · {}", r.key.fingerprint)));
                                ui.separator();
                            });
                        }
                    });
                if let Some(i) = remove {
                    draft.entries.remove(i);
                }
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    close = ui.button(tr("Annuler")).clicked();
                    apply = ui.button(tr("Appliquer")).clicked();
                });
            },
        );
        if close || modal.should_close() {
            self.draft = None;
        } else if apply {
            let edited = draft.clone();
            match self.save(edited) {
                Ok(()) => self.draft = None,
                Err(e) => self.error = e.to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn exact_permissions_survive_reopening_while_global_denials_override_them() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("policy.json");
        let mut policy = Policy::default();
        policy.load(path.clone())?;
        let key = Key {
            model: dir.path().join("météo.bt"),
            fingerprint: fingerprint("source", &Sources::new())?,
            action: Action::Read,
            target: dir.path().join("mesure.bt"),
        };
        assert_eq!(policy.rules.lookup(Action::Read, Some(&key)), Decision::Ask);
        policy.remember(key.clone(), Decision::Allow)?;
        let mut next = Policy::default();
        next.load(path.clone())?;
        assert_eq!(next.rules.lookup(Action::Read, Some(&key)), Decision::Allow);
        for other in [
            Key {
                target: dir.path().join("différent.bt"),
                ..key.clone()
            },
            Key {
                model: dir.path().join("copie.bt"),
                ..key.clone()
            },
            Key {
                fingerprint: fingerprint("source modifiée", &Sources::new())?,
                ..key.clone()
            },
            Key {
                action: Action::Write,
                ..key.clone()
            },
            Key {
                action: Action::Native,
                ..key.clone()
            },
        ] {
            assert_eq!(next.rules.lookup(other.action, Some(&other)), Decision::Ask);
        }
        next.rules.deny_read = true;
        assert_eq!(next.rules.lookup(Action::Read, Some(&key)), Decision::Deny);
        next.rules.deny_read = false;
        next.remember(key.clone(), Decision::Deny)?;
        next.load(path.clone())?;
        assert_eq!(next.rules.lookup(Action::Read, Some(&key)), Decision::Deny);
        next.remember(key.clone(), Decision::Ask)?;
        next.load(path)?;
        assert!(next.rules.entries.is_empty());
        assert_eq!(next.rules.lookup(Action::Read, Some(&key)), Decision::Ask);
        Ok(())
    }

    #[test]
    fn a_stale_dialog_cannot_restore_an_authorization_revoked_elsewhere() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("policy.json");
        let mut a = Policy::default();
        a.load(path.clone())?;
        let key = Key {
            model: dir.path().join("modele.bt"),
            fingerprint: fingerprint("abc", &Sources::new())?,
            action: Action::Write,
            target: dir.path().join("journal.txt"),
        };
        a.remember(key.clone(), Decision::Allow)?;
        a.open();
        let mut b = Policy::default();
        b.load(path)?;
        b.remember(key.clone(), Decision::Ask)?;
        let mut stale = a.draft.take().unwrap();
        stale.deny_read = true;
        assert!(a.save(stale).is_err());
        a.refresh();
        assert_eq!(a.rules.lookup(Action::Write, Some(&key)), Decision::Ask);
        assert!(!a.rules.deny_read);
        Ok(())
    }

    #[test]
    fn every_resolved_header_and_its_relative_name_participate_in_the_identity() -> io::Result<()> {
        let id = |name: &str, text: &str| {
            fingerprint("Main", &Sources::from([(name.into(), text.into())]))
        };
        assert_ne!(id("ab", "c")?, id("a", "bc")?);
        assert_ne!(id("a", "rev1")?, id("a", "rev2")?);
        assert_ne!(id("a", "x")?, id("b", "x")?);
        Ok(())
    }

    #[test]
    fn invalid_or_duplicate_profiles_block_all_external_effects() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("policy.json");
        let mut policy = Policy::default();
        let k = Key {
            model: dir.path().join("a.bt"),
            fingerprint: fingerprint("s", &Sources::new())?,
            action: Action::Read,
            target: dir.path().join("b.bt"),
        };
        let row = Rule {
            key: k.clone(),
            decision: Decision::Allow,
        };
        let rules = Rules {
            entries: vec![row.clone(), row],
            ..Default::default()
        };
        for data in [
            serde_json::to_vec(&rules)?,
            b"{}".to_vec(),
            vec![0; LIMIT as usize + 1],
        ] {
            fs::write(&path, &data)?;
            assert!(policy.load(path.clone()).is_err());
            for op in [Action::Read, Action::Write, Action::Native] {
                assert!(policy.rules.blocked(op));
            }
            assert_eq!(fs::read(&path)?, data);
        }
        Ok(())
    }
}
