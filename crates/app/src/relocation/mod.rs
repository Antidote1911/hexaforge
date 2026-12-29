//! Report de modifications : les changements de A vers B sont retrouvés dans C.
//! Un second mode compare les trois versions aux mêmes adresses.
//! Les trois sources sont des onglets. Seul C est modifié, dans son historique.
mod panel;
#[cfg(test)]
mod tests;
mod three;
mod view;

use crate::interface::{say, tr};
use crate::{Tab, job::Job, timeline::TabId};
use hexaforge_core::{
    Snapshot,
    comparison::relocate::{self, Change, Place, References, State},
};
use std::{
    io,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};

pub(super) const LETTERS: [&str; 3] = ["A", "B", "C"];
const DELAY: Duration = Duration::from_millis(220);

enum Message {
    Ready(Arc<References>, Arc<Vec<u8>>),
    Places(usize, Vec<Place>),
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Port,
    Three,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum View {
    #[default]
    Bytes,
    Changes,
    Places,
}

struct Search {
    job: Job<()>,
    results: Receiver<Message>,
    priority: Arc<AtomicUsize>,
}

pub struct Relocation {
    open: bool,
    mode: Mode,
    three: three::Three,
    sides: [Option<TabId>; 3],
    sources: Option<[Snapshot; 3]>,
    refs: Option<Arc<References>>,
    target: Option<Arc<Vec<u8>>>,
    radius: usize,
    search: Option<Search>,
    places: Vec<Option<Vec<Place>>>,
    located: usize,
    index: usize,
    choice: usize,
    manual: Option<Place>,
    /// Adresse à retrouver dans C après un nouveau calcul, et son origine.
    preferred: Option<(u64, bool)>,
    /// Sélectionner les plages dans les onglets dès que C est localisé.
    follow: bool,
    confirm: bool,
    paused: bool,
    pending: Option<Instant>,
    notice: String,
    view: View,
    scroll: bool,
    shift: i64,
    wheel: f32,
}

impl Default for Relocation {
    fn default() -> Self {
        Self {
            open: false,
            mode: Mode::Port,
            three: Default::default(),
            sides: [None; 3],
            sources: None,
            refs: None,
            target: None,
            radius: 16,
            search: None,
            places: Vec::new(),
            located: 0,
            index: 0,
            choice: 0,
            manual: None,
            preferred: None,
            follow: false,
            confirm: false,
            paused: false,
            pending: None,
            notice: String::new(),
            view: View::Bytes,
            scroll: false,
            shift: 0,
            wheel: 0.,
        }
    }
}

impl Relocation {
    pub fn visible(&self) -> bool {
        self.open
    }
    pub fn close(&mut self) {
        *self = Self {
            radius: self.radius,
            three: three::Three::with_minimum(self.three.minimum),
            ..Default::default()
        };
    }
    /// C est l’onglet actif. A et B sont les deux onglets qui le précèdent, ou
    /// à défaut les premiers des autres.
    pub fn prepare(&mut self, tabs: &[Tab], active: usize) {
        self.close();
        self.open = true;
        self.follow = true;
        let mut others: Vec<usize> = (0..tabs.len()).filter(|&i| i != active).collect();
        if active >= 2 {
            others = vec![active - 2, active - 1];
        }
        self.sides = [
            others.first().map(|&i| tabs[i].id),
            others.get(1).map(|&i| tabs[i].id),
            tabs.get(active).map(|t| t.id),
        ];
    }
    /// Ferme le panneau, l’ouvre ou passe à l’autre mode avec les mêmes sources.
    pub fn toggle(&mut self, mode: Mode, tabs: &[Tab], active: usize) {
        if !self.open {
            self.prepare(tabs, active);
        } else if self.mode == mode {
            self.close();
            return;
        }
        self.mode = mode;
    }

    /// Une source fermée libère sa place sans fermer le panneau.
    fn indices(&mut self, tabs: &[Tab]) -> [Option<usize>; 3] {
        let found = self
            .sides
            .map(|side| side.and_then(|id| tabs.iter().position(|t| t.id == id)));
        for (side, index) in self.sides.iter_mut().zip(found) {
            if index.is_none() {
                *side = None;
            }
        }
        found
    }
    fn trio(&mut self, tabs: &[Tab]) -> Option<[usize; 3]> {
        let [Some(a), Some(b), Some(c)] = self.indices(tabs) else {
            return None;
        };
        (a != b && a != c && b != c).then_some([a, b, c])
    }
    fn fresh(&self, tabs: &[Tab], trio: [usize; 3]) -> bool {
        self.refs.is_some()
            && self.sources.as_ref().is_some_and(|s| {
                s.iter()
                    .zip(trio)
                    .all(|(s, i)| s.same_root(tabs[i].doc.snapshot()))
            })
    }

