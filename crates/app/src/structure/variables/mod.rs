mod table;
#[cfg(test)]
mod tests;

use super::*;
use crate::{App, addressing::Base, timeline::TabId};
use hexaforge_models::language::LocalValue;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Format {
    #[default]
    Native,
    Decimal,
    Hex,
    Octal,
    Binary,
}

impl Format {
    fn number(self, value: i128) -> String {
        let magnitude = value.unsigned_abs();
        let sign = if value < 0 { "-" } else { "" };
        match self {
            Self::Native | Self::Decimal => value.to_string(),
            Self::Hex => format!("{sign}0x{magnitude:X}"),
            Self::Octal => format!("{sign}0o{magnitude:o}"),
            Self::Binary => format!("{sign}0b{magnitude:b}"),
        }
    }
}

#[derive(Clone, Copy)]
enum Row<'a> {
    Local(&'a LocalValue),
    Field(&'a Field),
}
impl<'a> Row<'a> {
    fn path(self) -> &'a str {
        match self {
            Self::Local(v) => &v.path,
            Self::Field(v) => &v.path,
        }
    }
    fn ty(self) -> &'a str {
        match self {
            Self::Local(v) => &v.ty,
            Self::Field(v) => &v.type_name,
        }
    }
    fn integer(self) -> Option<i128> {
        match self {
            Self::Local(v) => v.text.is_none().then_some(v.value),
            Self::Field(v) => v.integer,
        }
    }
    fn value(self, format: Format) -> String {
        if let Self::Local(v) = self
            && let Some(text) = &v.text
        {
            return text.clone();
        }
        if let Self::Field(f) = self
            && (format == Format::Native || f.integer.is_none())
        {
            return f.value.clone();
        }
        self.integer().map(|n| format.number(n)).unwrap_or_default()
    }
    fn line(self) -> Option<usize> {
        match self {
            Self::Local(v) => Some(v.line),
            Self::Field(v) => v.line,
        }
    }
    fn definition(self, report: &Report) -> Option<usize> {
        let ty = self.ty().split(['[', ':']).next()?.trim();
        report.variables.definitions.get(ty).copied()
    }
    fn field(self) -> Option<&'a Field> {
        match self {
            Self::Field(v) => Some(v),
            _ => None,
        }
    }
    fn destination(self, tab: &Tab, sector: bool) -> Option<u64> {
        let n = u64::try_from(self.integer()?).ok()?;
        let offset = if sector {
            n.checked_mul(tab.nav.sector_size().ok()?)?
        } else {
            n.wrapping_sub(tab.base.0)
        };
        (offset < tab.doc.len()
            && tab
                .doc
                .snapshot()
                .mapped_ranges(offset..offset + 1)
                .is_ok_and(|r| !r.is_empty()))
        .then_some(offset)
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Scope {
    #[default]
    All,
    Local,
    Fields,
}
#[derive(Default)]
pub(crate) struct Viewer {
    target: Option<TabId>,
    detached: Option<crate::secondary::Placement>,
    query: String,
    scope: Scope,
    format: Format,
    hidden: [bool; 6],
    selected: usize,
}
enum Jump {
    Source(usize),
    Range(Range<u64>),
    Offset(u64),
}

impl Viewer {
    fn rows<'a>(&self, report: &'a Report) -> Vec<Row<'a>> {
        let mut rows = vec![];
        if self.scope != Scope::Fields {
            rows.extend(report.variables.locals.iter().map(Row::Local));
        }
        if self.scope != Scope::Local {
            fn walk<'a>(parent: &'a Field, rows: &mut Vec<Row<'a>>) {
                for field in &parent.children {
                    rows.push(Row::Field(field));
                    walk(field, rows);
                }
            }
            walk(&report.root, &mut rows);
        }
        let query = self.query.trim().to_lowercase();
        if !query.is_empty() {
            rows.retain(|r| {
                r.path().to_lowercase().contains(&query)
                    || r.ty().to_lowercase().contains(&query)
                    || r.value(self.format).to_lowercase().contains(&query)
            });
        }
        rows
    }
    fn actions(&self, ui: &mut Ui, tab: &Tab, report: &Report, row: Row<'_>) -> Option<Jump> {
        let mut jump = None;
        ui.horizontal_wrapped(|ui| {
            let links = tab.structure.origin.is_some();
            for (name, line) in [
                ("Déclaration", row.line()),
                ("Définition du type", row.definition(report)),
            ] {
                if ui
                    .add_enabled(links && line.is_some(), Button::new(name))
                    .clicked()
                    && let Some(n) = line
                {
                    jump = Some(Jump::Source(n));
                }
            }
            for (name, sector) in [
                ("Suivre cette adresse", false),
                ("Aller à ce secteur", true),
            ] {
                let target = row.destination(tab, sector);
                let hint = target
                    .map(|p| format!("0x{:X}", tab.base.display(p)))
                    .unwrap_or_else(|| "La valeur ne désigne aucun octet du document".into());
                if ui
                    .add_enabled(target.is_some(), Button::new(name))
                    .on_hover_text(hint)
                    .clicked()
                    && let Some(offset) = target
                {
                    jump = Some(Jump::Offset(offset));
                }
            }
            if ui.button("Copier la valeur").clicked() {
                ui.ctx().copy_text(row.value(self.format));
            }
        });
        jump
    }
    fn draw(&mut self, ui: &mut Ui, tab: &Tab) -> Option<Jump> {
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(tab.title(), colors().accent));
            if self.detached.is_some() && ui.button(crate::interface::tr("Rattacher")).clicked() {
                self.detached = None;
                ui.ctx().request_repaint_of(ViewportId::ROOT);
            }
            if ui.button("Fermer").clicked() {
                self.target = None;
            }
        });
        let Some(report) = tab.structure.snapshot(tab.doc.revision()) else {
            ui.label("Les résultats ont changé. Appliquez de nouveau le modèle.");
            return None;
        };
        self.controls(ui);
        let rows = self.rows(&report);
        if self.selected >= rows.len() {
            self.selected = 0;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(small(format!(
                "{} lignes · {} variables locales dans le modèle",
                rows.len(),
                report.variables.locals.len()
            )));
            if let Some(row) = rows.get(self.selected) {
                ui.separator();
                ui.add(Label::new(mono(row.path(), colors().value)).truncate())
                    .on_hover_text(row.path());
            }
        });
        let row = rows.get(self.selected).copied()?;
        let action = self.actions(ui, tab, &report, row);
        ui.separator();
        self.table(ui, &rows, &report, tab.base).or(action)
    }
}

