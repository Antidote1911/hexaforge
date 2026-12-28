use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, theme::*};
use eframe::egui::*;
use hexaforge_editor::inspector::Kind;
use serde::{Deserialize, Serialize};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Hex,
    Unsigned,
    Signed,
    Float,
    Rgba,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cells {
    pub mode: Mode,
    pub size: usize,
}
impl Default for Cells {
    fn default() -> Self {
        Self {
            mode: Mode::Unsigned,
            size: 2,
        }
    }
}
impl Cells {
    pub fn valid(self) -> bool {
        match self.mode {
            Mode::Rgba => self.size == 4,
            Mode::Float => matches!(self.size, 2 | 4 | 8),
            _ => matches!(self.size, 1 | 2 | 4 | 8),
        }
    }
    pub fn label(self) -> String {
        let prefix = match self.mode {
            Mode::Hex => "Hex",
            Mode::Unsigned => "UInt",
            Mode::Signed => "Int",
            Mode::Float => "Float",
            Mode::Rgba => return "RGBA8".into(),
        };
        format!("{prefix}{}", self.size * 8)
    }
    pub fn title(self, big: bool) -> String {
        if self.size == 1 || self.mode == Mode::Rgba {
            return self.label();
        }
        format!("{} · {}", self.label(), if big { "BE" } else { "LE" })
    }
    pub fn menu(ui: &mut Ui, selected: &mut Option<Self>) {
        ui.menu_button(
            say!(
                "Cellules   ·   {}" => "Cells   ·   {}",
                selected.map_or_else(|| tr("Masquées").into(), Self::label)
            ),
            |ui| {
                if ui
                    .selectable_label(selected.is_none(), tr("Masquer la colonne"))
                    .clicked()
                {
                    *selected = None;
                    ui.close();
                }
                ui.separator();
                for (mode, label) in [
                    (Mode::Hex, tr("Hexadécimal")),
                    (Mode::Unsigned, tr("Non signé")),
                    (Mode::Signed, tr("Signé")),
                    (Mode::Float, tr("Flottant")),
                ] {
                    ui.horizontal(|ui| {
                        ui.add_sized([92., 23.], Label::new(label));
                        for size in [1, 2, 4, 8] {
                            let cell = Self { mode, size };
                            if cell.valid()
                                && ui
                                    .selectable_value(selected, Some(cell), (size * 8).to_string())
                                    .clicked()
                            {
                                ui.close();
                            }
                        }
                    });
                }
                ui.separator();
                if ui
                    .selectable_value(
                        selected,
                        Some(Self {
                            mode: Mode::Rgba,
                            size: 4,
                        }),
                        tr("Couleurs RGBA8"),
                    )
                    .clicked()
                {
                    ui.close();
                }
            },
        );
    }
    pub fn width(self) -> f32 {
        let digits = match self.mode {
            Mode::Hex => 2 * self.size,
            Mode::Unsigned | Mode::Signed => match self.size {
                1 => 4,
                2 => 6,
                4 => 11,
                _ => 20,
            },
            Mode::Float => match self.size {
                2 => 11,
                4 => 15,
                _ => 23,
            },
            Mode::Rgba => 12,
        };
        (digits * 9 + 14) as f32 * grid_width()
    }
    fn kind(self) -> Kind {
        match self.mode {
            Mode::Hex | Mode::Unsigned | Mode::Rgba => Kind::Uint(self.size),
            Mode::Signed => Kind::Int(self.size),
            Mode::Float => Kind::Float(self.size),
        }
    }
    pub fn value(self, bytes: &[u8], big: bool, lower: bool) -> Option<String> {
        if bytes.len() != self.size || !self.valid() {
            return None;
        }
        if matches!(self.mode, Mode::Hex | Mode::Rgba) {
            let mut array = [0; 8];
            array[..self.size].copy_from_slice(bytes);
            if big || self.mode == Mode::Rgba {
                array[..self.size].reverse();
            }
            let bits = u64::from_le_bytes(array);
            let n = self.size * 2;
            let mut value = if lower {
                format!("{bits:0n$x}")
            } else {
                format!("{bits:0n$X}")
            };
            if self.mode == Mode::Rgba {
                value.insert(0, '#');
            }
            Some(value)
        } else {
            self.kind().decode(bytes, big)
        }
    }
    pub fn compact(self, bytes: &[u8], big: bool, lower: bool) -> Option<String> {
        let value = self.value(bytes, big, lower)?;
        if self.mode == Mode::Float && value.len() as f32 * 9. * grid_width() > self.width() - 10. {
            let precision = match self.size {
                2 => 4,
                4 => 8,
                _ => 15,
            };
            return value
                .parse::<f64>()
                .ok()
                .map(|n| format!("{n:.precision$e}"));
        }
        Some(value)
    }
    fn encode(self, value: &str, big: bool) -> io::Result<Vec<u8>> {
        let s = value.trim();
        if self.mode == Mode::Hex || self.mode == Mode::Rgba {
            let s = s
                .strip_prefix('#')
                .or_else(|| s.strip_prefix("0x"))
                .or_else(|| s.strip_prefix("0X"))
                .unwrap_or(s);
            if s.is_empty()
                || s.len() > 2 * self.size
                || !s.bytes().all(|b| b.is_ascii_hexdigit())
                || (self.mode == Mode::Rgba && s.len() != 8)
            {
                return Err(io::Error::other(tr(
                    "Nombre de chiffres hexadécimaux incorrect",
                )));
            }
            return self.kind().encode(
                &format!("0x{s}"),
                self.size,
                big || self.mode == Mode::Rgba,
            );
        }
        self.kind().encode(s, self.size, big)
    }
}

