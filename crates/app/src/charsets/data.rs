use crate::interface::say;
use crate::interface::tr;
use crate::{config, theme::*};
use eframe::egui::FontId;
use hexaforge_editor::text::Encoding;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Face {
    Grid,
    Text,
    Fixed,
    Proportional,
}
impl Face {
    pub fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grille",
            Self::Text => "Texte",
            Self::Fixed => "Monospace",
            Self::Proportional => "Interface",
        }
    }
    pub const ALL: [Face; 4] = [Self::Grid, Self::Text, Self::Fixed, Self::Proportional];
}
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub indicator: String,
    pub symbols: Vec<char>,
    pub hide_high: bool,
    pub fallback: char,
    pub face: Face,
    pub size: u8,
    pub favorite: bool,
}

pub fn simple(e: Encoding) -> bool {
    match e {
        Encoding::Ascii | Encoding::Latin1 => true,
        Encoding::Legacy(page) => !page.multibyte(),
        _ => false,
    }
}
pub fn symbol(input: &str) -> io::Result<char> {
    let bad = || {
        io::Error::other(tr(
            "Saisissez un symbole, U+XXXX, 0xXXXX ou un nombre suivi de ,d",
        ))
    };
    if input.chars().count() == 1 {
        return Ok(input.chars().next().unwrap());
    }
    let s = input.trim();
    let code = if let Some(d) = s.strip_suffix(",d") {
        d.parse().ok()
    } else {
        u32::from_str_radix(
            s.strip_prefix("U+")
                .or_else(|| s.strip_prefix("0x"))
                .unwrap_or(s),
            16,
        )
        .ok()
    };
    code.and_then(char::from_u32).ok_or_else(bad)
}
impl Sheet {
    pub fn from_encoding(enc: Encoding) -> Self {
        let symbols = (0..=255u8)
            .map(|b| match enc {
                Encoding::Legacy(page) => page.decode(&[b]).unwrap_or(char::REPLACEMENT_CHARACTER),
                _ => char::from(b),
            })
            .collect();
        Self {
            name: tr(enc.name()).into(),
            indicator: enc
                .name()
                .split(" · ")
                .next()
                .unwrap_or("TBL")
                .chars()
                .take(10)
                .collect(),
            symbols,
            hide_high: enc == Encoding::Ascii,
            fallback: '·',
            face: Face::Grid,
            size: 15,
            favorite: false,
        }
    }
    pub fn validate(&self) -> io::Result<()> {
        if self.name.trim().is_empty()
            || self.indicator.trim().is_empty()
            || self.symbols.len() != 256
            || self.name.chars().count() > 64
            || self.indicator.chars().count() > 10
            || !(9..=18).contains(&self.size)
            || self
                .name
                .chars()
                .chain(self.indicator.chars())
                .any(char::is_control)
            || self.fallback.is_control()
        {
            return Err(io::Error::other(tr(
                "Table invalide. Vérifiez le nom, l’indicateur, le symbole et les 256 valeurs.",
            )));
        }
        Ok(())
    }
    pub fn font(&self) -> FontId {
        let size = self.size as f32;
        match self.face {
            Face::Grid => grid_font(size),
            Face::Text => text_font(size),
            Face::Fixed => FontId::monospace(size),
            Face::Proportional => FontId::proportional(size),
        }
    }
    pub fn glyph(&self, b: u8) -> char {
        let c = self.symbols[b as usize];
        if (self.hide_high && b >= 128) || c.is_control() || c == char::REPLACEMENT_CHARACTER {
            self.fallback
        } else {
            c
        }
    }
    pub fn encode(&self, text: &str) -> io::Result<Vec<u8>> {
        let mut codes = std::collections::HashMap::new();
        for (i, &c) in self.symbols.iter().enumerate() {
            if c != char::REPLACEMENT_CHARACTER {
                codes
                    .entry(c)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(i as u8));
            }
        }
        text.chars()
            .map(|c| {
                codes.get(&c).copied().flatten().ok_or_else(|| {
                    io::Error::other(say!(
                        "U+{:04X} absent ou ambigu dans « {} »" => "U+{:04X} is missing or ambiguous in “{}”",
                        c as u32, self.name
                    ))
                })
            })
            .collect()
    }
    pub fn csv(&self) -> String {
        use std::fmt::Write;
        let mut s = String::new();
        for (i, &c) in self.symbols.iter().enumerate() {
            if i > 0 {
                s.push(',');
                if i % 16 == 0 {
                    s.push('\n')
                }
            }
            write!(s, "0x{:04X}", c as u32).unwrap();
        }
        s.push('\n');
        s
    }
    pub fn import(&mut self, csv: &str) -> io::Result<()> {
        let mut symbols = self.symbols.clone();
        let mut n = 0usize;
        for token in csv
            .trim_start_matches('\u{FEFF}')
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|v| !v.is_empty())
        {
            if n == 256 {
                return Err(io::Error::other(tr("Plus de 256 valeurs dans la table")));
            }
            if token != "-1" {
                let code = if let Some(hex) = token
                    .strip_prefix("0x")
                    .or_else(|| token.strip_prefix("0X"))
                {
                    u32::from_str_radix(hex, 16).ok()
                } else {
                    token.parse::<u32>().ok()
                };
                symbols[n] = code.and_then(char::from_u32).ok_or_else(|| {
                    io::Error::other(say!("Code Unicode invalide à l’octet 0x{n:02X}" => "Invalid Unicode code at byte 0x{n:02X}"))
                })?;
            }
            n += 1;
        }
        if n != 256 {
            return Err(io::Error::other(say!(
                "256 valeurs attendues, {n} reçues" => "Expected 256 values, got {n}"
            )));
        }
        self.symbols = symbols;
        Ok(())
    }
}

