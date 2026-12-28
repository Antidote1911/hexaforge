mod hexbm;
mod table;

use super::{Book, Mark};
use crate::interface::say;
use crate::interface::tr;
use crate::{App, addressing::Base};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, Read, Write},
    ops::Range,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;
pub(super) const MAX_MARKS: usize = 50_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Attributes {
    pub id: Option<u64>,
    pub alpha: Option<u8>,
    pub auto_bg: bool,
    pub auto_fg: bool,
    pub array: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Format {
    ImHex,
    Csv,
}
impl Format {
    pub const ALL: [Self; 2] = [Self::ImHex, Self::Csv];
    pub fn title(self) -> &'static str {
        match self {
            Self::ImHex => tr("Exporter les signets ImHex (.hexbm)…"),
            Self::Csv => tr("Exporter les signets 010 Editor (.csv)…"),
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::ImHex => tr(
                "Conserve les notes, les couleurs, la visibilité, les verrous et la base d’adresse.",
            ),
            Self::Csv => tr(
                "Offsets physiques, noms, types et couleurs. Les valeurs sont recalculées à l’ouverture. Aucun commentaire ni verrou.",
            ),
        }
    }
    fn write(
        self,
        out: &mut dyn Write,
        marks: &[Mark],
        base: Base,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<()> {
        match self {
            Self::ImHex => hexbm::write(out, marks, base, progress),
            Self::Csv => table::write(out, marks, progress),
        }
    }
}

fn span(start: u64, size: u64, len: u64) -> io::Result<Range<u64>> {
    start
        .checked_add(size)
        .filter(|&end| size > 0 && end <= len)
        .map(|end| start..end)
        .ok_or_else(|| {
            io::Error::other(say!(
                "Plage vide ou hors du document à 0x{start:X} ({size} octets)" => "Range is empty or outside the document at 0x{start:X} ({size} bytes)"
            ))
        })
}
fn checkpoint(i: usize, len: usize, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<()> {
    if i.is_multiple_of(256) && !progress(i as u64, len as u64) {
        return Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Export annulé"),
        ));
    }
    Ok(())
}
impl Book {
    #[cfg(test)]
    fn append(&mut self, data: &[u8], len: u64, big: bool) -> io::Result<usize> {
        self.append_at(data, len, big, Base(0))
    }
    fn append_at(&mut self, data: &[u8], len: u64, big: bool, base: Base) -> io::Result<usize> {
        let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
        let incoming = if data.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'{') {
            hexbm::read(data, len)?
        } else {
            table::read(data, len, big, base)?
        };
        let count = incoming.len();
        if count == 0 {
            return Err(io::Error::other(tr("Aucun signet à importer")));
        }
        if self.marks.len() + count > MAX_MARKS {
            return Err(io::Error::other(tr("L’import dépasserait 50 000 signets")));
        }
        self.marks.extend(incoming);
        self.filter.clear();
        self.changed = true;
        Ok(count)
    }
}
impl App {
    pub fn import_marks(&mut self) -> io::Result<()> {
        let Some(path) = crate::locations::Bookmarks
            .dialog()
            .add_filter(tr("Signets et résultats CSV"), &["csv", "hexbm"])
            .pick_file()
        else {
            return Ok(());
        };
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::other(tr(
                "Fichier de signets supérieur à 16 Mio",
            )));
        }
        let t = &mut self.tabs[self.active];
        let count = t.book.append_at(&bytes, t.doc.len(), t.big, t.base)?;
        t.analysis.visible = false;
        self.comparison.close();
        self.show_marks = true;
        self.history = false;
        self.message = if count == 1 {
            tr("1 signet importé").into()
        } else {
            say!("{count} signets importés" => "{count} bookmarks imported")
        };
        Ok(())
    }
    pub fn export_marks(&mut self, format: Format) -> io::Result<()> {
        let t = &self.tabs[self.active];
        if t.book.empty() {
            return Err(io::Error::other(tr("Aucun signet à exporter")));
        }
        let mut marks = t.book.marks.clone();
        let base = t.base;
        for m in &mut marks {
            let at = m.span(t.cursor.pos).start;
            m.span = span(at, m.span.end - m.span.start, t.doc.len())?;
        }
        let (label, ext) = match format {
            Format::ImHex => (tr("Signets ImHex"), "hexbm"),
            Format::Csv => (tr("Signets 010 Editor"), "csv"),
        };
        self.export_file("signets", label, ext, move |out, progress| {
            format.write(out, &marks, base, progress)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &[u8]=b"Name,Value,Start,Size,Type,Color\r\nLat[3],,4h,6h,ushort,Fg:0x221133 Bg:0x778844\r\nMag,1.019775e-08,Eh,4h,float,Fg:0x0000FF Bg:0xFF0000\r\nList[3],,38h,18h,uint64,Fg:0x00FFFF Bg:0x0000FF\r\nCheck,0,18h,4h,int,Fg: Bg:\r\n";
    fn export(book: &Book, format: Format, base: u64) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        format.write(&mut bytes, &book.marks, Base(base), &mut |_, _| true)?;
        Ok(bytes)
    }
    #[test]
    fn csv_010_arrays_color_order_and_native_columns() -> io::Result<()> {
        let mut b = Book::default();
        assert_eq!(b.append(SAMPLE, 80, true)?, 4);
        let m = &b.marks[0];
        assert_eq!(
            (&*m.name, m.span.clone(), &*m.type_name),
            ("Lat", 4..10, "UInt16")
        );
        assert!(m.big);
        assert_eq!(m.fg, [0x33, 0x11, 0x22]);
        assert_eq!(b.marks[1].bg, [0, 0, 255]);
        assert_eq!(b.marks[2].bg, [255, 0, 0]);
        assert!(b.marks[3].hidden);
        let rebuilt = export(&b, Format::Csv, 0x6000)?;
        assert_eq!(
            String::from_utf8_lossy(&rebuilt),
            String::from_utf8_lossy(SAMPLE)
                .replace("1.019775e-08", "")
                .replace("Check,0,", "Check,,")
        );
        Ok(())
    }
    #[test]
    fn csv_bom_reordered_headers_and_quoted_names() -> io::Result<()> {
        let mut b = Book::default();
        b.append(
            "\u{feff}Start,Size,Name,Type\n0Bh,0Dh,\"A, B é[13]\",uchar\n0x100,8,Autre[2],MyType"
                .as_bytes(),
            4096,
            false,
        )?;
        assert_eq!(b.marks[0].name, "A, B é");
        assert_eq!(b.marks[0].span, 11..24);
        assert_eq!(b.marks[1].type_name, "MyType");
        let copy = table::read(&export(&b, Format::Csv, 0)?, 4096, false, Base(0))?;
        assert_eq!(copy[1].attributes.array, Some(2));
        assert_eq!(copy[0].name, b.marks[0].name);
        Ok(())
    }
    #[test]
    fn hexbm_base_wrap_color_alpha_and_unique_ids() -> io::Result<()> {
        let mut b = Book::default();
        let data=br#"{"bookmarks":[{"name":"En-tete","comment":"**A**","locked":true,"color":1144201745,"region":{"address":2,"size":4},"baseAddress":18446744073709551614,"id":2,"highlightVisible":false},{"name":"Ancien","comment":"","locked":false,"color":1,"region":{"address":12,"size":1}}]}"#;
        b.append(data, 16, false)?;
        b.append(data, 16, false)?;
        let m = &b.marks[0];
        assert_eq!(m.span, 4..8);
        assert_eq!(m.bg, [0x11, 0x22, 0x33]);
        assert!(m.hidden && m.locked);
        assert!(!b.marks[1].hidden);
        let output = export(&b, Format::ImHex, u64::MAX)?;
        let json: serde_json::Value = serde_json::from_slice(&output)?;
        let entries = json["bookmarks"].as_array().unwrap();
        assert_eq!(entries[0]["id"], 2);
        assert_eq!(entries[0]["region"]["address"], 3);
        assert_eq!(entries[0]["color"], 1144201745);
        assert_eq!(
            entries
                .iter()
                .map(|m| m["id"].as_u64().unwrap())
                .collect::<std::collections::HashSet<_>>()
                .len(),
            4
        );
        let copy = hexbm::read(&output, 16)?;
        assert_eq!(copy[0].span, 4..8);
        assert_eq!(copy[0].note, "**A**");
        Ok(())
    }
    #[test]
    fn import_is_atomic_and_does_not_replace_a_locked_bookmark() -> io::Result<()> {
        let mut b = Book::default();
        b.append(SAMPLE, 100, false)?;
        b.marks[0].locked = true;
        b.changed = false;
        for data in [
            "Name,Start,Size\nok,1,1\nbad,8,9",
            "Name,Start,Size\nempty,1,0",
            "Name,Start,Size\nwrap,18446744073709551615,2",
            "Name,Size",
            "{\"bookmarks\":[]}",
            "{\"bookmarks\":[{}]}",
        ] {
            assert!(b.append(data.as_bytes(), 16, true).is_err());
            assert_eq!(b.marks.len(), 4);
            assert!(b.marks[0].locked && !b.changed);
        }
        for f in Format::ALL {
            assert_eq!(
                f.write(&mut Vec::new(), &b.marks, Base(0), &mut |_, _| false)
                    .unwrap_err()
                    .kind(),
                io::ErrorKind::Interrupted
            );
        }
        Ok(())
    }
    #[test]
    fn hexbm_roundtrip_preserves_native_attributes() -> io::Result<()> {
        let mut b = Book::default();
        b.append(SAMPLE, 80, true)?;
        b.marks[0].follow = true;
        b.marks[0].quick = true;
        let copy = hexbm::read(&export(&b, Format::ImHex, 0x4000)?, 80)?;
        assert!(copy[0].follow && copy[0].quick && copy[0].big);
        assert_eq!(copy[0].fg, b.marks[0].fg);
        assert_eq!(copy[0].type_name, "UInt16");
        assert_eq!(copy[0].attributes.array, Some(3));
        Ok(())
    }

    #[test]
    fn native_results_use_physical_offsets_and_text_tables_use_document_addresses() -> io::Result<()>
    {
        let mut b = Book::default();
        b.append_at(
            "Aperçu,Adresse,Octets\r\n\"Début, fin[2]\",0x1020,0b10\r\n".as_bytes(),
            80,
            false,
            Base(0x1000),
        )?;
        assert_eq!(b.marks[0].span, 32..34);
        assert_eq!(b.marks[0].name, "Début, fin[2]");
        assert!(!b.marks[0].hidden);
        b.append_at(
            b"index,offset,offset_hex,length\n2,4,0x4,2",
            80,
            false,
            Base(0x1000),
        )?;
        assert_eq!(b.marks[1].span, 4..6);
        assert!(
            b.append_at(b"Adresse,Octets\n4,2", 80, false, Base(0x1000))
                .is_err()
        );
        assert_eq!(b.marks.len(), 2);
        Ok(())
    }
}