pub struct CellEdit {
    cells: Cells,
    pos: u64,
    big: bool,
    input: String,
    original: String,
}
impl CellEdit {
    pub fn new(t: &Tab, pos: u64, cells: Cells) -> io::Result<Self> {
        let bytes = t.doc.snapshot().preview(pos, cells.size as u64)?;
        let input = cells
            .value(&bytes, t.big, false)
            .ok_or_else(|| io::Error::other(tr("Cette cellule est incomplète")))?;
        Ok(Self {
            cells,
            pos,
            big: t.big,
            original: input.clone(),
            input,
        })
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab, first: bool) {
        ui.heading(say!(
            "Modifier la cellule {}" => "Edit cell {}",
            self.cells.title(self.big)
        ));
        ui.label(mono(
            say!(
                "0x{:08X}   ·   {} octet(s)" => "0x{:08X}   ·   {} B",
                t.base.display(self.pos),
                self.cells.size
            ),
            colors().accent,
        ));
        ui.horizontal(|ui| {
            let input = ui.add(
                TextEdit::singleline(&mut self.input)
                    .font(TextStyle::Monospace)
                    .desired_width(292.),
            );
            if first {
                input.request_focus();
            }
            if self.cells.mode == Mode::Rgba
                && let Ok(data) = self.cells.encode(&self.input, self.big)
            {
                let mut rgba: [u8; 4] = data.try_into().unwrap();
                if ui.color_edit_button_srgba_unmultiplied(&mut rgba).changed() {
                    self.input = self.cells.value(&rgba, self.big, false).unwrap();
                }
            }
        });
        if let Ok(bytes) = self.cells.encode(&self.input, self.big) {
            ui.label(mono(crate::tab::hex_string(&bytes), colors().value));
        }
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        if self.input == self.original {
            return Ok(());
        }
        let bytes = self.cells.encode(&self.input, self.big)?;
        let range = self.pos..self.pos + bytes.len() as u64;
        t.doc
            .replace(range.clone(), bytes, tr("Modifier la cellule"))?;
        t.cursor.select(range);
        Ok(())
    }
}

