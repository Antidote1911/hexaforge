//! Cooperative, read-only snapshots. The producer selects every region and
//! supplies its bytes. The consumer never opens a process memory handle.
#[cfg(test)]
mod tests;
mod transport;
mod ui;
pub(crate) use ui::Tool;

use crate::interface::say;
use crate::interface::tr;
use crate::{
    Tab,
    cli::{Imported, Process},
    job::Job,
};
use hexaforge_core::{Access, Capabilities, Document, Snapshot, Unavailable};
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    ops::Range,
    path::Path,
    sync::Arc,
};

const FORMAT: &str = "hexaforge-process-1";
const HEADER: usize = 1 << 20;
const PAYLOAD: usize = 32 << 20;
const MAX_REGIONS: usize = 4096;
const MAX_LOCAL: u64 = 256 << 20;
type Progress<'a> = dyn FnMut(u64, u64) -> bool + 'a;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Heap,
    Module,
    Stack,
    Data,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum State {
    Data,
    Denied,
    Error,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Region {
    name: String,
    #[serde(default)]
    module: String,
    kind: Kind,
    address: u64,
    size: u64,
    rights: String,
    state: State,
    #[serde(skip)]
    local: u64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    format: String,
    pid: u32,
    name: String,
    system: String,
    architecture: String,
    regions: Vec<Region>,
}

pub(crate) struct Map {
    header: Header,
    source: Process,
    bytes: u64,
}

pub(crate) struct Capture {
    map: Map,
    doc: Document,
}

impl Capture {
    pub(crate) fn tab(self) -> Tab {
        let map = self.map;
        let mut tab = Tab {
            alias: say!("{} · PID {} · capture" => "{} · PID {} · snapshot", map.header.name, map.header.pid),
            doc: self.doc,
            ..Default::default()
        };
        if let Some(first) = map.header.regions.iter().find(|r| r.state == State::Data) {
            tab.cursor.go(first.local, false, tab.doc.len());
        }
        tab.process_map = Some(Arc::new(map));
        tab
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
fn check(progress: &mut Progress<'_>, done: u64, total: u64) -> io::Result<()> {
    if progress(done, total) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Opération annulée"),
        ))
    }
}

