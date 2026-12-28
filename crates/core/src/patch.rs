//! Correctifs IPS et IPS32. La lecture prépare un instantané indépendant et
//! valide la totalité du flux avant de proposer une modification du document.
use crate::language::tr;
use crate::{Document, Snapshot};
use std::{
    io::{self, Write},
    ops::Range,
};

const MAX_RANGES: usize = 250_000;
const BLOCK: u64 = 1 << 20;
const MAX_RECORD: u64 = u16::MAX as u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Ips,
    Ips32,
}
impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ips => "IPS",
            Self::Ips32 => "IPS32",
        }
    }
    fn header(self) -> &'static [u8] {
        match self {
            Self::Ips => b"PATCH",
            Self::Ips32 => b"IPS32",
        }
    }
    fn footer(self) -> &'static [u8] {
        match self {
            Self::Ips => b"EOF",
            Self::Ips32 => b"EEOF",
        }
    }
    fn width(self) -> usize {
        self.footer().len()
    }
    fn limit(self) -> u64 {
        1 << (8 * self.width())
    }
    fn address(self, n: u64, out: &mut dyn Write) -> io::Result<()> {
        if n >= self.limit() {
            return Err(invalid(tr(
                "Adresse ou taille non représentable dans ce format",
            )));
        }
        out.write_all(&n.to_be_bytes()[8 - self.width()..])
    }
}
fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}
fn check(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Opération annulée"),
        ))
    }
}
fn continuous(s: &Snapshot) -> io::Result<()> {
    if s.has_gaps() {
        return Err(invalid(tr("Les correctifs exigent des données continues")));
    }
    Ok(())
}
fn integer(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0, |v, &b| (v << 8) | b as u64)
}
struct Reader<'a> {
    patch: &'a Snapshot,
    pos: u64,
}
impl Reader<'_> {
    fn take(&mut self, n: u64) -> io::Result<Range<u64>> {
        let start = self.pos;
        self.pos = start
            .checked_add(n)
            .filter(|&v| v <= self.patch.len())
            .ok_or_else(|| invalid(tr("Correctif tronqué ou marqueur final absent")))?;
        Ok(start..self.pos)
    }
    fn number(&mut self, width: usize) -> io::Result<u64> {
        let mut buf = [0; 4];
        let r = self.take(width as u64)?;
        self.patch.read(r.start, &mut buf[..width])?;
        Ok(integer(&buf[..width]))
    }
}

pub struct Plan {
    original: Snapshot,
    result: Snapshot,
    ranges: Vec<Range<u64>>,
    format: Option<Format>,
    records: usize,
}

impl Plan {
    pub fn original(&self) -> &Snapshot {
        &self.original
    }
    pub fn result(&self) -> &Snapshot {
        &self.result
    }
    pub fn ranges(&self) -> &[Range<u64>] {
        &self.ranges
    }
    pub fn format(&self) -> Option<Format> {
        self.format
    }
    pub fn records(&self) -> usize {
        self.records
    }