    /// Oublie les changements et les positions, par exemple après un autre choix de sources.
    fn reset(&mut self) {
        self.three = three::Three::with_minimum(self.three.minimum);
        self.forget_places();
        self.sources = None;
        self.refs = None;
        self.index = 0;
        self.preferred = None;
        self.notice.clear();
        self.paused = false;
        self.follow = true;
    }
    fn forget_places(&mut self) {
        if let Some(place) = self.place() {
            self.preferred = Some((place.pos, self.manual.is_some()));
        }
        self.search = None;
        self.pending = None;
        self.target = None;
        self.places.clear();
        self.located = 0;
        self.choice = 0;
        self.manual = None;
        self.confirm = false;
    }

    fn start(&mut self, tabs: &[Tab], trio: [usize; 3]) {
        self.forget_places();
        self.notice.clear();
        self.paused = false;
        let sources = trio.map(|i| tabs[i].doc.snapshot().clone());
        // Une modification de C laisse intacts les changements de A vers B.
        let known = self.refs.take().filter(|_| {
            self.sources
                .as_ref()
                .is_some_and(|old| (0..2).all(|k| old[k].same_root(&sources[k])))
        });
        if let Some(refs) = &known {
            self.places = vec![None; refs.changes.len()];
        }
        self.refs = known.clone();
        self.sources = Some(sources.clone());
        let radius = self.radius;
        let priority = Arc::new(AtomicUsize::new(self.index));
        let wanted = priority.clone();
        let (tx, results) = mpsc::channel();
        let job = Job::named(tr("Report de modifications"), move |progress| {
            let [a, b, c] = &sources;
            let refs = match known {
                Some(refs) => refs,
                None => Arc::new(References::new(
                    relocate::load(a)?,
                    relocate::load(b)?,
                    &mut || progress(0, 1),
                )?),
            };
            let target = Arc::new(relocate::load(c)?);
            let total = refs.changes.len();
            if tx
                .send(Message::Ready(refs.clone(), target.clone()))
                .is_err()
            {
                return Ok(());
            }
            let mut done = vec![false; total];
            let mut next = 0;
            for count in 0..total {
                // Le changement affiché passe avant les autres.
                let mut i = wanted.load(Ordering::Relaxed);
                if done.get(i) != Some(&false) {
                    while done[next] {
                        next += 1;
                    }
                    i = next;
                }
                let places = refs.locate(&refs.changes[i], radius, &target, &mut || {
                    progress(count as u64, total as u64)
                })?;
                done[i] = true;
                if tx.send(Message::Places(i, places)).is_err() {
                    break;
                }
            }
            Ok(())
        });
        self.search = Some(Search {
            job,
            results,
            priority,
        });
    }
    fn stop(&mut self) {
        self.search = None;
        self.pending = None;
        self.paused = true;
        self.notice = tr("Analyse interrompue. Cliquez sur Relancer pour reprendre.").into();
    }

    fn refresh(&mut self, tabs: &mut [Tab], trio: [usize; 3]) {
        match &self.sources {
            None if !self.paused => self.start(tabs, trio),
            Some(old) => {
                let current = trio.map(|i| tabs[i].doc.snapshot());
                if (0..3).any(|k| !old[k].same_root(current[k])) {
                    let references = (0..2).any(|k| !old[k].same_root(current[k]));
                    let sources = current.map(Clone::clone);
                    self.forget_places();
                    if references {
                        self.refs = None;
                    } else if let Some(refs) = &self.refs {
                        self.places = vec![None; refs.changes.len()];
                    }
                    self.sources = Some(sources);
                    self.paused = false;
                    self.notice.clear();
                    self.pending = Some(Instant::now() + DELAY);
                }
            }
            None => {}
        }
        if self.pending.is_some_and(|at| Instant::now() >= at) {
            self.start(tabs, trio);
        }
        self.receive();
        if self.follow && self.selected().is_some() {
            self.select(tabs, trio);
        }
    }

