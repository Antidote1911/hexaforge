//! Shared field tree for binary models. All spans address the original document
//! and are half-open, even when the model is applied to a subrange.
mod controls;
pub use controls::{Change, Control};
mod formats;
pub mod language;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_core::{Document, Snapshot};
use hexaforge_editor::inspector::Kind;
use std::{io, ops::Range};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    #[default]
    Auto,
    Bmp,
    Wave,
    Zip,
    Source(language::Language),
}
impl Model {
    pub const OPTIONS: [Self; 4] = [Self::Auto, Self::Bmp, Self::Wave, Self::Zip];
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Automatique",
            Self::Bmp => "BMP",
            Self::Wave => "WAVE",
            Self::Zip => "ZIP",
            Self::Source(language) => language.name(),
        }
    }
    pub fn detect(bytes: &[u8]) -> io::Result<Self> {
        match bytes {
            [b'B', b'M', ..] => Ok(Self::Bmp),
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'A',
                b'V',
                b'E',
                ..,
            ] => Ok(Self::Wave),
            [b'P', b'K', 3, 4, ..] | [b'P', b'K', 5, 6, ..] => Ok(Self::Zip),
            _ => Err(invalid(tr("Aucune signature BMP, WAVE ou ZIP reconnue"))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    Expanded,
    Collapsed,
    Suppress,
}

#[derive(Default, Debug, Clone)]
pub struct Presentation {
    pub label: Option<String>,
    pub foreground: Option<[u8; 3]>,
    pub background: Option<[u8; 3]>,
    pub open: Option<Open>,
    pub writer: Option<std::sync::Arc<language::Writer>>,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub path: String,
    pub name: String,
    pub range: Range<u64>,
    pub type_name: String,
    pub value: String,
    pub kind: Option<Kind>,
    pub control: Option<Control>,
    pub presentation: Option<Box<Presentation>>,
    pub scattered: bool,
    /// Offset in the current data source or computed section, when this field is an address.
    pub pointer_target: Option<u64>,
    pub page: Option<Box<language::Page>>,
    pub read_only: bool,
    hidden: bool,
    pub integer: Option<i128>,
    pub big: bool,
    pub bit_range: Option<Range<u128>>,
    pub line: Option<usize>,
    pub color: [u8; 3],
    pub comment: String,
    pub diagnostic: Option<String>,
    pub children: Vec<Field>,
}
impl Field {
    fn new(
        name: impl Into<String>,
        range: Range<u64>,
        type_name: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            path: String::new(),
            name: name.into(),
            range,
            type_name: type_name.into(),
            value: value.into(),
            kind: None,
            control: None,
            presentation: None,
            scattered: false,
            pointer_target: None,
            page: None,
            read_only: false,
            hidden: false,
            integer: None,
            big: false,
            bit_range: None,
            line: None,
            color: [111, 191, 241],
            comment: String::new(),
            diagnostic: None,
            children: Vec::new(),
        }
    }
    pub fn bits(&self) -> Range<u128> {
        self.bit_range
            .clone()
            .unwrap_or_else(|| u128::from(self.range.start) * 8..u128::from(self.range.end) * 8)
    }
    pub fn writer(&self) -> Option<&std::sync::Arc<language::Writer>> {
        self.presentation
            .as_deref()
            .and_then(|p| p.writer.as_ref())
            .filter(|_| !self.read_only)
    }
    pub fn label(&self) -> &str {
        self.presentation
            .as_ref()
            .and_then(|p| p.label.as_deref())
            .unwrap_or(&self.name)
    }
    pub fn covers(&self, offset: u64) -> bool {
        self.range.contains(&offset)
            || self.scattered && self.children.iter().any(|f| f.covers(offset))
    }
    pub fn at(&self, offset: u64) -> Option<&Self> {
        if !self.covers(offset) {
            return None;
        }
        self.children
            .iter()
            .find_map(|f| f.at(offset))
            .or(Some(self))
    }
    /// Only walk the branch that can contain the qualified member.
    pub fn by_path<'a>(fields: &'a [Field], path: &str) -> Option<&'a Field> {
        for f in fields {
            if path == f.path {
                return Some(f);
            }
            if path
                .strip_prefix(&f.path)
                .is_some_and(|tail| tail.starts_with(['.', '[']))
            {
                return Self::by_path(&f.children, path);
            }
        }
        None
    }

    fn paths(&mut self, parent: &str) {
        self.path = if parent.is_empty() {
            self.name.clone()
        } else {
            format!("{parent}.{}", self.name)
        };
        for child in &mut self.children {
            child.paths(&self.path);
        }
    }
    fn group(name: impl Into<String>, range: Range<u64>) -> Self {
        let mut f = Self::new(name, range, "structure", "");
        f.color = [114, 211, 183];
        f
    }
    fn blob(&mut self, name: &str, span: Range<u64>) {
        if span.is_empty() {
            return;
        }
        let size = span.end - span.start;
        let mut f = Self::new(tr(name), span, tr("octets"), say!("{size} o" => "{size} B"));
        f.color = [222, 166, 110];
        self.children.push(f);
    }
}

