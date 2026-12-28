mod controls;
mod exchange;
mod pages;
mod sections;
pub mod variables;
mod view;
mod visuals;
use crate::interface::{say, tr};
use crate::{Tab, dialog::Dialog, theme::*};
use eframe::egui::*;
pub use exchange::Format;
use hexaforge_core::Document;
use hexaforge_models::{Field, Model, Open, Report};
use std::ops::Range;
use std::sync::Arc;
pub use view::Favorites;
use view::{Mode, View};

struct Analysis {
    revision: u64,
    result: Result<Arc<Report>, String>,
}

#[derive(Default)]
pub struct Structure {
    pub origin: Option<crate::models::Origin>,
    pub visible: bool,
    variables_requested: bool,
    view: View,
    pub copy: Option<String>,
    model: Model,
    scope: Option<Range<u64>>,
    analysis: Option<Analysis>,
    loader: pages::Loader,
    sections: sections::Viewer,
    visuals: visuals::Views,
    last_cursor: Option<u64>,
    pub focus: Option<(Range<u64>, Color32)>,
    pub parent: Option<(Range<u64>, Color32)>,
}
impl Structure {
    pub fn recognized(&mut self, model: Model, range: Range<u64>) {
        self.origin = None;
        self.model = model;
        self.scope = (range.start != 0).then_some(range);
        self.reset();
        self.visible = true;
    }
    pub fn apply(&mut self, report: impl Into<Arc<Report>>) {
        let report = report.into();
        self.visuals = Default::default();
        self.loader.reset(&report);
        self.sections.reset(&report.variables.sections);
        self.model = report.model;
        self.scope = Some(report.root.range.clone());
        self.analysis = Some(Analysis {
            revision: report.revision,
            result: Ok(report),
        });
        self.visible = true;
        self.last_cursor = None;
        self.focus = None;
        self.parent = None;
    }
    pub fn failed(
        &mut self,
        language: hexaforge_models::language::Language,
        revision: u64,
        origin: crate::models::Origin,
        error: String,
    ) {
        self.reset();
        self.model = Model::Source(language);
        self.origin = Some(origin);
        self.visible = true;
        self.scope = None;
        self.analysis = Some(Analysis {
            revision,
            result: Err(error),
        });
    }
    pub fn clear_model(&mut self) {
        if let Some(origin) = &mut self.origin {
            origin.clear_error();
        }
        if matches!(self.model, Model::Source(_)) {
            self.reset();
        }
    }
    pub fn state(&self) -> Option<(String, Option<Range<u64>>)> {
        self.visible
            .then(|| (self.model.label().into(), self.scope.clone()))
    }
    pub fn restore(&mut self, name: &str, scope: Option<Range<u64>>, len: u64) {
        if let Some(model) = Model::OPTIONS.into_iter().find(|m| m.label() == name) {
            self.set_model(model);
            self.scope = scope.filter(|r| !r.is_empty() && r.end <= len);
            self.reset();
            self.visible = true;
        }
    }
    pub fn current_model(&self) -> Model {
        self.model
    }
    pub fn set_model(&mut self, model: Model) {
        if self.model != model {
            self.origin = None;
            if matches!(self.model, Model::Source(_)) {
                self.scope = None;
            }
            self.model = model;
            self.reset();
        }
    }
    pub fn refresh(&mut self, doc: &Document) {
        if self
            .analysis
            .as_ref()
            .is_some_and(|a| a.revision == doc.revision())
        {
            return;
        }
        self.reset();
        let range = self.scope.clone().unwrap_or(0..doc.len());
        self.analysis = Some(Analysis {
            revision: doc.revision(),
            result: Report::read(doc, self.model, range)
                .map(Arc::new)
                .map_err(|e| e.to_string()),
        });
        self.last_cursor = None;
        self.focus = None;
    }
    fn reset(&mut self) {
        self.visuals = Default::default();
        self.loader = Default::default();
        self.sections = Default::default();
        self.analysis = None;
        self.focus = None;
    }
    pub fn snapshot(&self, revision: u64) -> Option<Arc<Report>> {
        let run = self.analysis.as_ref()?;
        if run.revision != revision {
            return None;
        }
        run.result.as_ref().ok().cloned()
    }
    pub fn report(&self) -> Option<&Report> {
        self.analysis.as_ref()?.result.as_deref().ok()
    }
    pub fn hover(&mut self, at: u64, base: crate::addressing::Base) -> Option<String> {
        if !self.visible {
            return None;
        }
        let root = &self.report()?.root;
        let mut field = root;
        let mut parent = None;
        while let Some(child) = field.children.iter().find(|f| f.covers(at)) {
            parent = Some(field);
            field = child;
        }
        let parent = parent?;
        let mut text = details(field, base);
        if !field.value.is_empty() {
            text.push_str(&say!("\nValeur — {}" => "\nValue — {}", field.value));
        }
        text.push_str(&format!("\nParent — {}", parent.path));
        let highlight = Some((parent.range.clone(), color(parent)));
        self.focus = Some((field.range.clone(), color(field)));
        self.parent = highlight;
        Some(text)
    }
    pub fn highlights(&self, window: Range<u64>) -> Vec<Option<Color32>> {
        let Some(report) = self.report().filter(|_| self.visible) else {
            return vec![];
        };
        let mut cells = vec![None; (window.end - window.start) as usize];
        fn visit(f: &Field, window: &Range<u64>, cells: &mut [Option<Color32>]) {
            let start = window.start.max(f.range.start);
            let end = window.end.min(f.range.end);
            if start >= end && !f.scattered {
                return;
            }
            let styled = f
                .presentation
                .as_ref()
                .is_some_and(|p| p.background.is_some());
            if start < end && (styled || f.children.is_empty()) {
                let rgb = color(f).gamma_multiply(if styled { 0.25 } else { 0.10 });
                for cell in
                    &mut cells[(start - window.start) as usize..(end - window.start) as usize]
                {
                    if styled || cell.is_none() {
                        *cell = Some(rgb);
                    }
                }
            }
            for child in &f.children {
                visit(child, window, cells);
            }
        }
        visit(&report.root, &window, &mut cells);
        cells
    }
    pub fn invalidate(&mut self, revision: u64) {
        if self
            .analysis
            .as_ref()
            .is_some_and(|a| a.revision != revision)
        {
            self.reset();
        }
    }
}