    fn receive(&mut self) {
        let Some(search) = &mut self.search else {
            return;
        };
        // Lire la fin de la tâche avant la file garantit que tout y est déjà.
        let end = search.job.finished();
        let messages: Vec<_> = search.results.try_iter().collect();
        for message in messages {
            match message {
                Message::Ready(refs, target) => {
                    self.places = vec![None; refs.changes.len()];
                    self.index = self.index.min(refs.changes.len().saturating_sub(1));
                    self.refs = Some(refs);
                    self.target = Some(target);
                    self.scroll = true;
                }
                Message::Places(i, places) => {
                    if i == self.index
                        && let Some((pos, manual)) = self.preferred.take()
                    {
                        if let Some(k) = places.iter().position(|p| p.pos == pos) {
                            self.choice = k;
                        } else if manual {
                            self.manual = self.evaluate(pos);
                        }
                    }
                    if self.places[i].replace(places).is_none() {
                        self.located += 1;
                    }
                }
            }
        }
        if let Some(result) = end {
            self.search = None;
            if let Err(e) = result {
                self.paused = true;
                self.notice = e.to_string();
            }
        }
    }

    fn changes(&self) -> &[Change] {
        self.refs.as_ref().map_or(&[], |r| &r.changes)
    }
    fn change(&self) -> Option<&Change> {
        self.changes().get(self.index)
    }
    fn hits(&self) -> &[Place] {
        self.places
            .get(self.index)
            .and_then(|p| p.as_deref())
            .unwrap_or_default()
    }
    fn place(&self) -> Option<Place> {
        self.manual
            .or_else(|| self.hits().get(self.choice).copied())
    }
    /// Le changement affiché, une fois ses positions connues.
    fn selected(&self) -> Option<&Change> {
        self.change()
            .filter(|_| self.manual.is_some() || self.places[self.index].is_some())
    }
    fn spans(&self) -> [Option<Range<u64>>; 3] {
        let change = self.change();
        [
            change.map(|c| c.before.clone()),
            change.map(|c| c.after.clone()),
            self.place().map(Place::span),
        ]
    }
    fn evaluate(&self, pos: u64) -> Option<Place> {
        let refs = self.refs.as_ref()?;
        refs.at(self.change()?, self.radius, self.target.as_ref()?, pos)
    }

    /// Montre les trois plages dans leurs onglets, sans changer d’onglet actif.
    fn select(&mut self, tabs: &mut [Tab], trio: [usize; 3]) {
        self.follow = false;
        for (i, span) in trio.into_iter().zip(self.spans()) {
            if let Some(span) = span {
                tabs[i].clear_columns();
                tabs[i].cursor.select(span);
                tabs[i].reason = Some(tr("Report de modifications"));
            }
        }
    }
    fn moved(&mut self) {
        self.confirm = false;
        self.shift = 0;
        self.scroll = true;
        self.follow = true;
    }
    fn choose_change(&mut self, index: usize) {
        if index >= self.changes().len() {
            return;
        }
        self.index = index;
        self.choice = 0;
        self.manual = None;
        self.preferred = None;
        self.moved();
        if let Some(search) = &self.search {
            search.priority.store(index, Ordering::Relaxed);
        }
    }
    fn choose_place(&mut self, choice: usize) {
        self.choice = choice;
        self.manual = None;
        self.moved();
    }
    pub fn next_change(&mut self, back: bool) {
        if self.mode == Mode::Three {
            return self.three.next(three::View::Runs, back);
        }
        let n = self.changes().len();
        if n > 0 {
            self.choose_change((self.index + if back { n - 1 } else { 1 }) % n);
        }
    }
    pub fn next_place(&mut self, back: bool) {
        if self.mode == Mode::Three {
            return self.three.next(three::View::Common, back);
        }
        let n = self.hits().len();
        if n > 0 {
            self.choose_place(if self.manual.is_some() {
                0
            } else {
                (self.choice + if back { n - 1 } else { 1 }) % n
            });
        }
    }
    fn set_manual(&mut self, pos: u64) -> io::Result<()> {
        let place = self.evaluate(pos).ok_or_else(|| {
            io::Error::other(tr("Le changement ne tient pas à cette adresse de C"))
        })?;
        self.manual = Some(place);
        self.moved();
        Ok(())
    }

