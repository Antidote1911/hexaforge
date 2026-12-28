use super::invalid;
use crate::Snapshot;
use crate::language::tr;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Write},
    ops::Range,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Variant {
    Intel8,
    Intel16,
    #[default]
    Intel32,
    S19,
    S28,
    S37,
}
impl Variant {
    pub const ALL: [Self; 6] = [
        Self::Intel8,
        Self::Intel16,
        Self::Intel32,
        Self::S19,
        Self::S28,
        Self::S37,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Intel8 => tr("Intel HEX 8 · 16 bits"),
            Self::Intel16 => tr("Intel HEX 16 · 20 bits segmentés"),
            Self::Intel32 => tr("Intel HEX 32 · 32 bits linéaires"),
            Self::S19 => tr("Motorola S19 · 16 bits"),
            Self::S28 => tr("Motorola S28 · 24 bits"),
            Self::S37 => tr("Motorola S37 · 32 bits"),
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::S19 => "s19",
            Self::S28 => "s28",
            Self::S37 => "s37",
            _ => "hex",
        }
    }
    fn bits(self) -> u32 {
        match self {
            Self::Intel8 | Self::S19 => 16,
            Self::Intel16 => 20,
            Self::S28 => 24,
            _ => 32,
        }
    }
    fn motorola(self) -> Option<u8> {
        match self {
            Self::S19 => Some(1),
            Self::S28 => Some(2),
            Self::S37 => Some(3),
            _ => None,
        }
    }
    pub fn max_width(self) -> u8 {
        self.motorola().map_or(255, |kind| 253 - kind)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportOptions {
    pub variant: Variant,
    pub words: bool,
    pub width: u8,
    pub fill: Option<u8>,
    pub crlf: bool,
}
impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            variant: Variant::Intel32,
            words: false,
            width: 16,
            fill: None,
            crlf: true,
        }
    }
}

