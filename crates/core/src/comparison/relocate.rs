//! Report d’une modification. Les changements viennent de deux références A et B,
//! puis chacun est relocalisé dans une cible C d’après les octets qui l’entourent.
use crate::language::tr;
use crate::{Snapshot, say};
use std::{collections::HashMap, io, ops::Range};

pub const MAX_CHANGES: usize = 100_000;
pub const MAX_PLACES: usize = 12;
/// La recherche exige des octets contigus, donc une copie de chaque source.
pub const MAX_BYTES: u64 = 512 << 20;

/// Renvoie `false` pour interrompre le calcul.
type Alive<'a> = &'a mut dyn FnMut() -> bool;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub before: Range<u64>,
    pub after: Range<u64>,
}
impl Change {
    pub fn resizes(&self) -> bool {
        self.before.end - self.before.start != self.after.end - self.after.start
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum State {
    Original,
    Applied,
    Conflict,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    pub pos: u64,
    pub len: u64,
    pub matching: usize,
    pub context: usize,
    pub score: usize,
    pub state: State,
}
impl Place {
    pub fn span(self) -> Range<u64> {
        self.pos..self.pos + self.len
    }
    pub fn weak(self) -> bool {
        self.context < 6 || self.score < 85 || self.state == State::Conflict
    }
}

/// Les deux meilleurs scores sont trop proches pour choisir sans vérifier.
pub fn ambiguous(places: &[Place]) -> bool {
    places.len() > 1 && places[0].score.saturating_sub(places[1].score) <= 5
}

/// Copie contiguë d’une source. Les adresses non mappées sont refusées.
pub fn load(source: &Snapshot) -> io::Result<Vec<u8>> {
    if source.has_gaps() {
        return Err(io::Error::other(tr(
            "La plage source contient des adresses non mappées",
        )));
    }
    if source.len() > MAX_BYTES {
        return Err(io::Error::other(say!(
            "Le report de modifications accepte des documents de {} Mio au plus" => "Change porting accepts documents up to {} MiB",
            MAX_BYTES >> 20
        )));
    }
    source.slice(0..source.len())
}

pub struct References {
    pub a: Vec<u8>,
    pub b: Vec<u8>,
    pub changes: Vec<Change>,
    /// La liste s’arrête à `MAX_CHANGES`.
    pub truncated: bool,
}

fn interrupted() -> io::Error {
    io::Error::new(
        io::ErrorKind::Interrupted,
        tr("Report de modifications interrompu"),
    )
}

fn index(range: &Range<u64>) -> Range<usize> {
    range.start as usize..range.end as usize
}

impl References {
    pub fn new(a: Vec<u8>, b: Vec<u8>, alive: Alive) -> io::Result<Self> {
        let (changes, truncated) = changes(&a, &b, alive).ok_or_else(interrupted)?;
        Ok(Self {
            a,
            b,
            changes,
            truncated,
        })
    }
    pub fn before(&self, change: &Change) -> &[u8] {
        &self.a[index(&change.before)]
    }
    pub fn after(&self, change: &Change) -> &[u8] {
        &self.b[index(&change.after)]
    }
    /// Meilleurs emplacements dans C, par score décroissant.
    pub fn locate(
        &self,
        change: &Change,
        radius: usize,
        c: &[u8],
        alive: Alive,
    ) -> io::Result<Vec<Place>> {
        Pattern::new(self, change, radius)
            .locate(c, alive)
            .ok_or_else(interrupted)
    }
    /// Évalue une adresse choisie à la main. `None` si la plage sort de C.
    pub fn at(&self, change: &Change, radius: usize, c: &[u8], pos: u64) -> Option<Place> {
        Pattern::new(self, change, radius).at(c, usize::try_from(pos).ok()?, true)
    }
}

// Quand les tailles diffèrent, reprendre sur une suite commune d’octets.
// La fenêtre borne le travail même si des parties entières sont sans rapport.
fn resync(a: &[u8], b: &[u8]) -> Option<(usize, usize)> {
    const WINDOW: usize = 4096;
    let shortest = a.len().min(b.len());
    let width = if shortest < 16 { 4 } else { 8 };
    if shortest < width {
        return None;
    }
    let mut left = HashMap::new();
    let mut right = HashMap::new();
    for i in 0..=WINDOW.min(a.len().max(b.len()) - width) {
        if let Some(key) = a.get(i..i + width) {
            if let Some(&j) = right.get(key) {
                return Some((i, j));
            }
            left.entry(key).or_insert(i);
        }
        if let Some(key) = b.get(i..i + width) {
            if let Some(&j) = left.get(key) {
                return Some((j, i));
            }
            right.entry(key).or_insert(i);
        }
    }
    None
}

fn changes(a: &[u8], b: &[u8], alive: Alive) -> Option<(Vec<Change>, bool)> {
    const STEP: usize = 1 << 20;
    let mut result = Vec::new();
    let suffix = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[..a.len() - suffix], &b[..b.len() - suffix]);
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if !alive() {
            return None;
        }
        let same = a[i..]
            .iter()
            .zip(&b[j..])
            .take(STEP)
            .take_while(|(x, y)| x == y)
            .count();
        if same > 0 {
            i += same;
            j += same;
            continue;
        }
        if result.len() == MAX_CHANGES {
            return Some((result, true));
        }
        let start = (i, j);
        if a.len() - i == b.len() - j {
            let n = a[i..]
                .iter()
                .zip(&b[j..])
                .take_while(|(x, y)| x != y)
                .count();
            i += n;
            j += n;
        } else if let Some((di, dj)) = resync(&a[i..], &b[j..]) {
            i += di;
            j += dj;
        } else {
            i = a.len();
            j = b.len();
        }
        result.push(Change {
            before: start.0 as u64..i as u64,
            after: start.1 as u64..j as u64,
        });
    }
    Some((result, false))
}

