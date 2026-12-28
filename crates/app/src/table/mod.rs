#[cfg(test)]
mod tests;
mod ui;

use crate::interface::tr;
use crate::theme::*;
use eframe::egui::Color32;
use std::{cmp::Ordering, io, ops::Range, path::Path};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Decimal,
    Hex,
    Byte,
    Address,
    Octal,
    Binary,
    Percent,
    Precise,
}
impl Format {
    fn formats(self) -> &'static [Self] {
        use Format::*;
        match self {
            Text => &[Text],
            Percent | Precise => &[Percent, Precise],
            Byte => &[Decimal, Hex, Byte, Address, Octal, Binary],
            _ => &[Decimal, Hex, Address, Octal, Binary],
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Text => "Texte",
            Self::Decimal => "Décimal",
            Self::Hex => "Hexadécimal",
            Self::Byte => tr("Hex. sur 2 chiffres"),
            Self::Address => "Adresse",
            Self::Octal => "Octal",
            Self::Binary => "Binaire",
            Self::Percent => tr("2 décimales"),
            Self::Precise => tr("5 décimales"),
        }
    }
}
pub struct Column {
    name: &'static str,
    width: f32,
    format: Format,
}
impl Column {
    pub const fn new(name: &'static str, width: f32, format: Format) -> Self {
        Self {
            name,
            width,
            format,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Value<'a> {
    Text(&'a str),
    Char(char),
    Integer(u64),
    Percent(f64),
}
impl Value<'_> {
    fn compare(self, other: Self) -> Ordering {
        match (self, other) {
            (Self::Integer(a), Self::Integer(b)) => a.cmp(&b),
            (Self::Percent(a), Self::Percent(b)) => a.total_cmp(&b),
            (Self::Text(a), Self::Text(b)) => a.cmp(b),
            (Self::Char(a), Self::Char(b)) => a.cmp(&b),
            _ => Ordering::Equal,
        }
    }
    fn display(self, format: Format) -> String {
        match self {
            Self::Text(s) => s.to_owned(),
            Self::Char(c) => c.to_string(),
            Self::Percent(v) => {
                if format == Format::Precise {
                    format!("{v:.5} %")
                } else {
                    format!("{v:.2} %")
                }
            }
            Self::Integer(n) => match format {
                Format::Hex => format!("0x{n:X}"),
                Format::Address => format!("0x{n:08X}"),
                Format::Byte => format!("{n:02X}"),
                Format::Binary => format!("0b{n:b}"),
                Format::Octal => format!("0o{n:o}"),
                _ => n.to_string(),
            },
        }
    }
}
pub trait Data {
    fn columns(&self) -> &'static [Column];
    fn len(&self) -> usize;
    fn get(&self, row: usize, column: usize) -> Value<'_>;
    fn tint(&self, _row: usize, column: usize) -> Color32 {
        if column == 0 {
            colors().accent
        } else {
            colors().text
        }
    }
}
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Mode {
    #[default]
    Rows,
    Cells,
}
#[derive(Clone, Copy)]
enum CopyPart {
    Selected,
    Cell,
    Row,
    Column,
    All,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Point {
    row: usize,
    column: usize,
}
#[derive(Clone, Copy)]
struct Style {
    format: Format,
    width: f32,
    visible: bool,
}
#[derive(Default)]
pub struct Table {
    order: Vec<usize>,
    styles: Vec<Style>,
    sorted: Vec<usize>,
    ranks: Vec<usize>,
    sort: Option<(usize, bool)>,
    mode: Mode,
    current: Option<Point>,
    anchor: Option<Point>,
    scroll: bool,
    message: String,
}
impl Table {
    pub fn invalidate(&mut self) {
        self.sorted.clear();
        self.ranks.clear();
        self.current = None;
        self.anchor = None;
        self.scroll = true;
        self.message.clear();
    }
    pub fn set_sort(&mut self, column: usize, descending: bool) {
        if self.sort != Some((column, descending)) {
            self.sort = Some((column, descending));
            self.sorted.clear();
            self.anchor = None;
            self.scroll = true;
        }
    }
    pub fn sort(&self) -> Option<(usize, bool)> {
        self.sort
    }
    pub fn selected(&self) -> Option<usize> {
        self.current.map(|p| p.row)
    }
    pub fn reveal(&mut self, row: usize) {
        self.current = Some(Point {
            row,
            column: self.current.map_or(0, |p| p.column),
        });
        self.anchor = None;
        self.scroll = true;
    }
    fn visible(&self) -> Vec<usize> {
        self.order
            .iter()
            .copied()
            .filter(|&i| self.styles[i].visible)
            .collect()
    }
    fn setup(&mut self, data: &impl Data) {
        let cols = data.columns();
        if self.styles.len() != cols.len() {
            self.styles = cols
                .iter()
                .map(|col| Style {
                    format: col.format,
                    width: col.width,
                    visible: true,
                })
                .collect();
            self.order = (0..cols.len()).collect();
        }
        if self.sorted.len() != data.len() {
            self.sorted = (0..data.len()).collect();
            if let Some((col, desc)) = self.sort {
                self.sorted.sort_by(|&a, &b| {
                    let order = data.get(a, col).compare(data.get(b, col));
                    if desc { order.reverse() } else { order }
                });
            }
            self.ranks.resize(data.len(), 0);
            for (rank, &row) in self.sorted.iter().enumerate() {
                self.ranks[row] = rank;
            }
        }
        let first = self
            .order
            .iter()
            .copied()
            .find(|&i| self.styles[i].visible)
            .unwrap_or_default();
        for pos in [&mut self.current, &mut self.anchor] {
            if let Some(p) = pos {
                if p.row >= data.len() {
                    *pos = None;
                } else if !self.styles[p.column].visible {
                    p.column = first;
                }
            }
        }
    }
    fn locate(&self, p: Point, cols: &[usize]) -> Option<Point> {
        Some(Point {
            row: *self.ranks.get(p.row)?,
            column: cols.iter().position(|&i| p.column == i)?,
        })
    }
    fn region(&self, which: CopyPart, cols: &[usize]) -> Option<(Range<usize>, Range<usize>)> {
        let rows = 0..self.sorted.len();
        let columns = 0..cols.len();
        if matches!(which, CopyPart::All) {
            return Some((rows, columns));
        }
        let p = self.locate(self.current?, cols)?;
        let q = self.anchor.and_then(|a| self.locate(a, cols)).unwrap_or(p);
        let row = p.row..p.row + 1;
        let col = p.column..p.column + 1;
        Some(match which {
            CopyPart::Cell => (row, col),
            CopyPart::Row => (row, columns),
            CopyPart::Column => (rows, col),
            CopyPart::Selected => (
                p.row.min(q.row)..p.row.max(q.row) + 1,
                if self.mode == Mode::Rows {
                    columns
                } else {
                    p.column.min(q.column)..p.column.max(q.column) + 1
                },
            ),
            CopyPart::All => unreachable!(),
        })
    }
    fn encode(&self, data: &impl Data, part: CopyPart, csv: bool) -> io::Result<Vec<u8>> {
        let visible = self.visible();
        let (rows, columns) = self
            .region(part, &visible)
            .ok_or_else(|| io::Error::other(tr("Choisissez une cellule")))?;
        let columns = &visible[columns];
        let mut out = csv::WriterBuilder::new()
            .terminator(csv::Terminator::CRLF)
            .from_writer(Vec::new());
        let mut text = Vec::new();
        if csv {
            out.write_record(columns.iter().map(|&i| tr(data.columns()[i].name)))?;
        }
        for (i, rank) in rows.enumerate() {
            let row = self.sorted[rank];
            let line = columns
                .iter()
                .map(|&col| data.get(row, col).display(self.styles[col].format));
            if csv {
                out.write_record(line)?;
            } else {
                if i != 0 {
                    text.push(b'\n');
                }
                for (j, cell) in line.enumerate() {
                    if j != 0 {
                        text.push(b'\t');
                    }
                    text.extend_from_slice(cell.as_bytes());
                }
            }
            if out.get_ref().len().max(text.len()) > 64 << 20 {
                return Err(io::Error::other(tr("Tableau supérieur à 64 Mio")));
            }
        }
        if csv {
            text = out.into_inner().map_err(|e| e.into_error())?;
            if text.len() > 64 << 20 {
                return Err(io::Error::other(tr("Tableau supérieur à 64 Mio")));
            }
        }
        Ok(text)
    }
    fn export(&self, data: &impl Data, path: &Path) -> io::Result<()> {
        use std::io::Write;
        let bytes = self.encode(data, CopyPart::All, true)?;
        let mut file =
            tempfile::NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        file.persist_noclobber(path).map_err(|e| {
            if e.error.kind() == io::ErrorKind::AlreadyExists {
                io::Error::other(tr("Choisissez un nouveau nom de fichier"))
            } else {
                e.error
            }
        })?;
        Ok(())
    }
}