/// Byte addresses are used throughout the editor. Word addressing only changes
/// the record address fields. Counts and checksums still describe bytes.
pub struct Export {
    source: Snapshot,
    regions: Vec<Range<u64>>,
    options: ExportOptions,
    first: u64,
    size: u64,
}
impl Export {
    pub fn new(source: Snapshot, first: u64, options: ExportOptions) -> io::Result<Self> {
        if options.width == 0 || options.width > options.variant.max_width() {
            return Err(invalid(tr("Largeur de ligne invalide pour cette variante")));
        }
        let regions = source.mapped_ranges(0..source.len())?;
        let start = regions
            .first()
            .ok_or_else(|| invalid(tr("Aucune donnée à exporter")))?
            .start;
        let span = regions.last().unwrap().end - start;
        let unit = if options.words { 2 } else { 1 };
        if first
            .checked_add(span)
            .is_none_or(|n| n > (unit << options.variant.bits()))
        {
            return Err(invalid(tr("Adresse trop grande pour la variante choisie")));
        }
        if options.words
            && (!options.width.is_multiple_of(2)
                || !first.is_multiple_of(2)
                || (options.fill.is_none()
                    && regions.iter().any(|r| !(r.start - start).is_multiple_of(2))))
        {
            return Err(invalid(tr(
                "En mode mots, chaque adresse de début et la largeur doivent être paires",
            )));
        }
        let size = if options.fill.is_some() {
            span
        } else {
            regions.iter().map(|r| r.end - r.start).sum()
        };
        Ok(Self {
            source,
            regions,
            options,
            first,
            size,
        })
    }
    pub fn size(&self) -> u64 {
        self.size
    }
    pub fn region_count(&self) -> usize {
        self.regions.len()
    }
    pub fn preview(&self, rows: u64) -> io::Result<String> {
        let mut bytes = Vec::new();
        if !self.emit(&mut bytes, &mut |_, _| true, rows)? {
            bytes.extend_from_slice("…".as_bytes());
        }
        String::from_utf8(bytes).map_err(io::Error::other)
    }
    pub fn write(
        &self,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        self.source.check_sources()?;
        self.emit(out, progress, u64::MAX)?;
        self.source.check_sources()
    }
    fn emit(
        &self,
        out: &mut dyn Write,
        progress: &mut dyn FnMut(u64, u64) -> bool,
        rows: u64,
    ) -> io::Result<bool> {
        let options = self.options;
        let mut writer = Writer {
            out,
            line: Vec::with_capacity(524),
            crlf: options.crlf,
        };
        let variant = options.variant;
        let motorola = variant.motorola();
        let unit = if options.words { 2 } else { 1 };
        let mut bank = None;
        let mut buffer = [0; 255];
        let mut count = 0u64;
        let mut done = 0;
        let origin = self.regions[0].start;
        let mut pos = origin;
        let mut index = 0;
        if motorola.is_some() {
            writer.motorola(0, 0, &[])?;
        }
        while index < self.regions.len() {
            if count == rows {
                return Ok(false);
            }
            if count.is_multiple_of(1024) && !progress(done, self.size) {
                return Err(io::Error::new(
                    io::ErrorKind::Interrupted,
                    tr("Export annulé"),
                ));
            }
            let region = &self.regions[index];
            if options.fill.is_none() {
                pos = pos.max(region.start);
            }
            let addr = (self.first + (pos - origin)) / unit;
            let mut n = u64::from(options.width);
            if motorola.is_none() {
                let high = addr >> 16;
                if bank != Some(high) && variant != Variant::Intel8 {
                    let (kind, value) = if variant == Variant::Intel16 {
                        (2, high << 12)
                    } else {
                        (4, high)
                    };
                    writer.intel(kind, 0, &(value as u16).to_be_bytes())?;
                    bank = Some(high);
                }
                n = n.min((0x10000 - (addr & 0xffff)) * unit);
            }
            let end = if options.fill.is_some() {
                self.regions.last().unwrap().end
            } else {
                region.end
            };
            let row_end = pos + n.min(end - pos);
            let mut used = 0;
            while pos < row_end {
                let r = &self.regions[index];
                let hole = pos < r.start;
                let next = row_end.min(if hole { r.start } else { r.end });
                let after = used + (next - pos) as usize;
                if hole {
                    buffer[used..after].fill(options.fill.unwrap());
                } else {
                    self.source.read(pos, &mut buffer[used..after])?;
                }
                pos = next;
                used = after;
                if pos == r.end {
                    index += 1;
                }
            }
            if let Some(kind) = motorola {
                writer.motorola(kind, addr as u32, &buffer[..used])?;
            } else {
                writer.intel(0, addr as u16, &buffer[..used])?;
            }
            count += 1;
            done += used as u64;
        }
        if let Some(kind) = motorola {
            if count <= 0xffff {
                writer.motorola(5, count as u32, &[])?;
            } else if count <= 0xffffff {
                writer.motorola(6, count as u32, &[])?;
            }
            writer.motorola(10 - kind, 0, &[])?;
        } else {
            writer.intel(1, 0, &[])?;
        }
        if !progress(done, self.size) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Export annulé"),
            ));
        }
        Ok(true)
    }
}

struct Writer<'a> {
    out: &'a mut dyn Write,
    line: Vec<u8>,
    crlf: bool,
}
impl Writer<'_> {
    fn intel(&mut self, kind: u8, address: u16, data: &[u8]) -> io::Result<()> {
        self.line.clear();
        self.line.push(b':');
        let [hi, lo] = address.to_be_bytes();
        self.finish(&[data.len() as u8, hi, lo, kind], data, 0)
    }
    fn motorola(&mut self, kind: u8, address: u32, data: &[u8]) -> io::Result<()> {
        self.line.clear();
        self.line.extend([b'S', b'0' + kind]);
        let width = match kind {
            0 | 1 | 5 | 9 => 2,
            2 | 6 | 8 => 3,
            _ => 4,
        };
        let mut header = [0; 5];
        header[0] = (width + 1 + data.len()) as u8;
        header[1..=width].copy_from_slice(&address.to_be_bytes()[4 - width..]);
        self.finish(&header[..=width], data, 255)
    }
    fn finish(&mut self, header: &[u8], data: &[u8], mut sum: u8) -> io::Result<()> {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        let mut encode = |v: u8| {
            self.line
                .extend([HEX[(v >> 4) as usize], HEX[(v & 15) as usize]])
        };
        for &v in header.iter().chain(data) {
            encode(v);
            sum = sum.wrapping_sub(v);
        }
        encode(sum);
        if self.crlf {
            self.line.push(b'\r');
        }
        self.line.push(b'\n');
        self.out.write_all(&self.line)
    }
}