struct Pattern<'a> {
    old: &'a [u8],
    new: &'a [u8],
    origin: usize,
    // À la distance d, la position est début-1-d ou fin+d. Les voisins qui
    // changent eux-mêmes entre A et B ne figurent pas dans ces listes.
    left: Vec<(usize, u8)>,
    right: Vec<(usize, u8)>,
}

impl<'a> Pattern<'a> {
    fn new(refs: &'a References, change: &Change, radius: usize) -> Self {
        let (a, b) = (&refs.a, &refs.b);
        let (before, after) = (index(&change.before), index(&change.after));
        let mut left = Vec::new();
        let mut right = Vec::new();
        for d in 0..radius {
            if d < before.start && d < after.start {
                let v = a[before.start - 1 - d];
                if v == b[after.start - 1 - d] {
                    left.push((d, v));
                }
            }
            if let Some(&v) = a.get(before.end + d)
                && Some(&v) == b.get(after.end + d)
            {
                right.push((d, v));
            }
        }
        Self {
            old: refs.before(change),
            new: refs.after(change),
            origin: before.start,
            left,
            right,
        }
    }

    fn evaluate(&self, c: &[u8], pos: usize, len: usize, manual: bool) -> Option<Place> {
        let end = pos.checked_add(len)?;
        let window = c.get(pos..end)?;
        let context = self.left.len() + self.right.len();
        let mut matching = 0;
        for &(d, v) in &self.left {
            matching += usize::from(pos > d && c[pos - 1 - d] == v);
        }
        for &(d, v) in &self.right {
            matching += usize::from(c.get(end + d) == Some(&v));
        }
        // Un octet commun isolé, sans voisin concordant, ne localise rien.
        if !manual && context > 0 && matching * 3 < context && len < 4 && matching + len < 6 {
            return None;
        }
        let state = if window == self.new {
            State::Applied
        } else if window == self.old {
            State::Original
        } else {
            State::Conflict
        };
        if !manual && state == State::Conflict && (context == 0 || matching * 2 < context) {
            return None;
        }
        if !manual && context == 0 && window.is_empty() && !c.is_empty() {
            return None;
        }
        let exact = state != State::Conflict;
        let score = (80 * matching + context / 2)
            .checked_div(context)
            .map_or(if exact { 100 } else { 0 }, |neighbours| {
                neighbours + if exact { 20 } else { 0 }
            });
        Some(Place {
            pos: pos as u64,
            len: len as u64,
            matching,
            context,
            score,
            state,
        })
    }

    fn at(&self, c: &[u8], pos: usize, manual: bool) -> Option<Place> {
        let first = self.evaluate(c, pos, self.old.len(), manual);
        if self.old.len() == self.new.len() {
            return first;
        }
        // Un changement de taille peut déjà figurer dans C. Retenir la nouvelle
        // longueur seulement si le remplacement et ses voisins le confirment.
        let second = self
            .evaluate(c, pos, self.new.len(), manual)
            .filter(|m| m.state == State::Applied);
        match (first, second) {
            (Some(x), Some(y))
                if y.score > x.score || (y.score == x.score && self.old.is_empty()) =>
            {
                Some(y)
            }
            (Some(x), _) => Some(x),
            (None, y) => y,
        }
    }

