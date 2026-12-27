//! Numeric views share a bounded page of the original field, independent of the tree's page.
mod plot;

use super::*;
use hexaforge_editor::inspector::{Kind, Kind::*, Number};

const TYPES: &[(&str, Kind)] = &[
    ("UInt8", Uint(1)),
    ("Int8", Int(1)),
    ("UInt16", Uint(2)),
    ("Int16", Int(2)),
    ("UInt24", Uint(3)),
    ("Int24", Int(3)),
    ("UInt32", Uint(4)),
    ("Int32", Int(4)),
    ("UInt48", Uint(6)),
    ("Int48", Int(6)),
    ("UInt64", Uint(8)),
    ("Int64", Int(8)),
    ("Float16", Float(2)),
    ("Float32", Float(4)),
    ("Float64", Float(8)),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Chart {
    Line,
    Scatter,
    Digital,
    Table,
}

impl Chart {
    fn title(self) -> &'static str {
        tr(match self {
            Self::Line => "Courbe",
            Self::Scatter => "Nuage de points",
            Self::Digital => "Signal numérique",
            Self::Table => "Tableau",
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Format {
    kind: Kind,
    big: bool,
    chart: Chart,
    bit: u8,
}

impl Format {
    fn new(field: &Field) -> Self {
        let element = field.children.first().filter(|f| f.name == "[0]");
        let kind = field
            .page
            .as_ref()
            .and_then(|p| p.element_kind)
            .or(field.kind)
            .or_else(|| element.and_then(|f| f.kind))
            .filter(|k| TYPES.iter().any(|(_, t)| t == k))
            .unwrap_or(Uint(1));
        Self {
            kind,
            big: element.map_or(field.big, |f| f.big),
            chart: Chart::Line,
            bit: 0,
        }
    }

    fn width(self) -> u64 {
        self.kind.width(&[]) as u64
    }

    fn stride(self) -> u64 {
        self.width() * if self.chart == Chart::Scatter { 2 } else { 1 }
    }

    fn count(self, range: &Range<u64>) -> Result<u64, &'static str> {
        if range.is_empty() || self.width() == 0 {
            return Err(tr("Choisissez une plage de valeurs numériques non vide."));
        }
        let length = range.end - range.start;
        if !length.is_multiple_of(self.width()) {
            return Err(tr(
                "Échantillon incomplet en fin de champ. Choisissez un type plus court.",
            ));
        }
        match self.chart {
            Chart::Scatter if !length.is_multiple_of(self.stride()) => {
                return Err(tr(
                    "Coordonnée Y manquante. Le nuage attend des paires X, Y successives.",
                ));
            }
            Chart::Line if length == self.width() => {
                return Err(tr(
                    "Deux valeurs au minimum sont nécessaires pour une courbe.",
                ));
            }
            Chart::Digital if matches!(self.kind, Float(_)) => {
                return Err(tr("Le signal numérique nécessite un type entier."));
            }
            Chart::Digital if self.bit as u64 >= self.width() * 8 => {
                return Err(tr("Bit hors de la largeur de l’entier."));
            }
            _ => (),
        }
        Ok(length / self.stride())
    }
}

struct Samples {
    start: u64,
    first: u64,
    format: Format,
    values: Vec<Number>,
    bytes: Vec<u8>,
}

impl Samples {
    fn load(source: &Snapshot, range: &Range<u64>, settings: Settings) -> io::Result<Self> {
        let Settings { format, page, size } = settings;
        let count = format.count(range).map_err(io::Error::other)?;
        let first = page
            .checked_sub(1)
            .and_then(|i| i.checked_mul(size))
            .filter(|&i| i < count && (1..=4096).contains(&size))
            .ok_or_else(|| io::Error::other(tr("Numéro de page hors limites.")))?;
        let start = range.start + first * format.stride();
        let end = start + (count - first).min(size) * format.stride();
        let bytes = source.slice(start..end)?;
        let values = bytes
            .chunks_exact(format.width() as usize)
            .map(|b| {
                format
                    .kind
                    .number(b, format.big)
                    .ok_or_else(|| io::Error::other(tr("Type numérique incompatible.")))
            })
            .collect::<io::Result<_>>()?;
        Ok(Self {
            start,
            first,
            format,
            values,
            bytes,
        })
    }
    fn len(&self) -> usize {
        self.bytes.len() / self.format.stride() as usize
    }

    fn span(&self, index: usize) -> Range<u64> {
        let offset = self.start + index as u64 * self.format.stride();
        offset..offset + self.format.stride()
    }

    fn selected(&self, index: usize, selection: Option<&Range<u64>>) -> bool {
        let r = self.span(index);
        selection.is_some_and(|s| s.start < r.end && r.start < s.end)
    }

    fn table(
        &self,
        ui: &mut Ui,
        base: Base,
        selection: Option<&Range<u64>>,
        jump: bool,
    ) -> Option<Range<u64>> {
        let mut target = None;
        let height = ui.spacing().interact_size.y;
        let width = self.format.width() as usize;
        let style = TextStyle::Monospace.resolve(ui.style());
        let cell = ui.fonts_mut(|f| f.glyph_width(&style, '0'));
        let address = tr("Adresse");
        let index = tr("Indice");
        let bytes = tr("Octets");
        let value = tr("Valeur");
        let digits = (self.first + self.len() as u64).to_string().len().max(7);
        let hex = (width * 3).max(8);
        let row =
            |i: &str, a: &str, b: &str, v: &str| format!("{i:>digits$}   {a:<18}   {b:<hex$}  {v}");
        let mut scroll = ScrollArea::vertical()
            .id_salt("sample-rows")
            .auto_shrink([false, false]);
        if jump {
            let at = (0..self.len())
                .find(|&i| self.selected(i, selection))
                .unwrap_or(0);
            scroll = scroll.vertical_scroll_offset(
                (height + ui.spacing().item_spacing.y) * at.saturating_sub(2) as f32,
            );
        }
        ScrollArea::horizontal()
            .id_salt("sample-cols")
            .show(ui, |ui| {
                ui.set_min_width(cell * (digits + hex + 54) as f32);
                ui.label(
                    RichText::new(row(index, address, bytes, value))
                        .font(style.clone())
                        .color(colors().muted),
                );
                scroll.show_rows(ui, height, self.len(), |ui, items| {
                    for i in items {
                        let span = self.span(i);
                        let raw = self.bytes[i * width..(i + 1) * width]
                            .iter()
                            .map(|b| format!("{b:02X}"))
                            .collect::<Vec<_>>()
                            .join(" ");
                        let text = row(
                            &(self.first + i as u64).to_string(),
                            &format!("0x{:08X}", base.display(span.start)),
                            &raw,
                            &self.values[i].to_string(),
                        );
                        let (rect, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), height),
                            Sense::click(),
                        );
                        let bg = if self.selected(i, selection) {
                            colors().selection
                        } else if response.hovered() {
                            colors().border
                        } else if i.is_multiple_of(2) {
                            colors().surface
                        } else {
                            colors().background
                        };
                        ui.painter().rect_filled(rect, 2., bg);
                        ui.painter().text(
                            rect.left_center(),
                            Align2::LEFT_CENTER,
                            text,
                            style.clone(),
                            colors().text,
                        );
                        if response.clicked() {
                            target = Some(span);
                        }
                    }
                });
            });
        target
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Settings {
    format: Format,
    page: u64,
    size: u64,
}

pub(super) struct Series {
    settings: Settings,
    cache: Option<(Settings, io::Result<Samples>)>,
}

impl Series {
    pub fn new(field: &Field) -> Self {
        Self {
            settings: Settings {
                format: Format::new(field),
                page: 1,
                size: 256,
            },
            cache: None,
        }
    }

    fn options(
        &mut self,
        ui: &mut Ui,
        range: &Range<u64>,
        selection: Option<&Range<u64>>,
    ) -> Result<(), &'static str> {
        let before = self.settings;
        let Settings { format, size, page } = &mut self.settings;
        ui.horizontal_wrapped(|ui| {
            for mode in [Chart::Line, Chart::Scatter, Chart::Digital, Chart::Table] {
                ui.selectable_value(&mut format.chart, mode, mode.title());
            }
        });
        ui.horizontal_wrapped(|ui| {
            let active = TYPES.iter().find(|(_, k)| *k == format.kind).unwrap().0;
            ComboBox::from_id_salt("sample-type")
                .width(97.)
                .selected_text(active)
                .show_ui(ui, |ui| {
                    for &(label, kind) in TYPES {
                        ui.selectable_value(&mut format.kind, kind, label);
                    }
                });
            if format.width() > 1 {
                ui.selectable_value(&mut format.big, false, "LE")
                    .on_hover_text("Little endian");
                ui.selectable_value(&mut format.big, true, "BE")
                    .on_hover_text("Big endian");
            }
            if format.chart == Chart::Digital && !matches!(format.kind, Float(_)) {
                ui.label(tr("Bit"));
                let high = (format.width() * 8 - 1) as u8;
                ui.add(DragValue::new(&mut format.bit).range(0..=high));
            }
            ComboBox::from_id_salt("sample-count")
                .width(76.)
                .selected_text(size.to_string())
                .show_ui(ui, |ui| {
                    for n in [64, 256, 1024, 4096] {
                        ui.selectable_value(size, n, n.to_string());
                    }
                });
            ui.label(small(tr("par page")));
            if format.chart == Chart::Scatter {
                ui.label(small("X₀, Y₀, X₁, Y₁, …"));
            }
        });
        let count = format.count(range)?;
        let pages = count.div_ceil(*size);
        if before.format != *format || before.size != *size {
            let old = (before.page - 1).saturating_mul(before.size * before.format.stride());
            let offset = selection
                .filter(|r| range.contains(&r.start))
                .map_or(old, |s| s.start - range.start);
            *page = 1 + offset / format.stride() / *size;
        }
        *page = (*page).clamp(1, pages);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(*page > 1, Button::new("◀")).clicked() {
                *page -= 1;
            }
            ui.label(tr("Page"));
            ui.add(DragValue::new(page).range(1..=pages));
            ui.label(format!("/ {pages}"));
            if ui.add_enabled(*page < pages, Button::new("▶")).clicked() {
                *page += 1;
            }
            ui.label(small(format!(
                "{count} {}",
                if format.chart == Chart::Scatter {
                    tr("points")
                } else {
                    tr("valeurs")
                }
            )));
        });
        Ok(())
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: &Range<u64>,
        base: Base,
        selection: Option<&Range<u64>>,
    ) -> Option<Range<u64>> {
        if let Err(message) = self.options(ui, range, selection) {
            ui.colored_label(colors().warning, message);
            return None;
        }
        let changed = self
            .cache
            .as_ref()
            .is_none_or(|(key, _)| *key != self.settings);
        if changed {
            self.cache = Some((self.settings, Samples::load(source, range, self.settings)));
        }
        match &self.cache.as_ref()?.1 {
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                None
            }
            Ok(samples) if samples.format.chart == Chart::Table => {
                samples.table(ui, base, selection, changed)
            }
            Ok(samples) => samples.plot(ui, base, selection),
        }
    }
}

#[cfg(test)]
mod tests;