#[derive(Debug)]
pub struct Report {
    pub variables: Box<language::Variables>,
    pub model: Model,
    pub revision: u64,
    pub root: Field,
}
impl Report {
    pub fn read(doc: &Document, requested: Model, range: Range<u64>) -> io::Result<Self> {
        if range.start >= range.end || range.end > doc.len() {
            return Err(invalid(tr("Plage du modèle invalide")));
        }
        let src = Reader {
            source: doc.snapshot(),
            base: range.start,
            end: range.end,
        };
        let signature = src.bytes(src.base, 12.min(src.len()))?;
        let model = if requested == Model::Auto {
            Model::detect(&signature)?
        } else {
            requested
        };
        let mut root = Field::group(model.label(), range);
        match model {
            Model::Bmp => formats::bmp(&src, &mut root)?,
            Model::Wave => formats::wave(&src, &mut root)?,
            Model::Zip => formats::zip(&src, &mut root)?,
            Model::Auto => unreachable!(),
            Model::Source(_) => {
                return Err(invalid(tr(
                    "Relancez le modèle pour actualiser les résultats",
                )));
            }
        }
        root.paths("");
        Ok(Self {
            variables: Default::default(),
            model,
            root,
            revision: doc.revision(),
        })
    }
}
fn invalid(reason: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

struct Reader<'a> {
    source: &'a Snapshot,
    base: u64,
    end: u64,
}
impl Reader<'_> {
    fn len(&self) -> u64 {
        self.end - self.base
    }
    fn checked_end(&self, pos: u64, n: u64) -> io::Result<u64> {
        pos.checked_add(n)
            .filter(|&end| pos >= self.base && end <= self.end)
            .ok_or_else(|| invalid(&say!("Champ tronqué à 0x{pos:X} ({n} octets attendus)" => "Truncated field at 0x{pos:X} ({n} bytes expected)")))
    }
    fn bytes(&self, pos: u64, n: u64) -> io::Result<Vec<u8>> {
        self.source.slice(pos..self.checked_end(pos, n)?)
    }
    fn header(
        &self,
        name: impl Into<String>,
        start: u64,
        fields: &[(&str, Ty, &str)],
    ) -> io::Result<Field> {
        let width = fields.iter().map(|(_, ty, _)| ty.width() as u64).sum();
        let data = self.bytes(start, width)?;
        let mut parent = Field::group(tr(&name.into()), start..start + width);
        let mut at = 0;
        for &(name, ty, comment) in fields {
            let (name, comment) = (tr(name), tr(comment));
            let end = at + ty.width();
            let bytes = &data[at..end];
            let kind = ty.kind();
            let value = if let Some(kind) = kind {
                kind.decode(bytes, false)
                    .ok_or_else(|| invalid(tr("Valeur non décodable")))?
            } else {
                String::from_utf8_lossy(bytes).into_owned()
            };
            let mut field = Field::new(
                name,
                start + at as u64..start + end as u64,
                ty.name(),
                value,
            );
            field.comment = comment.into();
            field.kind = kind;
            field.integer = match kind {
                Some(Kind::Uint(_) | Kind::Int(_)) => field.value.parse().ok(),
                Some(Kind::Hex) => field
                    .value
                    .strip_prefix("0x")
                    .and_then(|hex| i128::from_str_radix(hex, 16).ok()),
                _ => None,
            };
            parent.children.push(field);
            at = end;
        }
        Ok(parent)
    }
}

#[derive(Clone, Copy)]
enum Ty {
    U16,
    U32,
    I32,
    Code(usize),
    Hex32,
}
impl Ty {
    fn width(self) -> usize {
        match self {
            Self::U16 => 2,
            Self::Code(n) => n,
            _ => 4,
        }
    }
    fn kind(self) -> Option<Kind> {
        match self {
            Self::Code(_) => None,
            Self::Hex32 => Some(Kind::Hex),
            Self::I32 => Some(Kind::Int(4)),
            _ => Some(Kind::Uint(self.width())),
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::I32 => "i32",
            Self::Hex32 => "hex32",
            Self::Code(_) => "ASCII",
        }
    }
}