pub(super) fn draw_row(
    p: &Painter,
    left: Pos2,
    cell: Cells,
    bytes: &[Option<u8>],
    offset: u64,
    t: &Tab,
    (lower, show_cursor): (bool, bool),
) {
    let width = cell.width();
    let selection = t.cursor.selection(t.doc.len());
    for (index, chunk) in bytes.chunks(cell.size).enumerate() {
        let start = offset + (index * cell.size) as u64;
        let end = start + chunk.len() as u64;
        let selected = selection
            .as_ref()
            .is_some_and(|s| s.start < end && start < s.end);
        let cursor = show_cursor && (start..end).contains(&t.cursor.pos);
        let center = left + vec2((index as f32 + 0.5) * width, 0.);
        let rect = Rect::from_center_size(center, vec2(width - 2., super::row_height() - 2.));
        if selected || cursor {
            p.rect_filled(rect, 2., colors().selection);
            if cursor {
                p.rect_stroke(rect, 2., (1., colors().accent), StrokeKind::Inside);
            }
        } else if index % 2 == 1 {
            p.rect_filled(rect, 1., colors().veil(6));
        }
        let mut data = [0u8; 8];
        let complete = chunk.len() == cell.size && chunk.iter().all(Option::is_some);
        let (s, fg) = if complete {
            for (dst, byte) in data.iter_mut().zip(chunk) {
                *dst = byte.unwrap();
            }
            let value = cell
                .compact(&data[..cell.size], t.big, lower)
                .unwrap_or_default();
            (
                value,
                if selected || cursor {
                    colors().selected()
                } else if cell.mode == Mode::Float {
                    colors().value
                } else {
                    colors().text
                },
            )
        } else {
            ("—".into(), colors().muted)
        };
        let mut x = center;
        if complete && cell.mode == Mode::Rgba {
            let swatch = Rect::from_center_size(pos2(rect.left() + 12., center.y), vec2(16., 16.));
            p.rect_filled(swatch, 2., Color32::from_gray(60));
            p.rect_filled(
                swatch,
                2.,
                Color32::from_rgba_unmultiplied(data[0], data[1], data[2], data[3]),
            );
            p.rect_stroke(swatch, 2., (1., colors().muted), StrokeKind::Inside);
            x.x += 10.;
        }
        p.text(x, Align2::CENTER_CENTER, s, grid_font(14.), fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    #[test]
    fn exact_endian_values_and_scalar_limits() -> io::Result<()> {
        for size in [1, 2, 4, 8] {
            for mode in [
                Mode::Hex,
                Mode::Unsigned,
                Mode::Signed,
                Mode::Float,
                Mode::Rgba,
            ] {
                let c = Cells { size, mode };
                if !c.valid() {
                    continue;
                }
                for big in [true, false] {
                    let data = &[0xAA, 0xF9, 0x21, 0x0F, 0x53, 0x27, 0x18, 0xCE][..size];
                    let label = c.value(data, big, false).unwrap();
                    assert_eq!(c.encode(&label, big)?, data);
                    assert!(c.value(&data[..size - 1], big, false).is_none());
                }
            }
        }
        let hex = Cells {
            size: 8,
            mode: Mode::Hex,
        };
        assert_eq!(
            hex.value(&[1, 2, 3, 4, 5, 6, 7, 8], false, false).unwrap(),
            "0807060504030201"
        );
        assert!(hex.encode("010203040506070809", false).is_err());
        let signed = Cells {
            size: 1,
            mode: Mode::Signed,
        };
        assert_eq!(signed.value(&[128], false, true).unwrap(), "-128");
        assert!(signed.encode("128", false).is_err());
        Ok(())
    }
    #[test]
    fn edit_a_whole_cell_and_undo_without_affecting_its_neighbors() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(vec![0; 9], Access::Resizable),
            ..Default::default()
        };
        let cell = Cells {
            size: 4,
            mode: Mode::Rgba,
        };
        let mut edit = CellEdit::new(&t, 4, cell)?;
        edit.input = "#D13DA0F2".into();
        edit.apply(&mut t)?;
        assert_eq!(t.cursor.selection(9), Some(4..8));
        assert_eq!(
            t.doc.snapshot().slice(0..9)?,
            [0, 0, 0, 0, 209, 61, 160, 242, 0]
        );
        assert!(CellEdit::new(&t, 8, cell).is_err());
        t.doc.undo().unwrap();
        assert_eq!(t.doc.snapshot().slice(0..9)?, [0; 9]);
        Ok(())
    }
    #[test]
    fn cells_hit_physical_groups_across_resizes_and_reversed_byte_groups() {
        use crate::grid::{HEAD, LayoutOptions, Metrics, row_height};
        for size in [1, 2, 4, 8] {
            let cells = Cells {
                size,
                mode: Mode::Hex,
            };
            for width in [340., 750., 1100., 2048.] {
                let m = Metrics::new(
                    width,
                    1 << 34,
                    &LayoutOptions {
                        cells: Some(cells),
                        utf8: true,
                        reverse: true,
                        ..Default::default()
                    },
                );
                assert_eq!(m.cols % size, 0);
                for i in 0..m.cols / size {
                    let pos = vec2(
                        m.cells_x + (i as f32 + 0.5) * cells.width(),
                        HEAD + 1.4 * row_height(),
                    );
                    let top = 1 << 30;
                    let at = (top + 1) * m.cols as u64 + (i * size) as u64;
                    assert_eq!(m.hit(pos, top, at + 1), Some((at, false)));
                    assert_eq!(m.hit(pos, top, at), None);
                }
            }
        }
    }
}
