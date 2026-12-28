use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, config, theme::*};
use eframe::egui::*;
use hexaforge_editor::{Cursor, parse_bytes};
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Default, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    #[default]
    Hex,
    Chars,
    Binary,
    Octal,
    Decimal,
    HexII,
}
impl Format {
    const ALL: [Self; 6] = [
        Self::Hex,
        Self::Chars,
        Self::Binary,
        Self::Octal,
        Self::Decimal,
        Self::HexII,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Hex => "Hex",
            Self::Chars => "ASCII",
            Self::Binary => tr("Binaire"),
            Self::Octal => "Octal",
            Self::Decimal => tr("Décimal"),
            Self::HexII => "HexII",
        }
    }
    pub fn numeric(self) -> Option<(u32, usize)> {
        match self {
            Self::Binary => Some((2, 8)),
            Self::Octal => Some((8, 3)),
            Self::Decimal => Some((10, 3)),
            _ => None,
        }
    }
    pub fn width(self, controls: bool) -> f32 {
        match self {
            Self::Chars if !controls => 11.,
            Self::Chars => 21.,
            Self::Hex | Self::HexII => 26.,
            Self::Binary => 80.,
            Self::Octal | Self::Decimal => 35.,
        }
    }
    pub fn display(self, v: u8, lower: bool, controls: bool) -> String {
        match self {
            Self::Chars if (32..=126).contains(&v) => (v as char).to_string(),
            Self::Chars if controls && v < 32 => format!("^{}", (v + 64) as char),
            Self::Chars if controls && v == 127 => "^?".into(),
            Self::Chars => "·".into(),
            Self::Binary => format!("{v:08b}"),
            Self::Octal => format!("{v:03o}"),
            Self::Decimal => format!("{v:03}"),
            Self::HexII if v == 0 => String::new(),
            Self::HexII if v == 255 => "##".into(),
            Self::HexII if (32..=126).contains(&v) => format!(".{}", v as char),
            _ if lower => format!("{v:02x}"),
            _ => format!("{v:02X}"),
        }
    }
    pub fn parse(self, text: &str) -> io::Result<Vec<u8>> {
        if self == Self::Chars {
            return Ok(text.as_bytes().to_vec());
        }
        let Some((radix, _)) = self.numeric() else {
            return parse_bytes(text);
        };
        let data = text
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .map(|s| {
                u8::from_str_radix(s, radix).map_err(|_| {
                    io::Error::other(
                        say!("Octet invalide en base {radix}" => "Invalid byte in base {radix}"),
                    )
                })
            })
            .collect::<io::Result<Vec<_>>>()?;
        if data.is_empty() {
            return Err(io::Error::other(tr("Aucun octet à coller")));
        }
        Ok(data)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct LayoutOptions {
    pub ruler: super::ruler::Ruler,
    pub scrolling: super::Scrolling,
    pub map: crate::minimap::Settings,
    pub cells: Option<super::cells::Cells>,
    pub columns: usize,
    pub group: usize,
    pub left: Format,
    pub right: Format,
    pub two: bool,
    pub lower: bool,
    pub separators: bool,
    pub gap: u8,
    /// Width of a byte in hundredths of a point, chosen by dragging the line
    /// before the right column. Zero follows the available width.
    pub hex_step: u16,
    pub cursor: bool,
    pub line: bool,
    pub changes: bool,
    pub zeros: bool,
    pub controls: bool,
    pub reverse: bool,
    pub utf8: bool,
    pub wide_chars: bool,
    pub warn_insert: bool,
    pub overwrite_delete: bool,
}
impl Default for LayoutOptions {
    fn default() -> Self {
        Self {
            ruler: Default::default(),
            scrolling: Default::default(),
            map: Default::default(),
            cells: None,
            columns: 0,
            group: 4,
            left: Format::Hex,
            right: Format::Chars,
            two: true,
            lower: false,
            separators: false,
            gap: 10,
            hex_step: 0,
            cursor: true,
            line: true,
            changes: true,
            zeros: true,
            controls: false,
            reverse: false,
            utf8: false,
            wide_chars: true,
            warn_insert: true,
            overwrite_delete: true,
        }
    }
}
impl LayoutOptions {
    pub fn load() -> io::Result<Self> {
        let mut layout: Self = config::load(&config::path("grid.json")?)?;
        layout.normalize();
        Ok(layout)
    }
    pub fn normalize(&mut self) {
        if ![0, 8, 16, 24, 32, 64].contains(&self.columns) {
            self.columns = 0;
        }
        if ![1, 2, 4, 8].contains(&self.group) {
            self.group = 4;
        }
        self.map.clamp_values();
        self.ruler.normalize();
        self.scrolling.normalize();
        self.cells = self.cells.filter(|c| c.valid());
        self.gap = self.gap.min(32);
    }
    pub fn save(&self) -> io::Result<()> {
        config::save(&config::path("grid.json")?, self)
    }
    pub fn sync(&self, t: &mut Tab) {
        t.nav.sector_default = t.device.as_ref().map_or(self.ruler.sector, |d| d.log_sec);
        let right = t.grid.right && self.two;
        let format = if right { self.right } else { self.left };
        if t.grid.format != format || t.grid.right != right {
            t.grid.format = format;
            t.grid.right = right;
            t.cursor.cancel_partial();
            t.cursor.reveal = true;
        }
        t.cursor.ascii = format == Format::Chars;
    }
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.set_min_width(248.);
        ui.label(small(tr("Octets par ligne")));
        ui.horizontal(|ui| {
            for n in [0, 8, 16, 24, 32, 64] {
                ui.selectable_value(
                    &mut self.columns,
                    n,
                    if n == 0 { "Auto".into() } else { n.to_string() },
                );
            }
        });
        ui.horizontal(|ui| {
            ui.label(small(tr("Groupes")));
            for n in [1, 2, 4, 8] {
                ui.selectable_value(&mut self.group, n, n.to_string());
            }
        });
        ui.separator();
        ui.menu_button(
            say!("Gauche   ·   {}" => "Left   ·   {}", self.left.label()),
            |ui| format_menu(ui, &mut self.left),
        );
        ui.menu_button(
            say!(
                "Droite     ·   {}" => "Right   ·   {}",
                if self.two {
                    self.right.label()
                } else {
                    tr("Masquée")
                }
            ),
            |ui| {
                if ui.selectable_label(!self.two, tr("Masquer")).clicked() {
                    self.two = false;
                    ui.close();
                }
                ui.separator();
                for f in Format::ALL {
                    if ui
                        .selectable_label(self.two && f == self.right, f.label())
                        .clicked()
                    {
                        self.right = f;
                        self.two = true;
                        ui.close();
                    }
                }
            },
        );
        super::cells::Cells::menu(ui, &mut self.cells);
        ui.checkbox(&mut self.utf8, tr("Colonne de décodage UTF-8"));
        ui.checkbox(
            &mut self.reverse,
            tr("Inverser les groupes en little endian"),
        )
        .on_hover_text(tr(
            "Inverse uniquement l’ordre visuel de la zone gauche en mode little endian.",
        ));
        ui.menu_button(tr("Règle et adresses"), |ui| self.ruler.menu(ui));
        ui.menu_button(tr("Saisie et caractères"), |ui| {
            ui.checkbox(&mut self.warn_insert, tr("Signaler les insertions dans la barre d’état"));
            ui.checkbox(&mut self.overwrite_delete, tr("Autoriser la suppression en écrasement"))
                .on_hover_text(tr("Contrôle Suppr et Retour arrière dans la grille, y compris les sélections rectangulaires."));
            ui.checkbox(&mut self.wide_chars, tr("Élargir la colonne UTF-8 pour les caractères larges"));
        });
        ui.menu_button(tr("Défilement"), |ui| self.scrolling.menu(ui));
        ui.menu_button(tr("Aspect de la grille"), |ui| {
            ui.checkbox(&mut self.lower, tr("Hexadécimal en minuscules"));
            ui.checkbox(&mut self.controls, tr("Codes de contrôle en notation ^"));
            ui.checkbox(&mut self.zeros, tr("Griser les zéros"));
            ui.separator();
            ui.add(slider(
                Slider::new(&mut self.gap, 0..=32).text(tr("Espacement")),
            ));
            ui.checkbox(&mut self.separators, tr("Séparer les groupes par un trait"));
            ui.separator();
            ui.checkbox(&mut self.cursor, tr("Surligner le curseur"));
            ui.checkbox(&mut self.line, tr("Surligner la ligne active"));
            ui.checkbox(&mut self.changes, tr("Signaler les octets modifiés"));
        });
        ui.separator();
        if ui.button(tr("Réinitialiser la grille")).clicked() {
            *self = Self::default();
            ui.close();
        }
    }
}
fn format_menu(ui: &mut Ui, value: &mut Format) {
    for f in Format::ALL {
        if ui.selectable_value(value, f, f.label()).clicked() {
            ui.close();
        }
    }
}
pub fn partial(c: &Cursor, format: Format, lower: bool) -> Option<String> {
    if let Some(h) = c.high {
        return Some(if lower {
            format!("{h:x}_")
        } else {
            format!("{h:X}_")
        });
    }
    let (_, width) = format.numeric()?;
    (!c.digits.is_empty()).then(|| {
        format!(
            "{}{}",
            c.digits,
            "_".repeat(width.saturating_sub(c.digits.len()))
        )
    })
}