    fn consider(&self, c: &[u8], pos: usize, best: &mut Vec<Place>) {
        let Some(place) = self.at(c, pos, false) else {
            return;
        };
        let origin = self.origin as u64;
        let key = |m: &Place| (100 - m.score, m.pos.abs_diff(origin), m.pos);
        if best.len() == MAX_PLACES && key(&place) >= key(&best[MAX_PLACES - 1]) {
            return;
        }
        let at = best.partition_point(|m| key(m) < key(&place));
        if best.get(at).is_none_or(|m| m.pos != place.pos) {
            best.insert(at, place);
            best.truncate(MAX_PLACES);
        }
    }

    fn exhaustive(&self, c: &[u8], alive: Alive) -> Option<Vec<Place>> {
        let mut best = Vec::new();
        // Suivre l’ordre de départage. Une zone répétitive peut fournir les
        // douze meilleures positions en quelques itérations.
        let origin = self.origin.min(c.len());
        for distance in 0..=origin.max(c.len() - origin) {
            if distance % 4096 == 0 && !alive() {
                return None;
            }
            if let Some(pos) = origin.checked_sub(distance) {
                self.consider(c, pos, &mut best);
            }
            if distance > 0 && origin + distance <= c.len() {
                self.consider(c, origin + distance, &mut best);
            }
            if best.len() == MAX_PLACES && best[MAX_PLACES - 1].score == 100 {
                break;
            }
        }
        Some(best)
    }

    fn locate(&self, c: &[u8], alive: Alive) -> Option<Vec<Place>> {
        if c.len() <= 65_536 {
            return self.exhaustive(c, alive);
        }
        let seeds = self.seeds();
        if seeds.is_empty() {
            return self.exhaustive(c, alive);
        }
        let mut best = Vec::new();
        self.consider(c, self.origin, &mut best);
        // Une cible longue est parcourue par courtes suites stables autour du
        // changement. Un seul passage complet prend le relais si ces repères
        // sont absents ou trop fréquents.
        for (relative, word) in seeds {
            if !alive() {
                return None;
            }
            let finder = memchr::memmem::Finder::new(&word);
            for (repeats, at) in overlapping(&finder, c).enumerate() {
                if repeats >= 4096 {
                    return self.exhaustive(c, alive);
                }
                if let Some(pos) = at.checked_add_signed(-relative) {
                    self.consider(c, pos, &mut best);
                }
            }
        }
        if best.is_empty() {
            self.exhaustive(c, alive)
        } else {
            Some(best)
        }
    }

    fn seeds(&self) -> Vec<(isize, Vec<u8>)> {
        let mut seeds = Vec::new();
        for (neighbours, left) in [(&self.left, true), (&self.right, false)] {
            for part in neighbours.chunks(3) {
                let (first, last) = (part[0].0, part[part.len() - 1].0);
                if part.len() < 2 || last - first != part.len() - 1 {
                    continue;
                }
                let mut word: Vec<u8> = part.iter().map(|&(_, v)| v).collect();
                if left {
                    word.reverse();
                    seeds.push((-(last as isize) - 1, word));
                } else {
                    seeds.push(((self.old.len() + first) as isize, word.clone()));
                    if self.old.len() != self.new.len() {
                        seeds.push(((self.new.len() + first) as isize, word));
                    }
                }
            }
        }
        for bytes in [self.old, self.new] {
            if bytes.len() >= 2 {
                seeds.push((0, bytes[..bytes.len().min(8)].to_owned()));
            }
        }
        seeds
    }
}