struct ResponseState<'a, 'v> {
    favorites: &'v mut Favorites,
    visuals: &'v mut visuals::Views,
    source: &'v hexaforge_core::Snapshot,
    model: &'static str,
    view: &'v View,
    copy: Option<String>,
    toggle: Option<&'a str>,
    base: crate::addressing::Base,
    selected: Option<&'a Field>,
    hover: Option<&'a Field>,
    parent: Option<&'a Field>,
    edit: bool,
    reveal: bool,
    expand: Option<bool>,
    click: Option<&'a Field>,
    groups: &'v pages::Groups,
    page: Option<(&'a Field, u64)>,
    at: u64,
    loading: bool,
    can_edit: bool,
    control_id: Id,
    change: Option<(&'a Field, hexaforge_models::Change)>,
}
fn color(f: &Field) -> Color32 {
    crate::theme::readable(f.color[0], f.color[1], f.color[2])
}
fn details(f: &Field, base: crate::addressing::Base) -> String {
    let mut s = say!(
        "{}\n{}   ·   0x{:08X}   ·   {} o" => "{}\n{}   ·   0x{:08X}   ·   {} B",
        f.path,
        f.type_name,
        base.display(f.range.start),
        f.range.end - f.range.start
    );
    if let Some(line) = f.line {
        s.push_str(&say!(
            "\nDéclaration ligne {line} · {}" => "\nDeclared on line {line} · {}",
            if f.big { "BE" } else { "LE" }
        ));
    }
    if let Some(bits) = &f.bit_range {
        s.push_str(
            &say!("\nBits {} à {} inclus" => "\nBits {} to {} inclusive", bits.start, bits.end - 1),
        );
    }
    if f.read_only {
        s.push_str(tr("\nLecture seule"));
    }
    if !f.comment.is_empty() {
        s.push('\n');
        s.push_str(&f.comment);
    }
    if let Some(warning) = &f.diagnostic {
        s.push('\n');
        s.push_str(warning);
    }
    s
}
fn node<'a>(ui: &mut Ui, f: &'a Field, parent: &'a Field, state: &mut ResponseState<'a, '_>) {
    let selected = state.selected.is_some_and(|s| std::ptr::eq(s, f));
    let reveal = state.reveal && state.selected.is_some_and(|s| f.covers(s.range.start));
    let marked = state.favorites.contains(state.model, &f.path);
    let display = if state.view.flat() && state.view.mode != Mode::Simple {
        &f.path
    } else {
        f.label()
    };
    let presentation = f.presentation.as_deref();
    let open = presentation.and_then(|p| p.open);
    let foreground = presentation
        .and_then(|p| p.foreground)
        .map(|[r, g, b]| crate::theme::readable(r, g, b));
    let background = presentation
        .and_then(|p| p.background)
        .map(|[r, g, b]| Color32::from_rgb(r, g, b).gamma_multiply(0.23));
    let display = if marked {
        format!("* {display}")
    } else {
        display.to_owned()
    };
    let response = if let Some(page) = &f.page {
        pages::row(ui, f, page, &display, state, reveal)
    } else if let Some(control) = &f.control {
        controls::row(ui, f, &display, control, state, selected, reveal)
    } else if !f.children.is_empty() && !state.view.flat() {
        let title = if f.value.is_empty() {
            display.clone()
        } else {
            format!("{display}   ·   {}", f.value)
        };
        let mut text = RichText::new(title)
            .color(foreground.unwrap_or_else(|| {
                if selected {
                    colors().accent
                } else {
                    colors().value
                }
            }))
            .strong();
        if let Some(bg) = background {
            text = text.background_color(bg);
        }
        let expand = state
            .expand
            .filter(|&active| !active || open != Some(Open::Suppress));
        CollapsingHeader::new(text)
            .id_salt(&f.path)
            .open(expand.or(reveal.then_some(true)))
            .default_open(open.map_or(f.range.start == 0, |mode| mode == Open::Expanded))
            .show(ui, |ui| {
                children(ui, f, state);
            })
            .header_response
    } else {
        let (r, response) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                if state.view.mode == Mode::Compact {
                    19.
                } else {
                    25.
                },
            ),
            Sense::click(),
        );
        let p = ui.painter_at(r);
        if let Some(bg) = background {
            p.rect_filled(r, 3., bg);
        }
        if response.hovered() || selected {
            p.rect_filled(
                r,
                3.,
                if selected {
                    colors().selection
                } else {
                    colors().surface
                },
            );
        }
        let value = if f.diagnostic.is_some() {
            format!("! {}", f.value)
        } else if f.read_only {
            say!("Fixe  ·  {}" => "Fixed  ·  {}", f.value)
        } else {
            f.value.clone()
        };
        let text_color = if f.diagnostic.is_some() {
            colors().warning
        } else {
            foreground.unwrap_or_else(|| {
                if background.is_some() {
                    colors().text
                } else {
                    color(f)
                }
            })
        };
        // A short name leaves room for a GUID or a long instruction. Keep the
        // beginning of both columns visible when the panel is narrow.
        let name = p.layout_no_wrap(
            display.to_string(),
            FontId::proportional(14.),
            foreground.unwrap_or_else(|| colors().text),
        );
        let room = (r.width() - 14.).max(0.);
        let reserved = name.size().x.clamp(room * 0.25, room * 0.55);
        let mut job = eframe::egui::text::LayoutJob::simple_singleline(
            value,
            FontId::monospace(13.),
            text_color,
        );
        job.wrap = eframe::egui::text::TextWrapping::truncate_at_width(room - reserved);
        let galley = p.layout_job(job);
        let value_pos = r.right_center() - vec2(galley.size().x + 5., galley.size().y * 0.5);
        let left = r.with_max_x(value_pos.x - 5.);
        p.with_clip_rect(left.intersect(p.clip_rect())).galley(
            r.left_center() + vec2(4., -0.5 * name.size().y),
            name,
            colors().text,
        );
        p.galley(value_pos, galley, text_color);
        response
    };
    if reveal && selected && state.expand.is_none() {
        response.scroll_to_me(Some(Align::Center));
    }
    if response.hovered() {
        state.hover = Some(f);
        state.parent = Some(parent);
    }
    if response.clicked() {
        state.click = Some(f);
        state.edit = response.double_clicked();
    }
    state.visuals.inline(ui, f, state.source);
    response.context_menu(|ui| {
        state.visuals.menu(ui, f, state.source);
        ui.separator();
        if ui
            .button(if marked {
                tr("Retirer des favoris")
            } else {
                tr("Ajouter aux favoris")
            })
            .clicked()
        {
            state.toggle = Some(&f.path);
            ui.close();
        }
        ui.separator();
        let address = format!("0x{:X}", state.base.display(f.range.start));
        for (name, value) in [
            (tr("le nom"), &f.name),
            (tr("le chemin"), &f.path),
            (tr("la valeur"), &f.value),
            (tr("l’adresse"), &address),
            (tr("le commentaire"), &f.comment),
        ] {
            if ui
                .add_enabled(
                    !value.is_empty(),
                    Button::new(say!("Copier {name}" => "Copy {name}")),
                )
                .clicked()
            {
                state.copy = Some(value.clone());
                ui.close();
            }
        }
    });
    response.on_hover_ui(|ui| {
        ui.label(details(f, state.base));
        if !f.value.is_empty() {
            ui.add(Label::new(mono(&f.value, color(f))).wrap());
        }
        ui.label(format!("Parent — {}", parent.path));
    });
}