#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub items: Vec<Sheet>,
    pub recent: Vec<String>,
    pub show_recent: bool,
}
impl Library {
    pub fn load() -> io::Result<Self> {
        let path = config::path("character-sets.json")?;
        if !path.exists() {
            return Ok(Self {
                show_recent: true,
                ..Default::default()
            });
        }
        if path.metadata()?.len() > 2 << 20 {
            return Err(io::Error::other(tr(
                "Catalogue de caractères trop volumineux",
            )));
        }
        let mut list: Self = config::load(&path)?;
        if list.items.len() > 128 {
            return Err(io::Error::other(tr("Catalogue limité à 128 tables")));
        }
        for item in &list.items {
            item.validate()?;
        }
        list.recent.truncate(4);
        Ok(list)
    }
    pub fn save(&self) -> io::Result<()> {
        config::save(&config::path("character-sets.json")?, self)
    }
    pub fn store(&mut self, mut item: Sheet, original: Option<&str>) -> io::Result<()> {
        item.name = item.name.trim().into();
        item.indicator = item.indicator.trim().into();
        item.validate()?;
        if self
            .items
            .iter()
            .any(|e| e.name == item.name && Some(e.name.as_str()) != original)
        {
            return Err(io::Error::other(tr("Ce nom de table existe déjà")));
        }
        let name = item.name.clone();
        if let Some(entry) = self
            .items
            .iter_mut()
            .find(|e| Some(e.name.as_str()) == original)
        {
            *entry = item;
        } else {
            if self.items.len() >= 128 {
                return Err(io::Error::other(tr("Catalogue limité à 128 tables")));
            }
            self.items.push(item);
        }
        self.recent
            .retain(|v| v != &name && Some(v.as_str()) != original);
        self.recent.insert(0, name);
        self.recent.truncate(4);
        Ok(())
    }
    pub fn remove(&mut self, name: &str) {
        self.items.retain(|v| v.name != name);
        self.recent.retain(|v| v != name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::charset::Page;
    #[test]
    fn decimal_hex_sentinel_and_unicode_roundtrip() -> io::Result<()> {
        let mut table = Sheet::from_encoding(Encoding::Legacy(Page::Dos));
        let mut fields = vec!["-1"; 256];
        fields[0] = "0x1F642";
        fields[1] = "937";
        let last = table.symbols[255];
        table.import(&fields.join(",\t"))?;
        assert_eq!(table.symbols[0], '🙂');
        assert_eq!(table.symbols[1], 'Ω');
        assert_eq!(table.symbols[255], last);
        let mut copy = Sheet::from_encoding(Encoding::Ascii);
        copy.import(&table.csv())?;
        assert_eq!(copy.symbols, table.symbols);
        assert!(copy.import(&format!("{},0", table.csv())).is_err());
        assert!(copy.import("0x1000,1").is_err());
        fields[225] = "0xD800";
        assert!(copy.import(&fields.join(" ")).is_err());
        assert_eq!(copy.symbols, table.symbols);
        Ok(())
    }
    #[test]
    fn edit_a_symbol_without_rewriting_hidden_values() -> io::Result<()> {
        let mut s = Sheet::from_encoding(Encoding::Latin1);
        for input in ["Ж", "U+0416", "0416", "0x416", "1046,d"] {
            assert_eq!(symbol(input)?, 'Ж');
        }
        assert!(symbol("0x110000").is_err());
        s.symbols[0xC1] = 'Ж';
        assert_eq!(s.glyph(0xC1), 'Ж');
        s.hide_high = true;
        assert_eq!(s.glyph(0xC1), '·');
        assert_eq!(s.encode("AЖ")?, [65, 0xC1]);
        s.symbols[0xAF] = 'Ж';
        assert!(s.encode("Ж").is_err());
        Ok(())
    }
    #[test]
    fn catalog_rename_keeps_favorites_and_recent_entries() -> io::Result<()> {
        let mut lib = Library::default();
        for n in 0..6 {
            let mut item = Sheet::from_encoding(Encoding::Latin1);
            item.name = format!("Table {n}");
            lib.store(item, None)?;
        }
        let mut edited = lib.items[1].clone();
        assert!(lib.store(edited.clone(), None).is_err());
        edited.name = "Copie".into();
        edited.favorite = true;
        lib.store(edited, Some("Table 1"))?;
        let mut loaded: Library = serde_json::from_slice(&serde_json::to_vec(&lib)?)?;
        assert!(loaded.items[1].favorite);
        assert_eq!(loaded.recent, ["Copie", "Table 5", "Table 4", "Table 3"]);
        loaded.remove("Copie");
        assert_eq!(loaded.items.len(), 5);
        assert_eq!(loaded.recent.len(), 3);
        Ok(())
    }
    #[test]
    fn grid_key_paste_and_clipboard_use_the_same_table() -> io::Result<()> {
        use eframe::egui::{Context, Event};
        let ctx = Context::default();
        let mut app = crate::App::new(&ctx);
        let mut sheet = Sheet::from_encoding(Encoding::Legacy(Page::Ebcdic));
        sheet.symbols[0x51] = 'Ω';
        let t = &mut app.tabs[0];
        t.doc.replace(0..0, vec![0; 4], "Données")?;
        t.cursor.ascii = true;
        t.grid.format = crate::grid::Format::Chars;
        t.charset = Some(std::sync::Arc::new(sheet));
        app.event(Event::Text("A".into()), &ctx)?;
        app.event(Event::Paste("ΩZ".into()), &ctx)?;
        let t = &mut app.tabs[0];
        t.cursor.select(0..3);
        let copy = t.payload()?;
        assert_eq!(copy.text, "AΩZ");
        assert_eq!(copy.bytes, [0xC1, 0x51, 0xE9]);
        Ok(())
    }
}