fn overlapping<'a>(
    finder: &'a memchr::memmem::Finder<'a>,
    data: &'a [u8],
) -> impl Iterator<Item = usize> + 'a {
    let mut start = 0;
    std::iter::from_fn(move || {
        let at = start + finder.find(&data[start..])?;
        start = at + 1;
        Some(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refs(a: &[u8], b: &[u8]) -> References {
        References::new(a.to_vec(), b.to_vec(), &mut || true).unwrap()
    }
    fn find(a: &[u8], b: &[u8], c: &[u8]) -> Vec<Place> {
        let r = refs(a, b);
        assert!(!r.truncated);
        assert_eq!(r.changes.len(), 1);
        r.locate(&r.changes[0], 16, c, &mut || true).unwrap()
    }

    #[test]
    fn only_a_and_b_determine_the_changed_ranges() {
        let change = |r: Range<u64>| Change {
            before: r.clone(),
            after: r,
        };
        assert_eq!(
            refs(b"12a45bcd90", b"12A45BCD90").changes,
            [change(2..3), change(5..8)]
        );
        assert!(refs(b"same", b"same").changes.is_empty());
        assert!(refs(b"", b"").changes.is_empty());
    }

    #[test]
    fn shifted_context_beats_a_decoy_at_the_same_offset() {
        let hits = find(
            b"abcdefgh-OLD-ijklmnop",
            b"abcdefgh-NEW-ijklmnop",
            b"aaaaaaaa-OLD-aaaaaaaa|abcXefgh-OLD-ijklmnop",
        );
        assert_eq!((hits[0].pos, hits[0].state), (31, State::Original));
        assert_eq!(hits[0].matching, 17);
        assert!(hits[0].score >= 90);
    }

    #[test]
    fn distinguishes_conflict_applied_and_no_evidence() {
        let a = b"abcdefgh-1234-ijklmnop";
        let b = b"abcdefgh-ABCD-ijklmnop";
        let hits = find(a, b, b"xxabcdefgh-WXYZ-ijklmnop");
        assert_eq!((hits[0].pos, hits[0].state), (11, State::Conflict));
        assert_eq!(hits[0].score, 80);
        assert!(hits[0].weak());
        assert_eq!(find(a, b, b)[0].state, State::Applied);
        assert!(find(a, b, b"completely unrelated bytes").is_empty());
        assert!(find(a, b, b"").is_empty());
    }

    #[test]
    fn equal_places_are_ambiguous_and_ordered_by_distance() {
        let hits = find(
            b"prefix-1-suffix",
            b"prefix-2-suffix",
            b"prefix-1-suffix!prefix-1-suffix",
        );
        assert_eq!((hits[0].pos, hits[1].pos), (7, 23));
        assert!(ambiguous(&hits));
        assert!(!ambiguous(&hits[..1]));
    }

    #[test]
    fn neighbours_changed_in_b_are_ignored() {
        let r = refs(b"0123456789abcdefgh", b"012X4Y6789abcdefgh");
        let hits = r
            .locate(&r.changes[1], 16, b"---012X456789abcdefgh", &mut || true)
            .unwrap();
        assert_eq!((hits[0].pos, hits[0].score), (8, 100));
    }

    #[test]
    fn added_and_removed_bytes_may_already_be_present() {
        let a = b"left--right".as_slice();
        let b = b"left-HELLO-right".as_slice();
        for (src, dst) in [(a, b), (b, a)] {
            for (bytes, state) in [(src, State::Original), (dst, State::Applied)] {
                let hits = find(src, dst, &[b"...".as_slice(), bytes].concat());
                assert_eq!((hits[0].pos, hits[0].state), (8, state));
            }
        }
        assert_eq!(find(b"", b"abc", b"")[0].state, State::Original);
        assert_eq!(find(b"abc", b"", b"")[0].state, State::Applied);
    }

    #[test]
    fn changes_resynchronize_after_a_length_change() {
        let r = refs(b"abc|abcdefghijklm|123|end", b"abcXY|abcdefghijklm|XYZ|end");
        assert_eq!(r.changes.len(), 2);
        assert_eq!(r.changes[0].before, 3..3);
        assert!(r.changes[0].resizes() && !r.changes[1].resizes());
        assert_eq!(r.after(&r.changes[0]), b"XY");
        assert_eq!(r.before(&r.changes[1]), b"123");
        assert_eq!(r.after(&r.changes[1]), b"XYZ");
    }

    #[test]
    fn large_target_matches_an_unaligned_offset_with_another_value() {
        let a = b"abcdefghijklmnop!qrstuvwxyz012345";
        let b = b"abcdefghijklmnop?qrstuvwxyz012345";
        let mut c = vec![0; 220_000];
        let pos = 178_331;
        c[pos..pos + a.len()].copy_from_slice(a);
        c[pos + 16] = b'%';
        c[pos + 14] = 0;
        c[pos + 19] = 0;
        let hits = find(a, b, &c);
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].pos, hits[0].state),
            (pos as u64 + 16, State::Conflict)
        );
        assert_eq!(hits[0].matching, 30);
    }

    #[test]
    fn manual_places_stay_inside_and_cancellation_is_reported() {
        let r = refs(b"abcdefgh", b"abcXefgh");
        let c = b"zzzzzzzz";
        let change = &r.changes[0];
        assert!(r.locate(change, 16, c, &mut || true).unwrap().is_empty());
        assert_eq!(r.at(change, 16, c, 7).unwrap().state, State::Conflict);
        assert!(r.at(change, 16, c, 8).is_none());
        assert!(r.at(change, 16, c, u64::MAX).is_none());
        let e = r.locate(change, 16, c, &mut || false).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn unmapped_sources_are_refused() {
        let gap = Snapshot::from_regions(vec![(4, vec![1])]).unwrap();
        assert!(load(&gap).is_err());
        assert_eq!(load(&Snapshot::bytes(vec![1, 2])).unwrap(), [1, 2]);
    }
}