impl App {
    pub(crate) fn variable_window(&mut self, ctx: &Context, enabled: bool) {
        let t = &mut self.tabs[self.active];
        let viewer = &mut self.variables;
        if std::mem::take(&mut t.structure.variables_requested) {
            viewer.target = Some(t.id);
            viewer.detached = crate::secondary::initial_tool(ctx, vec2(880., 520.));
            viewer.selected = 0;
            viewer.query.clear();
        }
        let Some(target) = viewer.target else {
            return;
        };
        let Some(i) = self.tabs.iter().position(|t| t.id == target) else {
            viewer.target = None;
            return;
        };
        let tab = &self.tabs[i];
        let mut open = true;
        let mut jump = None;
        if let Some(placement) = viewer.detached.filter(|_| !ctx.embed_viewports()) {
            let builder = ViewportBuilder::default()
                .with_title(format!("Variables — {}", tab.title()))
                .with_inner_size([880., 520.])
                .with_min_inner_size([450., 260.]);
            ctx.show_viewport_immediate(
                ViewportId::from_hash_of("model-variables"),
                placement.apply(builder),
                |root, _| {
                    if root.input(|i| i.viewport().close_requested()) {
                        viewer.detached = None;
                        return;
                    }
                    if !enabled {
                        root.disable();
                    }
                    CentralPanel::default().show(root, |ui| jump = viewer.draw(ui, tab));
                },
            );
        } else {
            let rect = ctx.content_rect();
            let size = vec2(
                880f32.min(rect.width() - 40.),
                520f32.min(rect.height() - 65.),
            );
            let window = Window::new("Variables du modèle")
                .id(Id::unique("variables"))
                .open(&mut open)
                .enabled(enabled)
                .default_size(size)
                .default_pos(rect.center() - size * 0.5)
                .min_size(vec2(440., 235.));
            let (_, request) =
                crate::secondary::embedded(ctx, window, |ui| jump = viewer.draw(ui, tab));
            viewer.detached = request.map(|r| crate::secondary::Placement::new(ctx, r));
        }
        if !open {
            viewer.target = None;
        }
        if let Some(jump) = jump {
            match jump {
                Jump::Source(line) => {
                    if let Err(e) = self.open_variable_line(i, line) {
                        self.message = e.to_string();
                    }
                }
                Jump::Range(_) | Jump::Offset(_) => {
                    self.active = i;
                    let t = &mut self.tabs[i];
                    t.clear_columns();
                    match jump {
                        Jump::Range(range) => t.cursor.select(range),
                        Jump::Offset(offset) => t.cursor.go(offset, false, t.doc.len()),
                        _ => unreachable!(),
                    }
                    t.reason = Some("Variables du modèle");
                }
            }
            ctx.request_repaint_of(ViewportId::ROOT);
        }
    }
}