    /// Pourquoi cet emplacement demande une confirmation.
    fn doubt(&self) -> Option<&'static str> {
        let (change, place) = (self.change()?, self.place()?);
        if place.state == State::Conflict {
            Some(tr("Les octets de C diffèrent de ceux de A et de B."))
        } else if self.manual.is_some() {
            Some(tr("Adresse choisie manuellement."))
        } else if relocate::ambiguous(self.hits()) {
            Some(tr("Plusieurs emplacements ont des scores proches."))
        } else if place.weak() || self.choice != 0 {
            Some(tr("Vérifiez cet emplacement avant de continuer."))
        } else if change.resizes() {
            Some(tr("La taille de C va changer."))
        } else {
            None
        }
    }
    fn check(&self, tabs: &[Tab], trio: [usize; 3]) -> io::Result<Place> {
        if !self.fresh(tabs, trio) {
            return Err(io::Error::other(tr("Analyse à actualiser")));
        }
        let (Some(change), Some(place)) = (self.change(), self.place()) else {
            return Err(io::Error::other(tr("Choisissez un emplacement dans C")));
        };
        if place.state == State::Applied {
            return Err(io::Error::other(tr("Ce changement est déjà dans C")));
        }
        let target = &tabs[trio[2]];
        if target.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        target
            .doc
            .capabilities()
            .check_edit(place.len, change.after.end - change.after.start)?;
        Ok(place)
    }
    /// Une seule opération annulable dans C. Les positions sont ensuite recalculées.
    fn apply(&mut self, tabs: &mut [Tab], trio: [usize; 3]) -> io::Result<u64> {
        let place = self.check(tabs, trio)?;
        let (Some(refs), Some(change)) = (&self.refs, self.change()) else {
            return Err(io::Error::other(tr("Analyse à actualiser")));
        };
        let bytes = refs.after(change).to_vec();
        let len = bytes.len() as u64;
        let target = &mut tabs[trio[2]];
        target
            .doc
            .replace(place.span(), bytes, "Report de modifications")?;
        target.clear_columns();
        target.cursor.select(place.pos..place.pos + len);
        target.reason = Some(tr("Report de modifications"));
        target.invalidate();
        self.start(tabs, trio);
        Ok(place.pos)
    }
}

/// Deux versions d’un fichier et une cible décalée, pour essayer sans rien ouvrir.
fn samples() -> [(&'static str, Vec<u8>); 3] {
    let mut before = vec![0; 1024];
    let mut n = 0x14AC_C3E2_u32;
    for byte in &mut before {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        *byte = n as u8;
    }
    before[..16].copy_from_slice(b"HEXAFORGE\0\x01\0DATA");
    before[48..64].copy_from_slice(b"RUST-EGUI-2026!!");
    let mut after = before.clone();
    after[48..52].copy_from_slice(b"EDIT");
    after[105..107].copy_from_slice(&[0xAA, 0xBB]);
    after[207] = 0x42;
    after[333..336].copy_from_slice(b"NEW");
    after[475] = 0x76;
    // Décalage de 24 octets, un octet propre à la cible, un changement déjà
    // présent, une valeur différente et un passage répété.
    let mut target = b"HEXAFORGE VERSION 2.....".to_vec();
    target.extend_from_slice(&before);
    target[24 + 43] ^= 0x40;
    target[24 + 207] = 0x42;
    target[24 + 334] ^= 0xFF;
    target.extend_from_within(24 + 440..24 + 512);
    [
        ("original.bin", before),
        ("modifie.bin", after),
        ("cible.bin", target),
    ]
}

impl crate::App {
    pub(crate) fn relocation_sample(&mut self) {
        for (name, bytes) in samples() {
            self.new_tab();
            let tab = &mut self.tabs[self.active];
            tab.doc =
                hexaforge_core::Document::from_bytes(bytes, hexaforge_core::Access::Resizable);
            tab.alias = name.into();
        }
        let mode = self.relocation.mode;
        self.relocation.prepare(&self.tabs, self.active);
        self.relocation.mode = mode;
        self.message = say!(
            "Exemple ouvert dans trois onglets en mémoire" => "Example opened in three in-memory tabs"
        );
    }
}