    pub fn decode(
        source: &Snapshot,
        patch: &Snapshot,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        continuous(source)?;
        continuous(patch)?;
        let mut rd = Reader { patch, pos: 0 };
        let magic = patch.slice(rd.take(5)?)?;
        let format = [Format::Ips, Format::Ips32]
            .into_iter()
            .find(|f| f.header() == magic)
            .ok_or_else(|| invalid(tr("Signature IPS ou IPS32 attendue")))?;
        let mut result = source.clone();
        let mut ranges = Vec::new();
        let width = format.width();
        let stop = integer(format.footer());
        loop {
            check(progress(rd.pos, patch.len()))?;
            let at = rd.number(width)?;
            if at == stop {
                break;
            }
            if ranges.len() >= MAX_RANGES {
                return Err(invalid(tr(
                    "Plus de 250 000 enregistrements dans le correctif",
                )));
            }
            let n = rd.number(2)?;
            let bytes = if n == 0 {
                let count = rd.number(2)?;
                if count == 0 {
                    return Err(invalid(tr("Répétition de longueur nulle")));
                }
                let value = rd.number(1)? as u8;
                Snapshot::repeated(vec![value], count)?
            } else {
                patch.subrange(rd.take(n)?)?
            };
            let end = at + bytes.len();
            if end > format.limit() {
                return Err(invalid(tr(
                    "Un enregistrement dépasse la plage d’adresses du format",
                )));
            }
            if at > result.len() {
                result = result.concat(&Snapshot::repeated(vec![0], at - result.len())?)?;
            }
            result = result.replace(at..end.min(result.len()), bytes)?;
            ranges.push(at..end);
        }
        let records = ranges.len();
        if rd.pos != patch.len() {
            if patch.len() - rd.pos != width as u64 {
                return Err(invalid(tr("Données inattendues après le marqueur final")));
            }
            let size = rd.number(width)?;
            result = if size > result.len() {
                result.concat(&Snapshot::repeated(vec![0], size - result.len())?)?
            } else {
                result.subrange(0..size)?
            };
        }
        // L’ordre des écritures est significatif si deux enregistrements se recouvrent.
        // On fusionne leurs bornes seulement après application de la taille finale.
        for r in &mut ranges {
            r.end = r.end.min(result.len());
        }
        if source.len() != result.len() {
            ranges.push(source.len().min(result.len())..source.len().max(result.len()));
        }
        ranges.retain(|r| !r.is_empty());
        ranges.sort_unstable_by_key(|r| r.start);
        let mut spans: Vec<Range<u64>> = Vec::new();
        for r in ranges {
            if let Some(last) = spans.last_mut()
                && last.end >= r.start
            {
                last.end = last.end.max(r.end);
            } else {
                spans.push(r);
            }
        }
        check(progress(patch.len(), patch.len()))?;
        Ok(Self {
            original: source.clone(),
            result,
            ranges: spans,
            format: Some(format),
            records,
        })
    }

    pub fn modified(
        source: &Snapshot,
        modified: &Snapshot,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        if modified.len() != source.len() {
            return Err(invalid(tr(
                "Le fichier modifié doit avoir la même taille que le document actif",
            )));
        }
        let mut result = source.clone();
        let mut ranges = Vec::new();
        differences(source, modified, 0, progress, |r, _| {
            if ranges.len() >= MAX_RANGES {
                return Err(invalid(tr("Plus de 250 000 plages différentes")));
            }
            result = result.replace(r.clone(), modified.subrange(r.clone())?)?;
            ranges.push(r);
            Ok(())
        })?;
        Ok(Self {
            original: source.clone(),
            result,
            records: ranges.len(),
            ranges,
            format: None,
        })
    }

    fn envelope(&self) -> Option<(Range<u64>, Range<u64>)> {
        let start = self.ranges.first()?.start;
        let end = self.ranges.last()?.end;
        Some((
            start..end.min(self.original.len()),
            start..end.min(self.result.len()),
        ))
    }
    pub fn validate(&self, doc: &Document) -> io::Result<()> {
        if !self.original.same_root(doc.snapshot()) {
            return Err(io::Error::other(tr("Le document a changé depuis l’aperçu")));
        }
        if let Some((a, b)) = self.envelope() {
            doc.capabilities()
                .check_edit(a.end - a.start, b.end - b.start)?;
        }
        Ok(())
    }
    pub fn apply(&self, doc: &mut Document) -> io::Result<()> {
        self.validate(doc)?;
        let Some((a, b)) = self.envelope() else {
            return Ok(());
        };
        let label = match self.format {
            Some(Format::Ips) => "Correctif IPS",
            Some(Format::Ips32) => "Correctif IPS32",
            None => "Importer les différences",
        };
        doc.replace_snapshot(a, self.result.subrange(b)?, label)
    }
}

