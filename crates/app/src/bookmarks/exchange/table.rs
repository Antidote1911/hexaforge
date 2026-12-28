use super::*;
use crate::interface::say;
use crate::interface::tr;
use csv::{ReaderBuilder, StringRecord, Terminator, WriterBuilder};

const TYPES: &[(&str, &str, u64)] = &[
    ("uchar", "UInt8", 1),
    ("char", "Int8", 1),
    ("ushort", "UInt16", 2),
    ("short", "Int16", 2),
    ("uint", "UInt32", 4),
    ("int", "Int32", 4),
    ("uint64", "UInt64", 8),
    ("int64", "Int64", 8),
    ("float", "Float32", 4),
    ("double", "Float64", 8),
];

fn parse_number(s: &str) -> io::Result<u64> {
    let s = s.trim();
    if let Some(hex) = s.strip_suffix(['h', 'H']) {
        return u64::from_str_radix(hex, 16)
            .map_err(|_| io::Error::other(tr("Nombre hexadécimal incorrect")));
    }
    hexaforge_editor::number(s)
}
fn color(s: &str) -> io::Result<Option<[u8; 3]>> {
    if s.trim().is_empty() {
        return Ok(None);
    }
    let n = parse_number(s)?;
    if n > 0xFFFFFF {
        return Err(io::Error::other(tr("Couleur invalide")));
    }
    let [r, g, b, _] = (n as u32).to_le_bytes();
    Ok(Some([r, g, b]))
}
fn rgb([r, g, b]: [u8; 3], auto: bool) -> String {
    if auto {
        String::new()
    } else {
        format!("0x{b:02X}{g:02X}{r:02X}")
    }
}
fn name_count(name: &str) -> (&str, Option<u64>) {
    if let Some((prefix, n)) = name.strip_suffix(']').and_then(|s| s.rsplit_once('['))
        && let Ok(count) = n.parse::<u64>()
        && count > 0
    {
        return (prefix, Some(count));
    }
    (name, None)
}

