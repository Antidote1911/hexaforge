pub(super) mod preview;
use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{App, addressing::Base};
use hexaforge_models::language::Sections;
use std::collections::BTreeMap;

#[derive(Default, PartialEq, Eq)]
enum Target {
    #[default]
    Main,
    Computed(u64),
    File(String),
}

#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    files: Vec<String>,
}
impl Folder {
    fn insert(&mut self, path: &str) {
        let mut dir = self;
        let mut parts = path.split('/').peekable();
        while let Some(part) = parts.next() {
            if parts.peek().is_none() {
                dir.files.push(path.to_owned());
            } else {
                dir = dir.folders.entry(part.to_owned()).or_default();
            }
        }
    }

    fn tree(&self, ui: &mut Ui, current: &Target) -> Option<Target> {
        let mut clicked = None;
        for (dir, folder) in &self.folders {
            CollapsingHeader::new(RichText::new(dir).color(colors().value).strong())
                .default_open(true)
                .show(ui, |ui| {
                    if let Some(selected) = folder.tree(ui, current) {
                        clicked = Some(selected);
                    }
                });
        }
        for path in &self.files {
            let name = path.rsplit('/').next().unwrap();
            let active = matches!(current, Target::File(s) if s == path);
            if ui
                .add(Button::selectable(active, name).truncate())
                .on_hover_text(path)
                .clicked()
            {
                clicked = Some(Target::File(path.clone()));
            }
        }
        clicked
    }
}

#[derive(Default)]
pub(super) struct Viewer {
    pub open: bool,
    tree: Folder,
    target: Target,
    page: u64,
    field: Option<String>,
}

enum Action {
    Open(String, Vec<u8>),
    Main(Range<u64>),
    Locate(Range<u64>),
}

struct Data<'a> {
    title: String,
    source: &'a Document,
    bytes: Option<&'a [u8]>,
    range: Range<u64>,
    base: Base,
    source_base: Base,
    fields: &'a [Field],
    origin: Option<(u64, Range<u64>)>,
}

impl Viewer {
    pub(super) fn reset(&mut self, sections: &Sections) {
        *self = Self::default();
        for path in sections.files.keys() {
            self.tree.insert(path);
        }
        if let Some(&id) = sections.computed.keys().next() {
            self.target = Target::Computed(id);
        }
    }

    fn browse(&mut self, ui: &mut Ui, sections: &Sections) {
        let mut choice = None;
        ui.label(small("DOCUMENT"));
        if ui
            .selectable_label(self.target == Target::Main, tr("Section principale"))
            .clicked()
        {
            choice = Some(Target::Main);
        }
        if !sections.computed.is_empty() {
            ui.add_space(8.);
            ui.label(small(tr("SECTIONS CALCULÉES")));
            for (&id, section) in &sections.computed {
                let target = Target::Computed(id);
                if ui
                    .add(Button::selectable(self.target == target, &section.name).truncate())
                    .on_hover_text(format!("{}  ·  {} o", section.name, section.data.len()))
                    .clicked()
                {
                    choice = Some(target);
                }
            }
        }
        if !sections.files.is_empty() {
            ui.add_space(8.);
            ui.label(small(say!(
                "FICHIERS VIRTUELS  ·  {}" => "VIRTUAL FILES  ·  {}",
                sections.files.len()
            )));
            if let Some(target) = self.tree.tree(ui, &self.target) {
                choice = Some(target);
            }
        }
        if let Some(target) = choice {
            self.target = target;
            self.field = None;
            self.page = 0;
        }
    }

    fn data<'a>(&self, doc: &'a Document, report: &'a Report, base: Base) -> Option<Data<'a>> {
        let sections = &report.variables.sections;
        let mut data = Data {
            title: tr("Section principale").into(),
            source: doc,
            bytes: None,
            range: report.root.range.clone(),
            base,
            source_base: base,
            fields: &report.root.children,
            origin: None,
        };
        match &self.target {
            Target::Main => (),
            Target::Computed(id) => {
                let section = sections.computed.get(id)?;
                data.title = section.name.clone();
                data.bytes = Some(&section.data);
                data.fields = &section.fields;
            }
            Target::File(path) => {
                let file = sections.files.get(path)?;
                data.title = path.clone();
                data.bytes = Some(&file.data);
                data.fields = &[];
                data.origin = file.has_origin.then(|| (file.section, file.range.clone()));
            }
        }
        if let Some(bytes) = data.bytes {
            data.range = 0..bytes.len() as u64;
            data.base = Base::default();
        }
        Some(data)
    }