fn label(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= 256
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

impl Header {
    // Pack unrelated regions with a single unmapped separator. Even a stack
    // and a module many terabytes apart produce a bounded local document.
    fn validate(&mut self, source: &Process) -> io::Result<usize> {
        if self.format != FORMAT
            || self.pid == 0
            || !label(&self.name)
            || !label(&self.system)
            || !label(&self.architecture)
            || !(1..=MAX_REGIONS).contains(&self.regions.len())
        {
            return Err(invalid(tr(
                "En-tête de capture invalide ou trop de régions",
            )));
        }
        if let Process::Pid(pid) = source
            && *pid != self.pid
        {
            return Err(invalid(tr(
                "Le PID de la capture ne correspond pas à la demande",
            )));
        }
        let mut previous = None;
        let mut offset = 0u64;
        let mut bytes = 0u64;
        for r in &mut self.regions {
            if !label(&r.name)
                || (!r.module.is_empty() && !label(&r.module))
                || r.size == 0
                || !matches!(r.rights.as_bytes(), [b'r' | b'-', b'w' | b'-', b'x' | b'-'])
                || (r.state != State::Denied && !r.rights.starts_with('r'))
            {
                return Err(invalid(tr("Nom, taille ou droits de région incorrects")));
            }
            if let Some(end) = previous {
                if r.address < end {
                    return Err(invalid(tr("Régions désordonnées ou superposées")));
                }
                if r.address > end {
                    offset += 1;
                }
            }
            previous = Some(
                r.address
                    .checked_add(r.size)
                    .ok_or_else(|| invalid(tr("Dépassement d’adresse du processus")))?,
            );
            r.local = offset;
            offset = offset
                .checked_add(r.size)
                .filter(|n| *n <= MAX_LOCAL)
                .ok_or_else(|| invalid(tr("La carte locale dépasse 256 Mio")))?;
            if r.state == State::Data {
                bytes += r.size;
            }
        }
        if bytes > PAYLOAD as u64 {
            return Err(invalid(tr("La capture dépasse 32 Mio de données")));
        }
        Ok(bytes as usize)
    }
}

impl Map {
    pub(crate) fn pid(&self) -> u32 {
        self.header.pid
    }
    pub(crate) fn count(&self) -> usize {
        self.header.regions.len()
    }
    pub(crate) fn readable(&self) -> u64 {
        self.bytes
    }
    pub(crate) fn description(&self) -> String {
        format!(
            "{} · PID {} · {} · {}",
            self.header.name,
            self.pid(),
            self.header.system,
            self.header.architecture
        )
    }
    pub(crate) fn for_template(
        &self,
        window: &Range<u64>,
    ) -> Arc<[hexaforge_models::language::ProcessRegion]> {
        self.header
            .regions
            .iter()
            .filter(|r| r.state == State::Data)
            .filter_map(|r| {
                let start = r.local.max(window.start);
                let end = (r.local + r.size).min(window.end);
                (start < end).then(|| hexaforge_models::language::ProcessRegion {
                    local: start - window.start..end - window.start,
                    address: r.address + (start - r.local),
                    module: r.module.clone(),
                })
            })
            .collect()
    }
    fn translate(&self, n: u64, from_local: bool) -> Option<u64> {
        let origin = |r: &Region| if from_local { r.local } else { r.address };
        let regions = &self.header.regions;
        let index = regions.partition_point(|r| origin(r) <= n).checked_sub(1)?;
        let r = &regions[index];
        let delta = n - origin(r);
        (delta < r.size).then(|| {
            if from_local {
                r.address + delta
            } else {
                r.local + delta
            }
        })
    }
}

pub(crate) fn open(source: Process) -> Job<Imported> {
    Job::named("Capture du processus de test", move |progress| {
        let capture = transport::load(source, progress)?;
        Ok(Imported::Process(Box::new(capture)))
    })
}

fn decode(source: Process, bytes: &[u8], progress: &mut Progress<'_>) -> io::Result<Capture> {
    let end = bytes
        .iter()
        .take(HEADER + 1)
        .position(|&b| b == b'\n')
        .ok_or_else(|| invalid(tr("En-tête de capture absent ou supérieur à 1 Mio")))?;
    let mut header: Header = serde_json::from_slice(&bytes[..end]).map_err(|e| {
        invalid(&say!("En-tête de capture incorrect · {e}" => "Invalid capture header · {e}"))
    })?;
    let len = header.validate(&source)?;
    let payload = &bytes[end + 1..];
    if len != payload.len() {
        return Err(invalid(tr(
            "Taille des données différente des plages lisibles annoncées",
        )));
    }
    let mut snapshot = Snapshot::default();
    let mut pos = 0;
    for (i, r) in header.regions.iter().enumerate() {
        check(progress, i as u64, header.regions.len() as u64)?;
        if snapshot.len() < r.local {
            snapshot = snapshot.concat(&Snapshot::unavailable(Unavailable::Gap, 1))?;
        }
        let part = match r.state {
            State::Denied => Snapshot::unavailable(Unavailable::Denied, r.size),
            State::Error => Snapshot::unavailable(Unavailable::ReadError, r.size),
            State::Data => {
                let n = pos + r.size as usize;
                let data = Snapshot::bytes(payload[pos..n].to_vec());
                pos = n;
                data
            }
        };
        snapshot = snapshot.concat(&part)?;
    }
    let doc = Document::from_source(
        snapshot,
        Capabilities {
            save_as: false,
            ..Access::ReadOnly.capabilities()
        },
    )?;
    check(progress, 1, 1)?;
    Ok(Capture {
        map: Map {
            header,
            source,
            bytes: len as u64,
        },
        doc,
    })
}

#[derive(Default)]
struct Filter {
    kind: Option<Kind>,
    module: String,
    local: bool,
    start: String,
    end: String,
    readable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Piece {
    index: usize,
    local: Range<u64>,
    address: u64,
}
impl Piece {
    fn len(&self) -> u64 {
        self.local.end - self.local.start
    }
}

impl Filter {
    fn pieces(&self, map: &Map) -> io::Result<Vec<Piece>> {
        let number = |s: &str, default| {
            if s.trim().is_empty() {
                Ok(default)
            } else {
                hexaforge_editor::number(s.trim())
            }
        };
        let start = number(&self.start, 0)?;
        let last = number(&self.end, u64::MAX)?;
        if last < start {
            return Err(invalid(tr("La fin précède le début de la plage")));
        }
        let module = self.module.trim().to_lowercase();
        let mut rows = vec![];
        for (index, r) in map.header.regions.iter().enumerate() {
            if self.readable && r.state != State::Data
                || self.kind.is_some_and(|k| k != r.kind)
                || (!module.is_empty() && !r.module.to_lowercase().contains(&module))
            {
                continue;
            }
            let base = if self.local { r.local } else { r.address };
            let lo = start.max(base);
            let hi = last.saturating_add(1).min(base + r.size);
            if lo >= hi {
                continue;
            }
            let skip = lo - base;
            let pos = r.local + skip;
            rows.push(Piece {
                index,
                local: pos..pos + (hi - lo),
                address: r.address + skip,
            });
        }
        Ok(rows)
    }
}

fn export(
    map: &Map,
    snapshot: &Snapshot,
    pieces: &[Piece],
    path: &Path,
    raw: bool,
    progress: &mut Progress<'_>,
) -> io::Result<u64> {
    let readable = || {
        pieces
            .iter()
            .filter(|p| map.header.regions[p.index].state == State::Data)
    };
    let total = readable().map(Piece::len).sum::<u64>();
    if total == 0 {
        return Err(invalid(tr("Aucune plage lisible à exporter")));
    }
    check(progress, 0, total)?;
    let mut output = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    if !raw {
        let regions = readable()
            .map(|p| {
                let mut r = map.header.regions[p.index].clone();
                r.address = p.address;
                r.size = p.len();
                r
            })
            .collect();
        let src = &map.header;
        let header = Header {
            format: FORMAT.into(),
            pid: src.pid,
            name: src.name.clone(),
            system: src.system.clone(),
            architecture: src.architecture.clone(),
            regions,
        };
        let encoded = serde_json::to_vec(&header)?;
        if encoded.len() > HEADER {
            return Err(invalid(tr("En-tête de capture supérieur à 1 Mio")));
        }
        output.write_all(&encoded)?;
        output.write_all(b"\n")?;
    }
    let mut buf = vec![0; total.min(1 << 16) as usize];
    let mut done = 0;
    for p in readable() {
        let mut pos = p.local.start;
        while pos < p.local.end {
            let n = (p.local.end - pos).min(buf.len() as u64) as usize;
            snapshot.read(pos, &mut buf[..n])?;
            output.write_all(&buf[..n])?;
            pos += n as u64;
            done += n as u64;
            check(progress, done, total)?;
        }
    }
    output.as_file().sync_all()?;
    check(progress, total, total)?;
    output.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(total)
}
