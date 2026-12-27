use crate::{Tab, addressing::Base, interface::tr};
use chrono::{DateTime, Local};
use hexaforge_core::Snapshot;
use std::{fmt::Write, io, ops::Range};

const PT_MM: f32 = 72. / 25.4;

#[derive(Clone)]
pub(super) struct Source {
    pub data: Snapshot,
    pub selection: Option<Range<u64>>,
    pub base: Base,
    pub name: String,
    path: String,
    time: DateTime<Local>,
}

impl Source {
    pub fn capture(tab: &Tab) -> Self {
        Self {
            data: tab.doc.snapshot().clone(),
            selection: tab.cursor.selection(tab.doc.len()),
            base: tab.base,
            name: tab.title(),
            path: tab
                .source_path()
                .map_or_else(|| tab.title(), |p| p.display().to_string()),
            time: Local::now(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub(super) enum Paper {
    #[default]
    A4,
    A3,
    Letter,
    Legal,
}
impl Paper {
    pub fn label(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::Letter => "Letter",
            Self::Legal => "Legal",
        }
    }
    fn points(self, landscape: bool) -> (f32, f32) {
        let (w, h) = match self {
            Self::A4 => (210. * PT_MM, 297. * PT_MM),
            Self::A3 => (297. * PT_MM, 420. * PT_MM),
            Self::Letter => (612., 792.),
            Self::Legal => (612., 1008.),
        };
        if landscape { (h, w) } else { (w, h) }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct Settings {
    pub selection: bool,
    pub paper: Paper,
    pub landscape: bool,
    pub margins: [f32; 4], // left, right, top, bottom in millimetres
    pub columns: u8,
    pub size: u8,
    pub bold: bool,
    pub italic: bool,
    pub header: String,
    pub footer: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            selection: false,
            paper: Paper::A4,
            landscape: false,
            margins: [15.; 4],
            columns: 16,
            size: 9,
            bold: false,
            italic: false,
            header: "{file}    ·    {address}".into(),
            footer: "{date}  {time}    ·    Page {page} / {pages}".into(),
        }
    }
}

#[derive(Clone)]
pub(super) struct Layout {
    pub width: f32,
    pub height: f32,
    pub left: f32,
    pub top: f32,
    pub step: f32,
    pub bottom: f32,
    pub rows: u64,
    pub pages: u64,
    pub per_page: u64,
    pub range: Range<u64>,
    digits: usize,
    capacity: usize,
}

impl Settings {
    pub fn font(&self) -> &'static str {
        match (self.bold, self.italic) {
            (false, false) => "Courier",
            (true, false) => "Courier-Bold",
            (false, true) => "Courier-Oblique",
            (true, true) => "Courier-BoldOblique",
        }
    }
    pub fn layout(&self, source: &Source) -> io::Result<Layout> {
        let range = if self.selection {
            source
                .selection
                .clone()
                .ok_or_else(|| io::Error::other(tr("Aucune sélection à imprimer.")))?
        } else {
            0..source.data.len()
        };
        if range.is_empty() || range.end > source.data.len() {
            return Err(io::Error::other(tr("Aucun octet à imprimer.")));
        }
        if !(1..=64).contains(&self.columns)
            || !(5..=24).contains(&self.size)
            || self.margins.iter().any(|v| !v.is_finite() || *v < 0.)
        {
            return Err(io::Error::other(tr("Mise en page invalide.")));
        }
        let (width, height) = self.paper.points(self.landscape);
        let [left, right, top, bottom] = self.margins.map(|x| x * PT_MM);
        let digits = if source.base.max(range.end - 1) <= u64::from(u32::MAX) {
            8
        } else {
            16
        };
        let size = f32::from(self.size);
        let step = size * 1.35;
        let capacity = ((width - left - right) / (size * 0.6)).floor() as usize;
        let line = digits + 5 + 4 * usize::from(self.columns);
        if capacity < line {
            return Err(io::Error::other(tr(
                "Ligne trop large. Réduisez la police, les marges ou les octets par ligne.",
            )));
        }
        let reserved =
            2 * (u64::from(!self.header.is_empty()) + u64::from(!self.footer.is_empty()));
        let rows = (((height - top - bottom) / step).floor() as u64).saturating_sub(reserved);
        if rows == 0 {
            return Err(io::Error::other(tr(
                "Les marges ne laissent aucune ligne disponible.",
            )));
        }
        let per_page = rows * u64::from(self.columns);
        Ok(Layout {
            width,
            height,
            left,
            top,
            step,
            bottom,
            rows,
            per_page,
            range: range.clone(),
            digits,
            capacity,
            pages: (range.end - range.start).div_ceil(per_page),
        })
    }
}

/// All positions are in PostScript points from the top left of the sheet.
pub(super) struct Page {
    pub lines: Vec<(f32, String)>,
    pub range: Range<u64>,
}

fn fit(text: &str, capacity: usize) -> String {
    // Match the PDF's WinAnsi repertoire, also neutralizing control characters.
    let safe: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let (encoded, _, _) = encoding_rs::WINDOWS_1252.encode(&safe);
    let normalized = encoding_rs::WINDOWS_1252.decode(&encoded).0;
    let n = normalized.chars().count();
    if n <= capacity {
        return normalized.into_owned();
    }
    let left = (capacity - 3) / 2;
    let tail = capacity - 3 - left;
    format!(
        "{}...{}",
        normalized.chars().take(left).collect::<String>(),
        normalized.chars().skip(n - tail).collect::<String>()
    )
}

fn expand(
    template: &str,
    source: &Source,
    address: u64,
    page: u64,
    pages: u64,
    capacity: usize,
) -> String {
    let mut result = String::new();
    let mut tail = template;
    // Substituted file names are always literal, even if they contain braces.
    while let Some((before, rest)) = tail.split_once('{') {
        result.push_str(before);
        if let Some(after) = rest.strip_prefix('{') {
            result.push('{');
            tail = after;
            continue;
        }
        let Some((field, after)) = rest.split_once('}') else {
            result.push('{');
            tail = rest;
            break;
        };
        match field {
            "file" => result.push_str(&source.name),
            "path" => result.push_str(&source.path),
            "page" => write!(&mut result, "{page}").unwrap(),
            "pages" => write!(&mut result, "{pages}").unwrap(),
            "date" => write!(&mut result, "{}", source.time.format("%Y-%m-%d")).unwrap(),
            "time" => write!(&mut result, "{}", source.time.format("%H:%M:%S")).unwrap(),
            "address" => write!(&mut result, "0x{address:X}").unwrap(),
            _ => write!(&mut result, "{{{field}}}").unwrap(),
        }
        tail = after;
    }
    result.push_str(tail);
    fit(&result, capacity)
}

impl Layout {
    pub fn page(&self, source: &Source, settings: &Settings, number: u64) -> io::Result<Page> {
        if !(1..=self.pages).contains(&number) {
            return Err(io::Error::other(tr("Numéro de page hors limites.")));
        }
        let start = self.range.start + (number - 1) * self.per_page;
        let range = start..start.saturating_add(self.per_page).min(self.range.end);
        let bytes = source.data.window(range.clone())?;
        let mut lines = Vec::new();
        let size = f32::from(settings.size);
        let mut y = self.top + size;
        let label = |s: &str| {
            expand(
                s,
                source,
                source.base.display(start),
                number,
                self.pages,
                self.capacity,
            )
        };
        if !settings.header.is_empty() {
            lines.push((y, label(&settings.header)));
            y += 2. * self.step;
        }
        let columns = usize::from(settings.columns);
        for (i, chunk) in bytes.chunks(columns).enumerate() {
            let at = source.base.display(start + (i * columns) as u64);
            let mut line = format!("{at:0width$X}  ", width = self.digits);
            for b in chunk {
                match b {
                    Some(b) => write!(&mut line, "{b:02X} ").unwrap(),
                    None => line.push_str("?? "),
                }
            }
            line.push_str(&"   ".repeat(columns - chunk.len()));
            line.push_str(" |");
            for b in chunk {
                line.push(match b {
                    Some(b @ 32..=126) => char::from(*b),
                    Some(_) => '.',
                    None => '?',
                });
            }
            line.push('|');
            lines.push((y, line));
            y += self.step;
        }
        if !settings.footer.is_empty() {
            lines.push((
                self.height - self.bottom - self.step + size,
                label(&settings.footer),
            ));
        }
        Ok(Page { lines, range })
    }
}
