use crate::interface::say;
use crate::interface::{Language, tr};
mod fraction;
mod instruction;
mod text;
mod time;
use crate::{dialog::Dialog, tab::Tab, theme::*};
use eframe::egui::*;
use hexaforge_editor::inspector::{Kind, TYPES};
use hexaforge_models::Model;
use std::{borrow::Cow, collections::HashSet, io};

/// Displayed name of a row. The French one is the key of the saved order and hidden rows.
fn title(name: &str) -> Cow<'_, str> {
    if Language::current() == Language::Fr {
        return name.into();
    }
    if let Some(encoding) = name.strip_prefix("Car. ") {
        return say!("Car. {encoding}" => "Char. {encoding}").into();
    }
    match (tr(name), name.strip_prefix("Texte ")) {
        (same, Some(encoding)) if same == name => {
            say!("Texte {encoding}" => "{encoding} text").into()
        }
        (text, _) => text.into(),
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Group {
    #[default]
    All,
    Numbers,
    Dates,
    Text,
    Other,
    Instruction,
    Model,
}
impl Group {
    fn label(self) -> &'static str {
        match self {
            Self::All => tr("Tout"),
            Self::Numbers => tr("Nombres"),
            Self::Dates => "Dates",
            Self::Text => tr("Texte"),
            Self::Other => "Formats",
            Self::Instruction => "Instruction",
            Self::Model => tr("Modèle"),
        }
    }
}
/// Sections of the complete view, in order.
const ALL: [Group; 4] = [Group::Numbers, Group::Other, Group::Text, Group::Dates];
#[derive(Default, Clone, Copy)]
pub struct Transform {
    complement: bool,
    reverse: bool,
}
impl Transform {
    pub fn byte(self, mut v: u8) -> u8 {
        if self.complement {
            v = !v;
        }
        if self.reverse {
            v = v.reverse_bits();
        }
        v
    }
    pub fn apply(self, bytes: &mut [u8]) {
        for v in bytes {
            *v = self.byte(*v);
        }
    }
}
pub struct Inspector {
    group: Group,
    instruction: instruction::Preview,
    radix: u32,
    transform: Transform,
    match_width: bool,
    hidden: HashSet<String>,
    order: Vec<String>,
    date: String,
    encoding: String,
    total: u8,
    fractional: u8,
    signed: bool,
}
impl Default for Inspector {
    fn default() -> Self {
        Self {
            group: Group::All,
            instruction: Default::default(),
            radix: 10,
            transform: Default::default(),
            match_width: false,
            hidden: Default::default(),
            order: Vec::new(),
            date: String::new(),
            encoding: "windows-1252".into(),
            total: 16,
            fractional: 8,
            signed: true,
        }
    }
}
#[derive(Clone)]
struct Row {
    group: Group,
    color: Option<Color32>,
    field_big: bool,
    writer: Option<std::sync::Arc<hexaforge_models::language::Writer>>,
    raw_integer: Option<i128>,
    name: String,
    value: Option<String>,
    width: usize,
    kind: Option<Kind>,
    address: Option<u64>,
    field: Option<std::ops::Range<u64>>,
}
impl Row {
    fn new(name: &str, width: usize, value: Option<String>) -> Self {
        Self {
            group: Group::All,
            color: None,
            name: name.to_string(),
            field_big: false,
            writer: None,
            raw_integer: None,
            value,
            width,
            kind: None,
            address: None,
            field: None,
        }
    }
    fn color(name: &str, width: usize, rgba: Option<[u8; 4]>) -> Self {
        let value = rgba.map(|[r, g, b, a]| {
            if width == 4 {
                format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
            } else {
                format!("#{r:02X}{g:02X}{b:02X}")
            }
        });
        let mut row = Self::new(name, width, value);
        row.color = rgba.map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a));
        row
    }
    fn number(name: &str, kind: Kind, data: &[u8], big: bool, radix: u32) -> Self {
        let width = kind.width(data);
        let mut row = Self::new(name, width, kind.decode(data, big));
        row.kind = Some(kind);
        if matches!(kind, Kind::Uint(_) | Kind::Int(_) | Kind::Hex) {
            row.address = raw(data, width, big);
            if radix != 10
                && kind != Kind::Hex
                && let Some(n) = row.value.as_ref().and_then(|v| v.parse::<i128>().ok())
            {
                let sign = if n < 0 { "-" } else { "" };
                let mag = n.unsigned_abs();
                row.value = Some(if radix == 16 {
                    format!("{sign}0x{mag:0w$X}", w = width * 2)
                } else {
                    format!("{sign}0o{mag:o}")
                });
            }
        }
        row
    }
}
fn raw(data: &[u8], n: usize, big: bool) -> Option<u64> {
    if !(1..=8).contains(&n) {
        return None;
    }
    let mut b = [0u8; 8];
    b[..n].copy_from_slice(data.get(..n)?);
    if big {
        b[..n].reverse();
    }
    Some(u64::from_le_bytes(b))
}
fn numbers(data: &[u8], big: bool, radix: u32) -> Vec<Row> {
    let mut rows = TYPES
        .iter()
        .map(|&(name, kind)| Row::number(name, kind, data, big, radix))
        .collect::<Vec<_>>();
    for &(name, kind) in &[
        ("UInt24", Kind::Uint(3)),
        ("Int24", Kind::Int(3)),
        ("UInt48", Kind::Uint(6)),
        ("Int48", Kind::Int(6)),
    ] {
        rows.push(Row::number(name, kind, data, big, radix));
    }
    rows
}
fn other(data: &[u8], big: bool, inspector: &Inspector) -> Vec<Row> {
    let mut rows = vec![
        Row::new("GUID", 16, time::guid(data, big)),
        Row::new(
            "Booléen",
            1,
            data.first().map(|b| {
                if *b == 0 {
                    tr("Faux").into()
                } else {
                    tr("Vrai").into()
                }
            }),
        ),
        Row::new(
            "BFloat16",
            2,
            raw(data, 2, big).map(|v| format!("{:?}", f32::from_bits((v as u32) << 16))),
        ),
        Row::new("FP24", 3, raw(data, 3, big).map(fraction::fp24)),
        Row::new("Long double", 10, fraction::extended(data, big)),
        Row::new(
            "Virgule fixe",
            inspector.total.div_ceil(8) as usize,
            fraction::fixed(
                data,
                big,
                inspector.total,
                inspector.fractional,
                inspector.signed,
            ),
        ),
        Row::color(
            "RGB565",
            2,
            raw(data, 2, big).map(|v| {
                let r = ((v >> 11) * 255 + 15) / 31;
                let g = (((v >> 5) & 63) * 255 + 31) / 63;
                let b = ((v & 31) * 255 + 15) / 31;
                [r as u8, g as u8, b as u8, 255]
            }),
        ),
        Row::color(
            "RGBA8",
            4,
            raw(data, 4, true).map(|v| (v as u32).to_be_bytes()),
        ),
    ];
    for signed in [false, true] {
        let value = leb128(data, signed);
        rows.push(Row::new(
            if signed { "SLEB128" } else { "ULEB128" },
            value.map_or(0, |(n, _)| n),
            value.map(|(_, v)| v.to_string()),
        ));
    }
    rows
}
fn leb128(data: &[u8], signed: bool) -> Option<(usize, i128)> {
    let mut value = 0i128;
    for (i, &byte) in data.iter().take(10).enumerate() {
        value |= i128::from(byte & 127) << (7 * i);
        if byte & 128 == 0 {
            if signed && byte & 64 != 0 {
                value |= (-1i128) << (7 * (i + 1));
            }
            if signed {
                i64::try_from(value).ok()?;
            } else {
                u64::try_from(value).ok()?;
            }
            return Some((i + 1, value));
        }
    }
    None
}
fn fields(t: &mut Tab, at: u64) -> Vec<Row> {
    t.structure.refresh(&t.doc);
    let Some(report) = t.structure.report() else {
        return vec![];
    };
    let mut parent = &report.root;
    while let Some(node) = parent
        .children
        .iter()
        .find(|f| !f.children.is_empty() && f.covers(at))
    {
        parent = node;
    }
    parent
        .children
        .iter()
        .filter(|f| f.children.is_empty() && !f.value.is_empty())
        .map(|f| {
            let mut row = Row::new(
                f.label(),
                (f.range.end - f.range.start) as usize,
                Some(f.value.clone()),
            );
            row.field = Some(f.range.clone());
            row.kind = f.kind;
            row.writer = f.writer().cloned();
            if row.writer.is_none() {
                row.raw_integer = f.integer;
            }
            row.field_big = f.big;
            row
        })
        .collect()
}
impl Inspector {
    fn encoding_field(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.encoding)
                .desired_width(123.)
                .hint_text(tr("Encodage")),
        )
        .on_hover_text(tr(
            "Nom de l’encodage personnalisé, par exemple windows-1252 ou Shift_JIS",
        ));
        if encoding_rs::Encoding::for_label(self.encoding.trim().as_bytes()).is_none() {
            ui.colored_label(colors().warning, tr("Encodage inconnu"));
        }
    }
    fn date_field(&mut self, ui: &mut Ui) {
        ui.add(
            TextEdit::singleline(&mut self.date)
                .desired_width(128.)
                .hint_text("%F %T"),
        )
        .on_hover_text(tr(
            "Format de date et heure. Les temps Unix et FILETIME sont affichés en UTC.",
        ));
        if !time::valid(&self.date) {
            ui.colored_label(colors().warning, tr("Format de date invalide"));
        }
    }
    fn fixed_fields(&mut self, ui: &mut Ui) {
        ui.add(slider(Slider::new(&mut self.total, 1..=64).text("Bits")));
        self.fractional = self.fractional.min(self.total - 1);
        ui.add(slider(
            Slider::new(&mut self.fractional, 0..=self.total - 1).text("Fraction"),
        ));
        ui.checkbox(&mut self.signed, tr("Signé"));
    }
    fn options(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.transform.complement, tr("Inverser les bits"));
        ui.checkbox(
            &mut self.transform.reverse,
            tr("Renverser l’ordre des bits par octet"),
        );
        ui.checkbox(&mut self.match_width, tr("Même taille que la sélection"));
        if self.group == Group::All {
            ui.separator();
            ui.label(tr("Encodage"));
            self.encoding_field(ui);
            ui.label(tr("Format des dates"));
            self.date_field(ui);
            ui.label(tr("Virgule fixe"));
            self.fixed_fields(ui);
        }
        ui.separator();
        if ui
            .add_enabled(
                !self.hidden.is_empty(),
                Button::new(tr("Rétablir les lignes masquées")),
            )
            .clicked()
        {
            self.hidden.clear();
        }
        if ui.button(tr("Réinitialiser l’inspecteur")).clicked() {
            *self = Default::default();
            ui.close();
        }
    }
    fn section(&self, group: Group, data: &[u8], big: bool) -> Vec<Row> {
        match group {
            Group::Numbers => numbers(data, big, self.radix),
            Group::Other => other(data, big, self),
            Group::Text => text::rows(data, &self.encoding),
            Group::Dates => time::rows(data, big, &self.date),
            Group::All | Group::Instruction | Group::Model => Vec::new(),
        }
    }
    fn sort(&mut self, rows: &mut Vec<Row>, selected: Option<u64>) {
        if self.match_width
            && let Some(width) = selected
        {
            rows.retain(|row| row.width as u64 == width);
        }
        rows.retain(|row| !self.hidden.contains(&row.name));
        for row in rows.iter() {
            if !self.order.contains(&row.name) {
                self.order.push(row.name.clone());
            }
        }
        rows.sort_by_key(|r| self.order.iter().position(|name| name == &r.name));
    }
    fn move_row(&mut self, current: &str, other: &str) {
        if let (Some(a), Some(b)) = (
            self.order.iter().position(|s| s == current),
            self.order.iter().position(|s| s == other),
        ) {
            self.order.swap(a, b);
        }
    }
}
/// Starts reached from `start` by blocks of `step` bytes: first, previous,
/// next and last.
fn steps(start: u64, step: u64, len: u64) -> [Option<u64>; 4] {
    let fits = |at: &u64| *at != start && at.checked_add(step).is_some_and(|end| end <= len);
    let last = start + (len.saturating_sub(start) / step).saturating_sub(1) * step;
    [
        Some(start % step).filter(fits),
        start.checked_sub(step).filter(fits),
        start.checked_add(step).filter(fits),
        Some(last).filter(fits),
    ]
}
fn navigation(ui: &mut Ui, tab: &mut Tab) {
    let len = tab.doc.len();
    let selection = tab.cursor.selection(len);
    let at = tab.cursor.selected_or_byte(len);
    let step = (at.end - at.start).max(1);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.;
        let width = (ui.available_width() - 12.) / 4.;
        for ((label, tip), target) in [
            ("«", "Premier bloc de même taille"),
            ("‹", "Bloc précédent de même taille"),
            ("›", "Bloc suivant de même taille"),
            ("»", "Dernier bloc de même taille"),
        ]
        .into_iter()
        .zip(steps(at.start, step, len))
        {
            if ui
                .add_enabled(
                    target.is_some(),
                    Button::new(label).min_size(vec2(width, 0.)),
                )
                .on_hover_text(say!("{} · {step} o" => "{} · {step} B", tr(tip)))
                .clicked()
                && let Some(target) = target
            {
                if selection.is_some() {
                    tab.cursor.select(target..target + step);
                } else {
                    tab.cursor.go(target, false, len);
                }
                tab.reason = Some(tr("Inspecteur"));
            }
        }
    });
}
pub fn show(ui: &mut Ui, tab: &mut Tab) -> io::Result<Option<Dialog>> {
    let pos = tab.cursor.selected_or_byte(tab.doc.len()).start;
    let cells = tab
        .doc
        .snapshot()
        .inspect(pos..pos.saturating_add(96).min(tab.doc.len()))?;
    let mut data: Vec<_> = cells.iter().map_while(|c| c.byte()).collect();
    if let Some(reason) = cells.first().and_then(|v| v.missing()) {
        ui.colored_label(colors().warning, reason.label());
    }
    let editable = tab.doc.capabilities().overwrite && tab.save.is_none();
    let mut edit = None;
    ui.add_space(7.);
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr("Inspecteur")).size(17.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(mono(
                format!("0x{:08X}", tab.base.display(pos)),
                colors().accent,
            ));
        });
    });
    ui.add_space(3.);
    navigation(ui, tab);
    let config = &mut tab.inspection;
    ui.add_space(3.);
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut tab.big, false, "Little endian");
        ui.selectable_value(&mut tab.big, true, "Big endian");
        let b = ui.button("Options");
        Popup::menu(&b)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| config.options(ui));
    });
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_id_salt("interpretations")
            .width(111.)
            .selected_text(config.group.label())
            .show_ui(ui, |ui| {
                for group in [
                    Group::All,
                    Group::Numbers,
                    Group::Dates,
                    Group::Text,
                    Group::Other,
                    Group::Instruction,
                    Group::Model,
                ] {
                    ui.selectable_value(&mut config.group, group, group.label());
                }
            });
        match config.group {
            Group::All | Group::Numbers => {
                for (base, label) in [(10, tr("Déc")), (16, "Hex"), (8, "Oct")] {
                    ui.selectable_value(&mut config.radix, base, label);
                }
            }
            Group::Text => config.encoding_field(ui),
            Group::Dates => config.date_field(ui),
            Group::Model => {
                let mut model = tab.structure.current_model();
                ComboBox::from_id_salt("inspect-model")
                    .width(126.)
                    .selected_text(model.label())
                    .show_ui(ui, |ui| {
                        for m in Model::OPTIONS {
                            ui.selectable_value(&mut model, m, m.label());
                        }
                    });
                tab.structure.set_model(model);
            }
            Group::Instruction => {
                ui.selectable_value(&mut config.instruction.att, false, "Intel");
                ui.selectable_value(&mut config.instruction.att, true, "AT&T");
            }
            Group::Other => {
                let b = ui.button(say!(
                    "Fixe {}.{}" => "Fixed {}.{}",
                    config.total - config.fractional,
                    config.fractional
                ));
                Popup::menu(&b)
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| {
                        ui.label(tr("Virgule fixe"));
                        config.fixed_fields(ui);
                    });
            }
        }
    });
    let group = config.group;
    let transform = if group == Group::Model {
        Transform::default()
    } else {
        config.transform
    };
    transform.apply(&mut data);
    if transform.complement || transform.reverse || config.match_width {
        ui.horizontal_wrapped(|ui| {
            if transform.complement {
                ui.colored_label(colors().warning, tr("Bits inversés"));
            }
            if transform.reverse {
                ui.colored_label(colors().warning, tr("Ordre inversé"));
            }
            if config.match_width {
                ui.colored_label(colors().accent, tr("Taille filtrée"));
            }
        });
    }
    let selected = tab.cursor.selection(tab.doc.len()).map(|r| r.end - r.start);
    let shown = [group];
    let sections = if group == Group::All {
        &ALL[..]
    } else {
        &shown[..]
    };
    let mut rows = Vec::new();
    for &section in sections {
        let config = &mut tab.inspection;
        let mut part = match section {
            Group::Instruction => config
                .instruction
                .rows(&data, tab.base.display(pos), tab.big),
            Group::Model => fields(tab, pos),
            _ => config.section(section, &data, tab.big),
        };
        if group == Group::All {
            // The text section shows the same string without its limits.
            part.retain(|row| row.name != "UTF-8");
        }
        tab.inspection.sort(&mut part, selected);
        for row in &mut part {
            row.group = section;
        }
        rows.append(&mut part);
    }
    ui.add_space(4.);
    ui.separator();
    ScrollArea::vertical()
        .id_salt(("inspector", group as u8))
        .show(ui, |ui| -> io::Result<()> {
            ui.horizontal(|ui| {
                ui.label(small("BITS"));
                if let Some(value) = data.first() {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(mono(format!("0x{value:02X}"), colors().value));
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.;
                let w = (ui.available_width() - 25.) / 8.;
                for i in (0..8).rev() {
                    if i == 3 {
                        ui.add_space(4.);
                    }
                    let bit = data.first().map(|b| b >> i & 1);
                    let on = bit == Some(1);
                    let text = bit.map_or_else(|| "–".into(), |v| v.to_string());
                    let b = Button::new(mono(
                        text,
                        if on { colors().accent } else { colors().muted },
                    ))
                    .fill(if on {
                        colors().selection
                    } else {
                        colors().surface
                    })
                    .min_size(vec2(w, 27.));
                    if ui
                        .add_enabled(editable && bit.is_some(), b)
                        .on_hover_text(say!("Inverser le bit {i}" => "Flip bit {i}"))
                        .clicked()
                    {
                        tab.doc.replace(
                            pos..pos + 1,
                            vec![transform.byte(data[0] ^ (1 << i))],
                            "Inversion d’un bit",
                        )?;
                        tab.cursor.go(pos, false, tab.doc.len());
                    }
                }
                Ok::<_, io::Error>(())
            })
            .inner?;
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.label(small(if group==Group::Instruction{"ARCHITECTURE"}else{"TYPE"}));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(small(if group==Group::Instruction{"INSTRUCTION"}else{tr("VALEUR")}));
                });
            });
            if rows.is_empty() {
                ui.label(small(if group == Group::Model {
                    tr("Aucun champ à cette adresse avec le modèle choisi.")
                } else {
                    tr("Aucune ligne visible. Vérifiez le filtre ou les lignes masquées.")
                }));
            }
            ui.spacing_mut().item_spacing.y = 0.;
            for (i, row) in rows.iter().enumerate() {
                if group == Group::All && (i == 0 || rows[i - 1].group != row.group) {
                    ui.add_space(if i == 0 { 2. } else { 9. });
                    ui.label(small(row.group.label().to_uppercase()));
                    ui.add_space(2.);
                }
                let wide = group==Group::Instruction || row.name.chars().count() > 16
                    || row.value.as_ref().is_some_and(|s| s.chars().count() > 25);
                let (r, response) = ui.allocate_exact_size(
                    vec2(
                        ui.available_width(),
                        if wide {
                            12. + ui_size() + value_size()
                        } else {
                            8. + ui_size().max(value_size())
                        },
                    ),
                    Sense::click(),
                );
                let p = ui.painter_at(r);
                let active = row.field.as_ref().is_some_and(|r| r.contains(&pos));
                if response.hovered() || i % 2 == 0 || active {
                    p.rect_filled(
                        r,
                        3.,
                        if active {
                            colors().selection
                        } else if response.hovered() {
                            colors().border
                        } else {
                            colors().surface
                        },
                    );
                }
                let y = if wide { r.top() + 10. } else { r.center().y };
                let name = p.text(
                    pos2(r.left() + 6., y),
                    Align2::LEFT_CENTER,
                    title(&row.name),
                    FontId::proportional(ui_size()),
                    colors().muted,
                );
                if group==Group::Instruction && row.width!=0{
                    let bytes=crate::tab::hex_string(&data[..row.width.min(5)]);
                    let suffix=if row.width>5{"…"}else{""};
                    p.text(pos2(r.right()-7.,y),Align2::RIGHT_CENTER,say!("{bytes}{suffix}  ·  {} o" => "{bytes}{suffix}  ·  {} B",row.width),FontId::monospace(11.),colors().value);
                }
                let value = row.value.as_deref().unwrap_or("—");
                let mut clip = r.shrink(5.);
                if !wide {
                    clip.min.x = name.right() + 8.;
                }
                let fit = (clip.width() - 3.) / (value.chars().count().max(1) as f32 * 0.62);
                let font = FontId::monospace(fit.clamp(10., value_size()));
                let text = p.with_clip_rect(clip.intersect(p.clip_rect())).text(
                    pos2(
                        r.right() - 7.,
                        if wide { r.bottom() - 10. } else { r.center().y },
                    ),
                    Align2::RIGHT_CENTER,
                    value,
                    font,
                    if row.value.is_some() {
                        colors().text
                    } else {
                        colors().muted
                    },
                );
                if let Some(color) = row.color {
                    let swatch = Rect::from_center_size(
                        pos2(text.left() - 22., text.center().y),
                        vec2(28., text.height().min(r.height() - 6.)),
                    );
                    // Two shades behind a translucent colour.
                    let (left, right) = swatch.split_left_right_at_fraction(0.5);
                    p.rect_filled(left, 0., Color32::from_gray(150));
                    p.rect_filled(right, 0., Color32::from_gray(90));
                    p.rect_filled(swatch, 0., color);
                    p.rect_stroke(swatch, 0., (1., colors().control()), StrokeKind::Inside);
                }
                response.context_menu(|ui| {
                    if let Some(value) = &row.value
                        && ui.button(tr("Copier la valeur")).clicked()
                    {
                        ui.ctx().copy_text(value.clone());
                        ui.close();
                    }
                    if group==Group::Instruction && row.width>0 && ui.button(tr("Sélectionner l’instruction")).clicked(){
                        tab.cursor.select(pos..pos+row.width as u64);
                        tab.reason=Some("Instruction");
                        ui.close();
                    }
                    if row.group != Group::Instruction
                        && row.field.is_none()
                        && row.value.is_some()
                        && row.width > 0
                        && ui.button(tr("Sélectionner ces octets")).clicked()
                    {
                        tab.cursor.select(pos..pos + row.width as u64);
                        tab.reason = Some(tr("Inspecteur"));
                        ui.close();
                    }
                    if let Some(range) = &row.field
                        && ui.button(tr("Sélectionner le champ")).clicked()
                    {
                        tab.cursor.select(range.clone());
                        tab.reason = Some("Champ du modèle");
                        ui.close();
                    }
                    if let Some(v) = row.address {
                        for (label, dest) in [
                            (tr("Suivre cette adresse"), Some(v.wrapping_sub(tab.base.0))),
                            (
                                tr("Aller à ce secteur"),
                                tab.nav.sector_size().ok().and_then(|s| v.checked_mul(s)),
                            ),
                        ] {
                            if ui
                                .add_enabled(
                                    dest.is_some_and(|p| p < tab.doc.len()),
                                    Button::new(label),
                                )
                                .clicked()
                            {
                                tab.cursor.go(dest.unwrap(), false, tab.doc.len());
                                tab.reason = Some(tr("Inspecteur"));
                                ui.close();
                            }
                        }
                    }
                    ui.separator();
                    for (offset, label) in [(-1, tr("Monter")), (1, tr("Descendre"))] {
                        let other = i.checked_add_signed(offset).and_then(|j| rows.get(j)).filter(|other| other.group == row.group);
                        if ui
                            .add_enabled(other.is_some(), Button::new(label))
                            .clicked()
                        {
                            tab.inspection.move_row(&row.name, &other.unwrap().name);
                            ui.close();
                        }
                    }
                    if ui.button(tr("Masquer cette ligne")).clicked() {
                        tab.inspection.hidden.insert(row.name.clone());
                        ui.close();
                    }
                });
                if let Some(value) = &row.value {
                    if response.double_clicked()
                        && editable
                        && let Some(kind) = row.kind
                    {
                        edit = Some(Dialog::Edit {
                            writer:row.writer.clone().map(|w|(w,tab.doc.revision())),
                            name: row.name.clone(),
                            big: if group == Group::Model {
                                row.field_big
                            } else {
                                tab.big
                            },
                            kind,
                            pos: row.field.as_ref().map_or(pos, |r| r.start),
                            width: row.width,
                            value: row.raw_integer.map_or_else(||value.clone(),|v| v.to_string()),
                            transform,
                        });
                    } else if response.clicked() {
                        ui.ctx().copy_text(value.clone());
                    }
                    response
                        .on_hover_text(say!("{}    ·    {} o\n{value}" => "{}    ·    {} B\n{value}", title(&row.name), row.width));
                } else {
                    response.on_hover_text(tr("Valeur indisponible ou incomplète"));
                }
            }
            ui.add_space(10.);
            if group==Group::Instruction{
                ui.label(small(tr("Une instruction par architecture. L’ordre des octets s’applique à ARM et Thumb. Le x86 utilise le petit-boutiste.")));
            }
            ui.label(small(tr("Clic pour copier  ·  Clic droit pour les actions")));
            if editable && rows.iter().any(|r| r.kind.is_some()) {
                ui.label(small(tr("Double-clic sur une valeur modifiable pour l’éditer")));
            }
            Ok(())
        })
        .inner?;
    Ok(edit)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integer_bases_round_trip_all_widths_and_bit_transforms() {
        let bytes = [0x88, 0xc0, 0x2b, 0x8c, 0x85, 0xf5, 0xd1, 0x91];
        for big in [true, false] {
            for reverse in [true, false] {
                for complement in [true, false] {
                    let transform = Transform {
                        reverse,
                        complement,
                    };
                    let mut data = bytes;
                    transform.apply(&mut data);
                    for radix in [8, 10, 16] {
                        for row in numbers(&data, big, radix) {
                            if let Some(kind @ (Kind::Int(_) | Kind::Uint(_))) = row.kind {
                                let mut value =
                                    kind.encode(&row.value.unwrap(), row.width, big).unwrap();
                                transform.apply(&mut value);
                                assert_eq!(value, bytes[..row.width]);
                            }
                        }
                    }
                }
            }
        }
        assert!(Kind::Int(1).encode("-0x81", 1, false).is_err());
    }
    #[test]
    fn complete_view_has_unique_names_and_every_byte_order() {
        let settings = Inspector::default();
        assert!(settings.group == Group::All);
        let data: Vec<_> = (0x41..0x71).collect();
        let rows: Vec<_> = ALL
            .iter()
            .flat_map(|&g| settings.section(g, &data, false))
            .collect();
        let names: HashSet<_> = rows.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names.len(), rows.len());
        for name in [
            "Int48",
            "Long double",
            "Texte UTF-16 BE",
            "Car. UTF-32 LE",
            "DOS",
        ] {
            assert!(names.contains(name), "{name}");
        }
        let color = rows.iter().find(|r| r.name == "RGBA8").unwrap();
        assert_eq!(color.value.as_deref(), Some("#41424344"));
        assert_eq!(
            color.color,
            Some(Color32::from_rgba_unmultiplied(0x41, 0x42, 0x43, 0x44))
        );
    }
    #[test]
    fn navigation_keeps_the_block_size_and_stays_in_the_document() {
        assert_eq!(steps(6, 4, 17), [Some(2), Some(2), Some(10), Some(10)]);
        assert_eq!(steps(0, 4, 8), [None, None, Some(4), Some(4)]);
        assert_eq!(steps(4, 4, 8), [Some(0), Some(0), None, None]);
        assert_eq!(steps(0, 1, 0), [None; 4]);
        assert_eq!(steps(2, 4, 6), [None; 4]);
    }
    #[test]
    fn variable_lengths_and_filtered_rows() {
        assert_eq!(leb128(&[0xe5, 0x8e, 0x26], false), Some((3, 624485)));
        assert_eq!(leb128(&[0x9b, 0xf1, 0x59], true), Some((3, -624485)));
        assert_eq!(leb128(&[0xff; 11], false), None);
        assert_eq!(leb128(&[0x80], true), None);
        let mut settings = Inspector {
            match_width: true,
            ..Default::default()
        };
        let mut rows = numbers(&[0; 16], false, 10);
        settings.sort(&mut rows, Some(3));
        assert_eq!(rows.len(), 2);
        settings.move_row("Int24", "UInt24");
        settings.sort(&mut rows, Some(3));
        assert_eq!(rows[0].name, "Int24");
        settings.hidden.insert("Int24".into());
        settings.sort(&mut rows, Some(3));
        assert_eq!(rows.len(), 1);
    }
    #[test]
    fn model_rows_update_after_edit() -> io::Result<()> {
        let mut bytes = vec![0; 58];
        bytes[..2].copy_from_slice(b"BM");
        bytes[2] = 58;
        bytes[10] = 54;
        bytes[14] = 40;
        bytes[18] = 1;
        bytes[22] = 1;
        let mut t = Tab::default();
        t.doc.replace(0..0, bytes, "Document")?;
        let width = |t: &mut Tab| {
            fields(t, 18)
                .into_iter()
                .find(|f| f.field == Some(18..22))
                .unwrap()
                .value
                .unwrap()
        };
        assert_eq!(width(&mut t), "1");
        t.doc.replace(18..19, vec![2], "Largeur")?;
        assert_eq!(width(&mut t), "2");
        t.structure.set_model(Model::Wave);
        assert!(fields(&mut t, 18).is_empty());
        Ok(())
    }
}
