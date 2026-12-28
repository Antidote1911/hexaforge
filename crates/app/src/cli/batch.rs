//! Ordered, headless operations on in-memory documents. Only explicit save
//! commands write to disk. Syntax is checked before the first operation.
mod compare;
mod models;
mod parse;
mod replace;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::{Document, SavePlan, Snapshot, scratch::Cache};
use std::{
    ffi::OsString,
    io::{self, Write},
    path::{Path, PathBuf},
};

const HELP: &str = "hexaforge --batch FICHIER [ÉTAPES…]
  --open CHEMIN              Ouvrir un autre fichier et l’activer
  --read-only CHEMIN         Ouvrir ce fichier en lecture seule
  --new                      Créer un document vide
  --use N                    Activer le document N (à partir de 1)
  --text, --hex              Mode de lecture du document actif pour les fonctions Text…
  --template MODÈLE          Exécuter un modèle .bt, .hexpat ou .pat
  --script SCRIPT            Exécuter un script .1sc sur le document courant
  --arg TEXTE                Argument du script ou modèle précédent, répétable
  --list-directory DOSSIER   Fournir les noms directs à FindFiles pour le .bt ou .1sc précédent
  --with-template MODÈLE     Autoriser ce modèle .bt pour RunTemplate du script précédent
  --replace AVANT APRÈS      Remplacer toutes les occurrences UTF-8 exactes
  --replace-hex AVANT APRÈS  Remplacer des octets hexadécimaux
  --all-files                Étendre le remplacement précédent aux documents ouverts
  --compare CHEMIN           Comparer la version en mémoire au fichier sur disque
  --compare-files A B        Comparer deux fichiers en privilégiant les versions en mémoire
  --require-equal            Arrêter en erreur si la dernière comparaison diffère
  --save                     Enregistrer le document actif sur place
  --save-as CHEMIN           Enregistrer sous un nouveau nom et l’activer
  --save-all                 Enregistrer chaque document modifié à son emplacement
  --close                    Fermer le document actif sans modifications en attente
  --discard                  Fermer le document actif en abandonnant ses modifications
  --exit-if CONDITION        Sortir si equal, different, changed, unchanged, zero ou nonzero
  --exit, --exit-no-errors   Sortir maintenant, en abandonnant les modifications en attente

Les commandes sont séquentielles. Une erreur ou un code de script négatif
interrompt le lot. Les écritures déjà terminées restent acquises.";

enum Step {
    Open(PathBuf, bool),
    New,
    Use(usize),
    Text(bool),
    Model(models::Call),
    Replace(replace::Rule),
    Compare(compare::Pair),
    RequireEqual,
    Save(Option<PathBuf>),
    SaveAll,
    Close(bool),
    Exit(Condition),
}

enum Condition {
    Always,
    Equal(bool),
    Changed(bool),
    Zero(bool),
}

#[derive(Default)]
struct Batch {
    docs: Vec<Window>,
    active: usize,
    equal: Option<bool>,
    code: Option<i128>,
    cache: Cache,
}
#[derive(Default)]
struct Window {
    doc: Document,
    text: bool,
    template: Option<models::Template>,
}