    fn draw(&mut self, ui: &mut Ui, doc: &Document, report: &Report, base: Base) -> Option<Action> {
        let mut action = None;
        let height = ui.available_height().max(285.);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(206.);
                ScrollArea::vertical()
                    .id_salt("sections-tree")
                    .max_height(height)
                    .show(ui, |ui| self.browse(ui, &report.variables.sections));
            });
            ui.separator();
            ui.vertical(|ui| {
                ui.set_width(ui.available_width().max(470.));
                if let Some(data) = self.data(doc, report, base) {
                    action = self.preview(ui, &data, &report.variables.sections);
                }
            });
        });
        action
    }
}

impl App {
    pub(crate) fn model_sections(&mut self, ctx: &Context, enabled: bool) {
        let t = &mut self.tabs[self.active];
        if !t.structure.sections.open {
            return;
        }
        let Some(report) = t.structure.snapshot(t.doc.revision()) else {
            t.structure.sections.open = false;
            return;
        };
        let mut open = true;
        let mut action = None;
        let size = ctx.content_rect().size() - vec2(36., 65.);
        crate::secondary::tool(
            ctx,
            Id::unique("model-sections"),
            tr("Sections et fichiers virtuels"),
            &mut open,
            enabled,
            |window| {
                window
                    .default_size(vec2(940., 505.).min(size))
                    .min_size(vec2(735., 300.))
                    .default_pos(ctx.content_rect().center() - vec2(470., 252.).min(size * 0.5))
            },
            |ui| {
                action = t.structure.sections.draw(ui, &t.doc, &report, t.base);
            },
        );
        t.structure.sections.open = open;
        match action {
            Some(Action::Main(range)) => {
                if let Err(e) = self.open_range(range, tr("Section principale").into()) {
                    self.message = e.to_string();
                }
            }
            Some(Action::Locate(range)) => {
                t.clear_columns();
                t.cursor.select(range);
                t.reason = Some(tr("Origine du fichier virtuel"));
                t.structure.sections.open = false;
            }
            Some(Action::Open(name, data)) => self.open_extracted(name, data),
            None => (),
        }
    }

    fn open_extracted(&mut self, name: String, data: Vec<u8>) {
        // A virtual path is only a display label. No filename is supplied to
        // Save, and edits remain independent of the model and its source tab.
        self.comparison.close();
        self.new_tab();
        let tab = &mut self.tabs[self.active];
        tab.alias = name;
        tab.doc = Document::from_bytes(data, hexaforge_core::Access::Resizable);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_models::language::{Language, Request, evaluate};

    #[test]
    fn main_section_and_computed_section_use_separate_address_spaces() {
        let doc = Document::from_bytes((0..32).collect(), hexaforge_core::Access::Resizable);
        let report = evaluate(
            include_str!("../../../../../examples/models/sections.hexpat"),
            doc.snapshot(),
            Request::new(Language::Pattern, 7..23),
            &mut |_, _| true,
        )
        .unwrap();
        let mut viewer = Viewer::default();
        viewer.reset(&report.variables.sections);
        assert_eq!(viewer.tree.folders["export"].files.len(), 2);
        let computed = viewer.data(&doc, &report, Base(0x100)).unwrap();
        assert_eq!(computed.base, Base(0));
        assert_eq!(&computed.page(0).unwrap().1[..4], b"HF01");
        viewer.target = Target::Main;
        let main = viewer.data(&doc, &report, Base(0x100)).unwrap();
        assert_eq!(main.base.display(main.range.start), 0x107);
        assert_eq!(main.page(0).unwrap(), (7, (7..23).collect()));
        assert!(main.page(1).is_err());
    }

    #[test]
    fn extraction_opens_an_editable_pathless_copy_and_keeps_the_source() {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.tabs[0].doc = Document::from_bytes(vec![1, 2, 3], hexaforge_core::Access::Resizable);
        app.open_extracted("dossier/fichier.bin".into(), vec![1, 2, 3]);
        assert_eq!(app.tabs.len(), 2);
        let copy = &mut app.tabs[app.active];
        assert_eq!(copy.title(), "dossier/fichier.bin");
        assert!(copy.source_path().is_none() && copy.suggested_path.is_none());
        copy.doc.replace(0..1, vec![4], "Édition").unwrap();
        assert_eq!(app.tabs[0].doc.snapshot().slice(0..3).unwrap(), [1, 2, 3]);
    }
}