struct Columns {
    name: usize,
    start: usize,
    size: usize,
    kind: Option<usize>,
    colors: Option<usize>,
}
impl Columns {
    fn new(headers: &StringRecord) -> io::Result<Self> {
        let find = |s: &str| {
            headers
                .iter()
                .position(|v| v.trim().eq_ignore_ascii_case(s))
        };
        let required = |s: &str| {
            find(s).ok_or_else(|| {
                io::Error::other(say!("Colonne CSV manquante — {s}" => "Missing CSV column — {s}"))
            })
        };
        Ok(Self {
            name: required("Name")?,
            start: required("Start")?,
            size: required("Size")?,
            kind: find("Type"),
            colors: find("Color"),
        })
    }
    fn parse(&self, row: &StringRecord, len: u64, big: bool) -> io::Result<Mark> {
        let start = parse_number(&row[self.start])?;
        let n = parse_number(&row[self.size])?;
        let span = span(start, n, len)?;
        let ty = self.kind.map_or("", |i| row[i].trim());
        let kind = TYPES
            .iter()
            .find(|(csv, label, _)| csv.eq_ignore_ascii_case(ty) || label.eq_ignore_ascii_case(ty));
        let (name, array) = name_count(&row[self.name]);
        let (name, array) = if let Some((_, _, width)) = kind {
            if !n.is_multiple_of(*width) {
                return Err(io::Error::other(
                    say!("Taille incompatible avec {ty}" => "Size incompatible with {ty}"),
                ));
            }
            if array.is_some_and(|count| count != n / width) {
                (&row[self.name], None)
            } else {
                (name, array)
            }
        } else {
            (name, array)
        };
        let mut fg = None;
        let mut bg = None;
        if let Some(c) = self.colors
            && !row[c].trim().is_empty()
        {
            let lower = row[c].trim().to_ascii_lowercase();
            let (f, b) = lower
                .strip_prefix("fg:")
                .and_then(|s| s.split_once("bg:"))
                .ok_or_else(|| io::Error::other(tr("Couleurs Fg/Bg attendues")))?;
            fg = color(f)?;
            bg = color(b)?;
        }
        Ok(Mark {
            name: name.into(),
            span,
            note: String::new(),
            bg: bg.unwrap_or([39, 86, 109]),
            fg: fg.unwrap_or([235, 247, 255]),
            type_name: kind.map_or(ty, |(_, label, _)| *label).into(),
            big,
            follow: false,
            hidden: fg.is_none() && bg.is_none(),
            locked: false,
            quick: false,
            attributes: Attributes {
                auto_bg: bg.is_none(),
                auto_fg: fg.is_none(),
                array,
                ..Default::default()
            },
        })
    }
}
pub(super) fn read(data: &[u8], len: u64, big: bool, base: Base) -> io::Result<Vec<Mark>> {
    let mut reader = ReaderBuilder::new().from_reader(data);
    let headers = reader.headers()?;
    let find = |s: &str| {
        headers
            .iter()
            .position(|v| v.trim().eq_ignore_ascii_case(s))
    };
    let native = if let (Some(a), Some(n)) = (find("Adresse"), find("Octets")) {
        Some((a, n, find("Aperçu"), base.0))
    } else if let (Some(a), Some(n)) = (find("offset"), find("length")) {
        Some((a, n, None, 0))
    } else {
        None
    };
    let columns = if native.is_none() {
        Some(Columns::new(headers)?)
    } else {
        None
    };
    let mut marks = Vec::new();
    for row in reader.records() {
        let row = row?;
        if marks.len() >= MAX_MARKS {
            return Err(io::Error::other(tr("Plus de 50 000 signets")));
        }
        let line = row.position().map_or(0, |p| p.line());
        let parse = || -> io::Result<Mark> {
            if let Some((addr, size, name, base)) = native {
                let start = parse_number(&row[addr])?.wrapping_sub(base);
                let mut m = Mark {
                    name: name
                        .map(|i| row[i].trim())
                        .filter(|s| !s.is_empty())
                        .map_or_else(
                            || say!("Occurrence à 0x{start:X}" => "Occurrence at 0x{start:X}"),
                            str::to_owned,
                        ),
                    span: span(start, parse_number(&row[size])?, len)?,
                    note: String::new(),
                    bg: [39, 86, 109],
                    fg: [235, 247, 255],
                    type_name: String::new(),
                    big,
                    follow: false,
                    hidden: false,
                    locked: false,
                    quick: false,
                    attributes: Default::default(),
                };
                m.name = m.name.replace(['\r', '\n', '\t'], " ");
                return Ok(m);
            }
            columns.as_ref().unwrap().parse(&row, len, big)
        };
        marks.push(parse().map_err(|err| {
            io::Error::other(say!("Ligne CSV {line} — {err}" => "CSV line {line} — {err}"))
        })?);
    }
    Ok(marks)
}
pub(super) fn write(
    out: &mut dyn Write,
    marks: &[Mark],
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    let mut writer = WriterBuilder::new()
        .terminator(Terminator::CRLF)
        .from_writer(out);
    writer.write_record(["Name", "Value", "Start", "Size", "Type", "Color"])?;
    for (i, m) in marks.iter().enumerate() {
        checkpoint(i, marks.len(), progress)?;
        let n = m.span.end - m.span.start;
        let (ty, count) = if let Some(&(ty, _, width)) = TYPES
            .iter()
            .find(|(_, label, width)| m.type_name == *label && n.is_multiple_of(*width))
        {
            (ty, n / width)
        } else if m.type_name.is_empty() {
            ("uchar", n)
        } else {
            (m.type_name.as_str(), m.attributes.array.unwrap_or(1))
        };
        let name = if count > 1 || m.attributes.array == Some(1) {
            format!("{}[{count}]", m.name)
        } else {
            m.name.clone()
        };
        let fg = rgb(m.fg, m.attributes.auto_fg);
        let bg = rgb(m.bg, m.attributes.auto_bg);
        writer.write_record([
            &name,
            "",
            &format!("{:X}h", m.span.start),
            &format!("{n:X}h"),
            ty,
            &format!("Fg:{fg} Bg:{bg}"),
        ])?;
    }
    writer.flush()
}