impl Batch {
    fn current(&self) -> io::Result<&Document> {
        self.docs
            .get(self.active)
            .map(|w| &w.doc)
            .ok_or_else(|| io::Error::other(tr("Aucun document actif")))
    }
    fn open(&mut self, path: PathBuf, read_only: bool) -> io::Result<()> {
        let mut doc = Document::open(&path)?;
        if self.docs.iter().any(|d| d.doc.path() == doc.path()) {
            return Err(io::Error::other(say!(
                "Fichier déjà ouvert · {}" => "File already open · {}",
                path.display()
            )));
        }
        if read_only {
            doc.set_locked(true);
        }
        self.active = self.docs.len();
        self.docs.push(Window {
            doc,
            text: false,
            template: None,
        });
        Ok(())
    }
    fn close(&mut self, discard: bool) -> io::Result<()> {
        if self.current()?.dirty() && !discard {
            return Err(io::Error::other(tr(
                "Modifications en attente · utilisez --save, --save-as ou --discard",
            )));
        }
        self.docs.remove(self.active);
        self.active = self.active.min(self.docs.len().saturating_sub(1));
        Ok(())
    }
    fn write(&mut self, index: usize, plan: SavePlan, out: &mut dyn Write) -> io::Result<()> {
        let saved = plan.run(|_, _| true)?;
        let doc = &mut self.docs[index].doc;
        doc.finish_save(saved);
        writeln!(
            out,
            "{}",
            hexaforge_core::say!("Enregistré · {} · {} octets" => "Saved · {} · {} bytes",
                doc.path().unwrap().display(),
                doc.len()
            )
        )
    }
    fn plan(doc: &Document) -> io::Result<SavePlan> {
        let path = doc
            .path()
            .ok_or_else(|| io::Error::other(tr("Document sans nom · utilisez --save-as")))?;
        doc.save_plan(path)
    }
    fn save_all(&mut self, out: &mut dyn Write) -> io::Result<()> {
        // Check all destinations and revisions before the first atomic save.
        let plans = self
            .docs
            .iter()
            .enumerate()
            .filter(|(_, w)| w.doc.dirty())
            .map(|(i, w)| Self::plan(&w.doc).map(|plan| (i, plan)))
            .collect::<io::Result<Vec<_>>>()?;
        for (index, plan) in plans {
            self.write(index, plan, out)?;
        }
        Ok(())
    }
    fn source(&self, path: &Path) -> io::Result<Snapshot> {
        let path = path.canonicalize()?;
        match self.docs.iter().find(|w| w.doc.path() == Some(&path)) {
            Some(w) => Ok(w.doc.snapshot().clone()),
            None => Snapshot::open_read_only(path),
        }
    }
    fn condition(&self, condition: Condition) -> io::Result<bool> {
        Ok(match condition {
            Condition::Always => true,
            Condition::Equal(want) => {
                self.equal
                    .ok_or_else(|| io::Error::other(tr("Comparaison préalable requise")))?
                    == want
            }
            Condition::Zero(want) => {
                (self
                    .code
                    .ok_or_else(|| io::Error::other(tr("Script préalable requis")))?
                    == 0)
                    == want
            }
            Condition::Changed(want) => self.current()?.dirty() == want,
        })
    }
    fn step(&mut self, step: Step, out: &mut dyn Write) -> io::Result<bool> {
        match step {
            Step::Open(path, locked) => self.open(path, locked)?,
            Step::New => {
                self.active = self.docs.len();
                self.docs.push(Window::default());
            }
            Step::Use(n) => {
                if !(1..=self.docs.len()).contains(&n) {
                    return Err(io::Error::other(
                        say!("Document {n} absent" => "Document {n} does not exist"),
                    ));
                }
                self.active = n - 1;
            }
            Step::Text(enabled) => {
                self.docs
                    .get_mut(self.active)
                    .ok_or_else(|| io::Error::other(tr("Aucun document actif")))?
                    .text = enabled;
            }
            Step::Model(call) => self.invoke(call, out)?,
            Step::Replace(rule) => self.replace(rule, out)?,
            Step::Compare(pair) => self.equal = Some(self.compare(pair, out)?),
            Step::RequireEqual => {
                if !self.condition(Condition::Equal(true))? {
                    return Err(io::Error::other(tr("Les données comparées diffèrent")));
                }
            }
            Step::Save(target) => {
                let doc = self.current()?;
                let plan = match target {
                    Some(path) => doc.save_plan(path)?.require_new()?,
                    None if !doc.dirty() => return Ok(false),
                    None => Self::plan(doc)?,
                };
                self.write(self.active, plan, out)?;
            }
            Step::SaveAll => self.save_all(out)?,
            Step::Close(discard) => self.close(discard)?,
            Step::Exit(condition) => return self.condition(condition),
        }
        Ok(false)
    }
}

pub(super) fn dispatch(args: &[OsString], out: &mut dyn Write) -> io::Result<()> {
    if args.is_empty() || matches!(args,[a] if a=="--help"||a=="-h") {
        return writeln!(out, "{}", crate::interface::tr(HELP));
    }
    let steps = parse::steps(args)?;
    let mut batch = Batch::default();
    for (i, step) in steps.into_iter().enumerate() {
        let stop = batch.step(step, out).map_err(|e| {
            io::Error::new(e.kind(), say!("Étape {} · {e}" => "Step {} · {e}", i + 1))
        })?;
        out.flush()?;
        if stop {
            return Ok(());
        }
    }
    if batch.docs.iter().any(|w| w.doc.dirty()) {
        return Err(io::Error::other(tr(
            "Lot terminé avec des modifications non enregistrées · utilisez --save, --save-as, --save-all ou --discard",
        )));
    }
    Ok(())
}
