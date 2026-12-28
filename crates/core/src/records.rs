//! Strict text record import. Data occupies its declared address. Unspecified
//! addresses do not become zeroes, and conflicting records are rejected.
mod export;
use crate::language::tr;
use crate::say;
use crate::{Access, Document, Snapshot};
pub use export::{Export, ExportOptions, Variant};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Default, Serialize, Deserialize, Debug, PartialEq, Eq, Hash)]
#[serde(default)]
pub struct ImportOptions {
    pub intel_words: bool,
    pub motorola_words: bool,
    pub rebase: bool,
    pub fill: Option<u8>,
}

use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, BufRead, BufReader, Read},
    ops::Range,
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Intel,
    Motorola,
}
impl Format {
    pub fn label(self) -> &'static str {
        match self {
            Self::Intel => "Intel HEX",
            Self::Motorola => "Motorola S-Record",
        }
    }
}

pub struct Image {
    pub options: ImportOptions,
    pub base: u64,
    pub document: Document,
    pub format: Format,
    pub regions: Vec<Range<u64>>,
    pub byte_count: u64,
}

#[derive(Default)]
struct Parser {
    options: ImportOptions,
    format: Option<Format>,
    regions: BTreeMap<u64, Vec<u8>>,
    count: u64,
    base: u64,
    ended: bool,
}
fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

impl Parser {
    fn add(&mut self, at: u64, data: &[u8]) -> io::Result<()> {
        self.count += 1;
        if data.is_empty() {
            return Ok(());
        }
        let words = match self.format {
            Some(Format::Intel) => self.options.intel_words,
            Some(Format::Motorola) => self.options.motorola_words,
            None => false,
        };
        let unit = if words { 2 } else { 1 };
        let at = at * unit;
        let end = at + data.len() as u64;
        if end > unit << 32 {
            return Err(invalid(tr("Adresse au-delà de 32 bits")));
        }
        if self.regions.range(at..end).next().is_some() {
            return Err(invalid(tr("Données superposées")));
        }
        if let Some((&start, prev)) = self.regions.range_mut(..at).next_back() {
            let prev_end = start + prev.len() as u64;
            if prev_end > at {
                return Err(invalid(tr("Données superposées")));
            }
            if prev_end == at {
                prev.extend_from_slice(data);
                return Ok(());
            }
        }
        self.regions.insert(at, data.to_vec());
        Ok(())
    }
    fn line(&mut self, line: &[u8]) -> io::Result<()> {
        let line = line.trim_ascii();
        if line.is_empty() {
            return Ok(());
        }
        if self.ended {
            return Err(invalid(tr("Données après la fin des enregistrements")));
        }
        let (format, kind, hex) = match line {
            [b':', rest @ ..] => (Format::Intel, 0, rest),
            [b'S', n @ b'0'..=b'9', rest @ ..] => (Format::Motorola, n - b'0', rest),
            _ => {
                return Err(invalid(tr(
                    "Enregistrement Intel HEX ou Motorola S-Record attendu",
                )));
            }
        };
        if *self.format.get_or_insert(format) != format {
            return Err(invalid(tr("Formats mélangés")));
        }
        if !hex.len().is_multiple_of(2) || hex.is_empty() {
            return Err(invalid(tr("Nombre de chiffres incorrect")));
        }
        let mut bytes = Vec::with_capacity(hex.len() / 2);
        for &[a, b] in hex.as_chunks::<2>().0 {
            let digit = |b: u8| {
                (b as char)
                    .to_digit(16)
                    .ok_or_else(|| invalid(tr("Caractère non hexadécimal")))
            };
            bytes.push(((digit(a)? << 4) | digit(b)?) as u8);
        }
        let sum = bytes.iter().copied().fold(0u8, u8::wrapping_add);
        let expected = match format {
            Format::Intel => 0,
            Format::Motorola => 255,
        };
        if sum != expected {
            return Err(invalid(tr("Somme de contrôle incorrecte")));
        }
        match format {
            Format::Intel => self.intel(&bytes),
            Format::Motorola => self.motorola(kind, &bytes),
        }
    }
    fn intel(&mut self, b: &[u8]) -> io::Result<()> {
        if b.len() != b[0] as usize + 5 {
            return Err(invalid(tr("Longueur Intel HEX incorrecte")));
        }
        let offset = u16::from_be_bytes([b[1], b[2]]) as u64;
        let payload = &b[4..b.len() - 1];
        match (b[3], offset, payload) {
            (0, _, data) => self.add(self.base + offset, data)?,
            (1, 0, []) => self.ended = true,
            (t @ (2 | 4), 0, [a, b]) => {
                self.base = (u16::from_be_bytes([*a, *b]) as u64) << if t == 2 { 4 } else { 16 };
            }
            (3 | 5, 0, [_, _, _, _]) => {} // Execution addresses are metadata.
            _ => return Err(invalid(tr("Type, adresse ou longueur Intel HEX invalide"))),
        }
        Ok(())
    }
    fn motorola(&mut self, kind: u8, b: &[u8]) -> io::Result<()> {
        let width = match kind {
            0 | 1 | 5 | 9 => 2,
            2 | 6 | 8 => 3,
            3 | 7 => 4,
            _ => return Err(invalid(tr("Type S-Record inconnu"))),
        };
        if b.len() != b[0] as usize + 1 || b.len() < width + 2 {
            return Err(invalid(tr("Longueur S-Record incorrecte")));
        }
        let at = b[1..=width]
            .iter()
            .fold(0u64, |acc, &b| acc << 8 | b as u64);
        let payload = &b[1 + width..b.len() - 1];
        match kind {
            0 => {}
            1..=3 => self.add(at, payload)?,
            _ if !payload.is_empty() => return Err(invalid(tr("Données inattendues"))),
            5 | 6 if at != self.count => {
                return Err(invalid(tr("Nombre de lignes de données incorrect")));
            }
            7..=9 => self.ended = true,
            _ => {}
        }
        Ok(())
    }
    fn finish(self) -> io::Result<Image> {
        let format = self.format.ok_or_else(|| invalid(tr("Fichier vide")))?;
        if format == Format::Intel && !self.ended {
            return Err(invalid(tr("Fin de fichier Intel HEX manquante")));
        }
        if self.regions.is_empty() {
            return Err(invalid(tr("Aucune donnée à importer")));
        }
        let base = if self.options.rebase {
            *self.regions.first_key_value().unwrap().0
        } else {
            0
        };
        let regions = self.regions.into_iter().map(|(at, data)| (at - base, data));
        let snapshot = if let Some(value) = self.options.fill {
            let mut result = Snapshot::default();
            for (at, data) in regions {
                if at > result.len() {
                    result = result.concat(&Snapshot::repeated(vec![value], at - result.len())?)?;
                }
                result = result.concat(&Snapshot::bytes(data))?;
            }
            result
        } else {
            Snapshot::from_regions(regions.collect())?
        };
        let regions = snapshot.mapped_ranges(0..snapshot.len())?;
        let mut caps = Access::ReadOnly.capabilities();
        caps.save_as = false;
        Ok(Image {
            options: self.options,
            base,
            byte_count: regions.iter().map(|r| r.end - r.start).sum(),
            regions,
            format,
            document: Document::from_source(snapshot, caps)?,
        })
    }
}

