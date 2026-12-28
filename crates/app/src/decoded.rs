use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, job::Job, theme::*, timeline::TabId};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_editor::text::{
    Encoding,
    table::{Page, Table},
};
use std::{
    io::{self, Read},
    ops::Range,
    path::PathBuf,
    time::Duration,
};

struct Scope {
    id: TabId,
    source: Snapshot,
    range: Range<u64>,
}
#[derive(Default)]
pub struct Decoded {
    pub visible: bool,
    encoding: Encoding,
    custom: bool,
    table: Option<Table>,
    loading: Option<Job<Table>>,
    scope: Option<Scope>,
    page: Option<Page>,
    previous: Vec<u64>,
    offset: u64,
    show_controls: bool,
    error: String,
}

fn load(path: PathBuf) -> io::Result<Table> {
    const LIMIT: u64 = 8 << 20;
    let mut buffer = String::new();
    std::fs::File::open(&path)?
        .take(LIMIT + 1)
        .read_to_string(&mut buffer)?;
    if buffer.len() as u64 > LIMIT {
        return Err(io::Error::other(tr("Table de plus de 8 Mio")));
    }
    let mut table = Table::parse(&buffer)?;
    if table.name.is_empty() {
        table.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
    }
    Ok(table)
}

impl Decoded {
    pub fn detached(&self, ctx: &Context) -> bool {
        self.visible && crate::secondary::is_detached(ctx, Id::unique("decoded-selection"))
    }
    pub fn toggle(&mut self, t: &Tab) {
        self.visible = !self.visible;
        self.reset();
        if self.visible && !self.custom {
            self.encoding = if t.text.visible {
                t.text.encoding
            } else {
                let pos = t
                    .cursor
                    .selection(t.doc.len())
                    .map_or(t.cursor.pos, |r| r.start);
                t.doc
                    .snapshot()
                    .preview(pos, 4)
                    .ok()
                    .and_then(|b| Encoding::detect(&b))
                    .unwrap_or(self.encoding)
            };
        }
    }
    fn reset(&mut self) {
        self.previous.clear();
        self.scope = None;
        self.page = None;
        self.error.clear();
    }
    pub fn choose(&mut self) {
        if let Some(path) = crate::locations::Thingy
            .dialog()
            .add_filter(tr("Table Thingy"), &["tbl"])
            .add_filter(tr("Tous les fichiers"), &["*"])
            .pick_file()
        {
            self.visible = true;
            self.loading = Some(Job::named(tr("Chargement de la table"), move |_| {
                load(path)
            }));
        }
    }
    fn content(&mut self, ui: &mut Ui, t: &Tab) {
        let len = t.doc.len();
        let selection = t.cursor.selection(len);
        let range = selection.clone().unwrap_or(t.cursor.pos.min(len)..len);
        if self.scope.as_ref().is_none_or(|s| {
            s.id != t.id || s.range != range || !s.source.same_root(t.doc.snapshot())
        }) {
            self.reset();
            self.offset = range.start;
            self.scope = Some(Scope {
                id: t.id,
                source: t.doc.snapshot().clone(),
                range: range.clone(),
            });
        }
        if let Some(result) = Job::poll(&mut self.loading) {
            match result {
                Ok(table) => {
                    self.table = Some(table);
                    self.custom = true;
                    self.reset();
                    ui.ctx().request_repaint();
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        let before = (self.encoding, self.custom);
        ui.horizontal_wrapped(|ui| {
            let label = if self.custom {
                tr("Table .tbl")
            } else {
                tr(self.encoding.name())
            };
            crate::encodings::chooser("decode-format", 163., label).show_ui(ui, |ui| {
                let current = (!self.custom).then_some(self.encoding);
                if let Some(enc) = crate::encodings::menu(ui, current, &Encoding::ALL) {
                    self.encoding = enc;
                    self.custom = false;
                }
                if let Some(tbl) = &self.table
                    && ui
                        .selectable_value(&mut self.custom, true, &tbl.name)
                        .clicked()
                {
                    ui.close();
                }
            });
            if ui.button(tr("Charger une table…")).clicked() {
                self.choose();
            }
            ui.checkbox(&mut self.show_controls, tr("Afficher les contrôles"));
        });
        if before != (self.encoding, self.custom) {
            self.reset();
            ui.ctx().request_repaint();
        }
        if self.loading.is_some() {
            ui.label(small(tr("Lecture de la table…")));
            ui.ctx().request_repaint_after(Duration::from_millis(32));
            return;
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if self.scope.is_none() {
            return;
        }
        if self.custom
            && let Some(table) = &self.table
        {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&table.name).color(colors().value).strong());
                ui.label(small(say!("{} entrées" => "{} entries", table.entries())));
            });
        }
        if range.is_empty() {
            ui.label(small(tr(
                "Sélectionnez des octets ou placez le curseur avant la fin du document.",
            )));
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(small(if selection.is_some() {
                tr("Sélection")
            } else {
                tr("Depuis le curseur")
            }));
            ui.label(mono(
                format!(
                    "0x{:08X} → 0x{:08X}",
                    t.base.display(range.start),
                    t.base.display(range.end - 1)
                ),
                colors().accent,
            ));
            ui.label(small(
                say!("{} octets" => "{} bytes", range.end - range.start),
            ));
        });
        if self.page.is_none() {
            let r = self.offset..range.end;
            let source = t.doc.snapshot();
            let result = if self.custom
                && let Some(table) = &self.table
            {
                table.page(source, r)
            } else {
                Page::decode(source, r, self.encoding)
            };
            match result {
                Ok(page) => self.page = Some(page),
                Err(e) => {
                    ui.colored_label(colors().warning, e.to_string());
                    return;
                }
            }
        }
        let page = self.page.as_ref().unwrap();
        let text = if self.show_controls {
            let mut out = String::with_capacity(page.text.len());
            for c in page.text.chars() {
                if c.is_control() {
                    out.extend(c.escape_default());
                } else {
                    out.push(c);
                }
            }
            out
        } else {
            page.text.clone()
        };
        let mut go = None;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.previous.is_empty(), Button::new(tr("Précédente")))
                .clicked()
            {
                go = Some(false);
            }
            ui.label(small(format!("Page {}", self.previous.len() + 1)));
            if ui
                .add_enabled(page.end < range.end, Button::new(tr("Suivante")))
                .clicked()
            {
                go = Some(true);
            }
            if ui.button(tr("Copier la page")).clicked() {
                ui.ctx().copy_text(text.clone());
            }
            if page.unmapped > 0 {
                ui.label(
                    RichText::new(say!("{} inconnus" => "{} unknown", page.unmapped))
                        .color(colors().warning),
                );
            }
        });
        let height = (ui.available_height() - 58.).max(95.);
        Frame::new()
            .fill(colors().background)
            .inner_margin(10.)
            .corner_radius(4.)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ScrollArea::vertical()
                    .id_salt(("decoded", self.offset))
                    .auto_shrink(false)
                    .max_height(height)
                    .show(ui, |ui| {
                        ui.add(
                            Label::new(mono(text, colors().text))
                                .selectable(true)
                                .wrap(),
                        );
                    });
            });
        ui.label(small(say!(
            "Page de {} octets   ·   {} séquences   ·   Début 0x{:X}" => "{}-byte page   ·   {} sequences   ·   Start 0x{:X}",
            page.end - self.offset,
            page.units,
            t.base.display(self.offset)
        )));
        if let Some(next) = go {
            if next {
                self.previous.push(self.offset);
                self.offset = page.end;
            } else if let Some(start) = self.previous.pop() {
                self.offset = start;
            }
            self.page = None;
        }
    }
    pub fn show(&mut self, ctx: &Context, t: &Tab, enabled: bool) {
        if !self.visible {
            return;
        }
        let mut open = true;
        crate::secondary::tool(
            ctx,
            Id::unique("decoded-selection"),
            "Sélection décodée",
            &mut open,
            enabled,
            |window| {
                window
                    .default_width(540.)
                    .default_height(368.)
                    .min_width(358.)
                    .default_pos(pos2(362., 273.))
            },
            |ui| self.content(ui, t),
        );
        if !open {
            self.visible = false;
            self.reset();
            self.loading = None;
        }
    }
}