// La longueur excédentaire de la cible fait partie du dernier enregistrement.
// Le raccourcissement est représenté séparément, après le marqueur de fin.
fn differences(
    a: &Snapshot,
    b: &Snapshot,
    bridge: u64,
    progress: &mut dyn FnMut(u64, u64) -> bool,
    mut emit: impl FnMut(Range<u64>, &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()>,
) -> io::Result<()> {
    continuous(a)?;
    continuous(b)?;
    let len = a.len().min(b.len());
    let mut at = 0;
    let mut open: Option<Range<u64>> = None;
    let mut left = vec![0; len.min(BLOCK) as usize];
    let mut right = left.clone();
    while at < len {
        check(progress(at, b.len()))?;
        let n = (len - at).min(BLOCK) as usize;
        a.read(at, &mut left[..n])?;
        b.read(at, &mut right[..n])?;
        if left[..n] != right[..n] {
            for i in 0..n {
                if left[i] == right[i] {
                    continue;
                }
                let pos = at + i as u64;
                if let Some(r) = &mut open
                    && pos - r.end <= bridge
                {
                    r.end = pos + 1;
                } else if let Some(r) = open.replace(pos..pos + 1) {
                    emit(r, progress)?;
                }
            }
        }
        at += n as u64;
    }
    if b.len() > len {
        if let Some(r) = &mut open
            && len - r.end <= bridge
        {
            r.end = b.len();
        } else if let Some(r) = open.replace(len..b.len()) {
            emit(r, progress)?;
        }
    }
    if let Some(r) = open {
        emit(r, progress)?;
    }
    check(progress(b.len(), b.len()))
}

/// Visit maximal changed ranges at equal physical offsets, including either unequal tail.
pub fn changed_ranges(
    saved: &Snapshot,
    current: &Snapshot,
    progress: &mut dyn FnMut(u64, u64) -> bool,
    mut emit: impl FnMut(Range<u64>) -> io::Result<()>,
) -> io::Result<()> {
    check(progress(0, saved.len().max(current.len())))?;
    if saved.same_root(current) {
        return check(progress(1, 1));
    }
    let (a, b) = if saved.len() > current.len() {
        (current, saved)
    } else {
        (saved, current)
    };
    differences(a, b, 0, progress, |range, _| emit(range))
}

pub fn encode(
    format: Format,
    source: &Snapshot,
    target: &Snapshot,
    out: &mut dyn Write,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    if source.len() != target.len() && target.len() > format.limit() {
        return Err(invalid(tr(
            "La nouvelle taille dépasse la limite du format",
        )));
    }
    check(progress(0, target.len()))?;
    out.write_all(format.header())?;
    let reserved = integer(format.footer());
    let mut records = 0;
    let mut last_progress = 0;
    let mut scan = |at: u64, total: u64| {
        last_progress = last_progress.max(at);
        progress(last_progress, total)
    };
    differences(
        source,
        target,
        format.width() as u64 + 2,
        &mut scan,
        |r, callback| {
            if r.end > format.limit() {
                return Err(invalid(tr(
                    "Décalage hors limites pour ce format de correctif",
                )));
            }
            let mut pos = r.start;
            while pos < r.end {
                check(callback(pos, target.len()))?;
                records += 1;
                if records > MAX_RANGES {
                    return Err(invalid(tr("Plus de 250 000 enregistrements requis")));
                }
                // Une adresse identique au marqueur de fin doit commencer un octet plus tôt.
                let start = if pos == reserved { pos - 1 } else { pos };
                let end = (start + MAX_RECORD).min(r.end);
                let block = target.slice(start..end)?;
                format.address(start, out)?;
                let len = (block.len() as u16).to_be_bytes();
                if block.len() > 3 && block.iter().all(|&b| b == block[0]) {
                    out.write_all(&[0, 0])?;
                    out.write_all(&len)?;
                    out.write_all(&block[..1])?;
                } else {
                    out.write_all(&len)?;
                    out.write_all(&block)?;
                }
                pos = end;
            }
            Ok(())
        },
    )?;
    out.write_all(format.footer())?;
    if source.len() > target.len() {
        format.address(target.len(), out)?;
    }
    Ok(())
}