pub fn open(path: &Path, progress: impl FnMut(u64, u64) -> bool) -> io::Result<Image> {
    open_with(path, ImportOptions::default(), progress)
}
pub fn open_with(
    path: &Path,
    options: ImportOptions,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Image> {
    if !path.metadata()?.is_file() {
        return Err(invalid(tr("Fichier ordinaire attendu")));
    }
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    parse_with(BufReader::new(file), size, options, progress)
}
pub fn parse(
    input: impl BufRead,
    size: u64,
    progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Image> {
    parse_with(input, size, ImportOptions::default(), progress)
}
pub fn parse_with(
    mut input: impl BufRead,
    size: u64,
    options: ImportOptions,
    mut progress: impl FnMut(u64, u64) -> bool,
) -> io::Result<Image> {
    let mut parser = Parser {
        options,
        ..Default::default()
    };
    let mut line = Vec::with_capacity(524);
    let mut done = 0;
    let mut number = 0;
    loop {
        if number % 1024 == 0 && !progress(done, size) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Import annulé"),
            ));
        }
        line.clear();
        // Maximum Intel HEX record is 521 ASCII bytes, plus CR/LF.
        let n = input.by_ref().take(524).read_until(b'\n', &mut line)?;
        if n == 0 {
            break;
        }
        number += 1;
        if n >= 524 {
            return Err(invalid(
                &say!("Ligne {number} trop longue" => "Line {number} is too long"),
            ));
        }
        done += n as u64;
        parser
            .line(&line)
            .map_err(|e| invalid(&say!("Ligne {number} — {e}" => "Line {number} — {e}")))?;
    }
    parser.finish()
}