fn children<'a>(ui: &mut Ui, parent: &'a Field, state: &mut ResponseState<'a, '_>) {
    let reveal = if state.reveal
        && let Some(s) = state.selected
    {
        parent.children.iter().position(|f| f.covers(s.range.start))
    } else {
        None
    };
    if state.view.group
        && let Some(rows) = state.groups.rows(parent)
    {
        return pages::grouped(ui, parent, state, rows, reveal);
    }
    let range = view::page(ui, parent.children.len(), state.view.size, reveal);
    for f in &parent.children[range] {
        node(ui, f, parent, state);
    }
}

pub fn show(
    ui: &mut Ui,
    tab: &mut Tab,
    favorites: &mut Favorites,
    action: &mut Option<crate::Action>,
    message: &mut String,
) -> Option<Dialog> {
    let s = &mut tab.structure;
    let len = tab.doc.len();
    let mut expand = None;
    ui.add_space(6.);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Structure").size(17.).strong());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ComboBox::from_id_salt("model")
                .selected_text(tr(s.model.label()))
                .width(139.)
                .show_ui(ui, |ui| {
                    for mode in Model::OPTIONS {
                        if ui
                            .selectable_label(s.model == mode, tr(mode.label()))
                            .clicked()
                        {
                            s.set_model(mode);
                            ui.close();
                        }
                    }
                });
        });
    });
    let selected_range = tab.cursor.selection(len);
    ui.horizontal_wrapped(|ui| {
        if matches!(s.model, Model::Source(_)) {
            if ui
                .button("Variables…")
                .on_hover_text(tr("Afficher les champs et les variables locales du modèle"))
                .clicked()
            {
                s.variables_requested = true;
            }
            if s.report().is_some_and(|r| !r.variables.sections.is_empty())
                && ui
                    .button("Sections…")
                    .on_hover_text(tr(
                        "Inspecter les octets et les fichiers virtuels du modèle",
                    ))
                    .clicked()
            {
                s.sections.open = true;
            }
        } else {
            if ui.selectable_label(s.scope.is_none(), "Document").clicked() {
                s.scope = None;
                s.reset();
            }
            if ui
                .add_enabled(
                    selected_range.is_some(),
                    Button::selectable(s.scope.is_some(), tr("Sélection")),
                )
                .on_hover_text(tr("Analyser la sélection actuelle"))
                .clicked()
            {
                s.scope = selected_range;
                s.reset();
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("−").on_hover_text(tr("Tout replier")).clicked() {
                expand = Some(false);
            }
            if ui
                .button("+")
                .on_hover_text(tr("Tout développer"))
                .clicked()
            {
                expand = Some(true);
            }
        });
    });
    s.refresh(&tab.doc);
    s.poll_page(ui, tab.doc.revision(), message);
    let at = tab.cursor.selected_or_byte(len).start;
    let reveal = s.last_cursor != Some(at);
    s.last_cursor = Some(at);
    s.focus = None;
    let analysis = s.analysis.as_ref().unwrap();
    let report = match &analysis.result {
        Ok(report) => report,
        Err(e) => {
            ui.separator();
            ui.add_space(6.);
            ui.colored_label(colors().warning, e);
            if !matches!(s.model, Model::Source(_)) {
                ui.label(small(tr(
                    "Choisissez une plage contenant un en-tête ou sélectionnez un modèle.",
                )));
            }
            return None;
        }
    };
    ui.add_space(4.);
    ui.label(mono(
        say!(
            "{}    0x{:08X}    {} o" => "{}    0x{:08X}    {} B",
            report.model.label(),
            tab.base.display(report.root.range.start),
            report.root.range.end - report.root.range.start
        ),
        colors().muted,
    ));
    if let Some(warning) = &report.root.diagnostic {
        ui.colored_label(colors().warning, warning);
    }
    ui.separator();
    if report.has_pages() {
        ui.label(small(tr("Recherche et export sur les champs chargés")));
    }
    let enter = s.view.controls(ui, action);
    if reveal {
        s.view.selected_path = None;
    }
    let searching = !s.view.query.trim().is_empty();
    let mut go = None;
    let mut selected = s
        .view
        .selected(&report.root, tab.cursor.selected_or_byte(len));
    let list = s.view.flat().then(|| s.view.rows(report, favorites));
    if searching
        && let Some(rows) = &list
        && !rows.is_empty()
    {
        let current = s
            .view
            .selected_path
            .as_ref()
            .and_then(|path| rows.iter().position(|(f, _)| &f.path == path))
            .or_else(|| {
                rows.iter()
                    .position(|(f, _)| selected.is_some_and(|s| std::ptr::eq(*f, s)))
            });
        ui.horizontal_wrapped(|ui| {
            ui.label(mono(
                format!("{} / {}", current.map_or(0, |i| i + 1), rows.len()),
                colors().accent,
            ));
            let prev = ui.small_button(tr("Préc.")).clicked();
            if ui
                .small_button(tr("Suiv."))
                .on_hover_text(tr("Entrée dans le filtre"))
                .clicked()
                || prev
                || enter
            {
                let index = if prev {
                    current
                        .and_then(|i| i.checked_sub(1))
                        .unwrap_or(rows.len() - 1)
                } else {
                    current.map_or(0, |i| (i + 1) % rows.len())
                };
                go = Some(rows[index].0);
            }
        });
        if let Some(f) = go.or_else(|| current.map(|i| rows[i].0)) {
            selected = Some(f);
        }
    }
    let source = tab.doc.snapshot().clone();
    let mut state = ResponseState {
        favorites,
        visuals: &mut s.visuals,
        source: &source,
        view: &s.view,
        model: report.model.label(),
        copy: None,
        toggle: None,
        hover: None,
        parent: None,
        edit: false,
        click: go,
        at,
        groups: &s.loader.groups,
        page: None,
        loading: s.loader.busy(),
        can_edit: tab.doc.capabilities().overwrite && tab.save.is_none(),
        control_id: ui.make_persistent_id((tab.id, report.revision, "editeurs")),
        change: None,
        base: tab.base,
        selected,
        reveal: go.is_some() || (reveal && s.view.auto),
        expand,
    };
    let height = (ui.available_height() - 129.).max(60.);
    ScrollArea::vertical()
        .id_salt("structure")
        .auto_shrink([false, false])
        .max_height(height)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.;
            if let Some(rows) = &list {
                if rows.is_empty() {
                    ui.label(small(tr("Aucun champ correspondant")));
                }
                let reveal = if state.reveal
                    && let Some(s) = state.selected
                {
                    rows.iter().position(|(f, _)| std::ptr::eq(*f, s))
                } else {
                    None
                };
                let range = view::page(ui, rows.len(), s.view.size, reveal);
                for &(f, parent) in &rows[range] {
                    node(ui, f, parent, &mut state);
                }
            } else {
                children(ui, &report.root, &mut state);
            }
        });
    ui.separator();
    s.copy = state.copy.take();
    if let Some(path) = state.toggle
        && let Err(e) = state.favorites.toggle(report.model.label(), path)
    {
        *message = say!("Favoris non enregistrés — {e}" => "Favorites not saved — {e}");
    }
    s.parent = state.parent.map(|p| (p.range.clone(), color(p)));
    let selected = state.hover.or(state.click).or(state.selected);
    if let Some(f) = selected {
        if !std::ptr::eq(f, &report.root) {
            s.focus = Some((f.range.clone(), color(f)));
        }
        ui.horizontal(|ui| {
            ui.menu_button(crate::interface::tr("Rendu…"), |ui| {
                state.visuals.menu(ui, f, &source)
            });
            ui.add(Label::new(mono(&f.path, colors().accent)).truncate())
                .on_hover_text(&f.path);
        });
        ui.label(mono(
            say!(
                "{}   0x{:08X}   {} o" => "{}   0x{:08X}   {} B",
                f.type_name,
                tab.base.display(f.range.start),
                f.range.end - f.range.start
            ),
            colors().text,
        ));
        if let Some(d) = &f.diagnostic {
            ui.colored_label(colors().warning, d);
        } else if !f.comment.is_empty() {
            ui.label(small(&f.comment));
        }
        if f.read_only {
            ui.label(small(tr("Lecture seule dans le modèle")));
        } else if f.kind.is_some() && state.can_edit {
            ui.label(small(if f.big {
                tr("Double-clic pour modifier  ·  Big endian")
            } else {
                tr("Double-clic pour modifier  ·  Little endian")
            }));
        }
    }
    if let Some((f, index)) = state.page {
        s.loader
            .request(report.clone(), f.path.clone(), index, s.view.size);
        ui.ctx().request_repaint();
        return None;
    }
    if let Some((f, change)) = state.change {
        match controls::commit(&mut tab.doc, report.revision, tab.save.is_some(), f, change) {
            Ok(true) => {
                tab.cursor.select(f.range.clone());
                tab.reason = Some("Champ du modèle");
                *message = say!("{} modifié · F5 pour actualiser le modèle" => "{} changed · F5 to refresh the template", f.path);
            }
            Ok(false) => (),
            Err(e) => *message = e.to_string(),
        }
        return None;
    }
    if let Some(f) = state.click {
        let edit = state.edit;
        s.view.selected_path = Some(f.path.clone());
        tab.cursor.select(f.range.clone());
        tab.reason = Some("Champ du modèle");
        s.last_cursor = Some(f.range.start);
        if edit
            && tab.doc.capabilities().overwrite
            && tab.save.is_none()
            && let Some(kind) = f.kind
        {
            return Some(Dialog::Edit {
                writer: f.writer().cloned().map(|w| (w, report.revision)),
                name: f.label().to_owned(),
                transform: Default::default(),
                kind,
                pos: f.range.start,
                width: (f.range.end - f.range.start) as usize,
                value: if f.writer().is_some() {
                    f.value.clone()
                } else {
                    f.integer.map_or_else(|| f.value.clone(), |n| n.to_string())
                },
                big: f.big,
            });
        }
    }
    None
}
