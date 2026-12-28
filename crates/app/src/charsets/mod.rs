mod data;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, theme::*};
pub use data::Sheet;
use data::{Face, Library, simple, symbol};
use eframe::egui::*;
use hexaforge_core::charset::Page;
use hexaforge_editor::text::Encoding;
use std::{
    io::{self, Read},
    sync::Arc,
};

pub struct Editor {
    library: Library,
    draft: Sheet,
    original: Option<String>,
    index: usize,
    input: String,
    notice: String,
    error: String,
    confirm_delete: bool,
    pub open: bool,
}
impl Editor {
    pub fn new(t: &Tab) -> io::Result<Self> {
        let library = Library::load()?;
        let draft = t
            .charset
            .as_deref()
            .cloned()
            .unwrap_or_else(|| Sheet::from_encoding(Encoding::Legacy(Page::Ansi)));
        let original = library
            .items
            .iter()
            .find(|v| v == &&draft)
            .map(|v| v.name.clone());
        let index = t
            .doc
            .snapshot()
            .preview(t.cursor.pos.min(t.doc.len()), 1)
            .ok()
            .and_then(|b| b.first().copied())
            .unwrap_or(65) as usize;
        Ok(Self {
            library,
            draft,
            original,
            index,
            input: String::new(),
            notice: String::new(),
            error: String::new(),
            confirm_delete: false,
            open: true,
        })
    }
    fn select(&mut self, entry: Sheet, original: Option<String>) {
        self.draft = entry;
        self.original = original;
        self.input.clear();
        self.error.clear();
        self.notice.clear();
        self.confirm_delete = false;
    }
    fn import(&mut self) -> io::Result<()> {
        let Some(path) = crate::locations::Charset
            .dialog()
            .add_filter(tr("Table de caractères"), &["csv", "txt"])
            .pick_file()
        else {
            return Ok(());
        };
        let mut csv = String::new();
        std::fs::File::open(&path)?
            .take(65_537)
            .read_to_string(&mut csv)?;
        if csv.len() > 65_536 {
            return Err(io::Error::other(tr("Table de plus de 64 Kio")));
        }
        let mut draft = self.draft.clone();
        draft.import(&csv)?;
        draft.name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .chars()
            .take(64)
            .collect();
        draft.favorite = false;
        self.select(draft, None);
        self.notice = tr("256 valeurs importées").into();
        Ok(())
    }
    fn commit(&mut self, t: &mut Tab) -> io::Result<()> {
        let mut library = self.library.clone();
        library.store(self.draft.clone(), self.original.as_deref())?;
        library.save()?;
        let entry = library
            .items
            .iter()
            .find(|item| item.name == self.draft.name.trim())
            .unwrap();
        t.charset = Some(Arc::new(entry.clone()));
        self.open = false;
        Ok(())
    }
    fn delete(&mut self, t: &mut Tab) -> io::Result<()> {
        let Some(name) = &self.original else {
            return Ok(());
        };
        let mut next = self.library.clone();
        next.remove(name);
        next.save()?;
        self.library = next;
        if t.charset.as_ref().is_some_and(|s| &s.name == name) {
            t.charset = None;
        }
        self.select(Sheet::from_encoding(Encoding::Legacy(Page::Ansi)), None);
        self.notice = tr("Table supprimée du catalogue").into();
        Ok(())
    }
    fn choose(&mut self, ui: &mut Ui) {
        let mut choice = None;
        ComboBox::from_id_salt("saved-table")
            .width(173.)
            .truncate()
            .selected_text(self.original.as_deref().unwrap_or(tr("Mes tables")))
            .show_ui(ui, |ui| {
                if self.library.items.is_empty() {
                    ui.label(small(tr("Aucune table enregistrée")));
                }
                let mut displayed = Vec::new();
                for (rank, title) in [tr("FAVORIS"), tr("RÉCENTES"), tr("TOUTES LES TABLES")]
                    .into_iter()
                    .enumerate()
                {
                    let mut group = false;
                    let group_items: Vec<_> = match rank {
                        0 => self.library.items.iter().filter(|v| v.favorite).collect(),
                        1 if self.library.show_recent => self
                            .library
                            .recent
                            .iter()
                            .filter_map(|n| self.library.items.iter().find(|v| v.name == *n))
                            .collect(),
                        1 => Vec::new(),
                        _ => self.library.items.iter().collect(),
                    };
                    for item in group_items {
                        if displayed.contains(&item.name.as_str()) {
                            continue;
                        }
                        displayed.push(item.name.as_str());
                        if !group {
                            ui.label(small(title));
                            group = true;
                        }
                        if ui
                            .selectable_label(
                                self.original.as_ref() == Some(&item.name),
                                &item.name,
                            )
                            .clicked()
                        {
                            choice = Some((item.clone(), Some(item.name.clone())));
                        }
                    }
                }
            });
        ComboBox::from_id_salt("base-page")
            .width(153.)
            .selected_text(tr("Nouvelle depuis…"))
            .show_ui(ui, |ui| {
                for enc in Encoding::ALL.into_iter().filter(|e| simple(*e)) {
                    if ui.selectable_label(false, tr(enc.name())).clicked() {
                        choice = Some((Sheet::from_encoding(enc), None));
                    }
                }
            });
        if ui.button(tr("Dupliquer")).clicked() {
            let mut item = self.draft.clone();
            item.name =
                say!("{} · copie" => "{} · copy", item.name.chars().take(54).collect::<String>());
            item.favorite = false;
            choice = Some((item, None));
        }
        if let Some((sheet, name)) = choice {
            self.select(sheet, name);
        }
        if ui
            .button(tr("Importer CSV…"))
            .on_hover_text(tr(
                "256 nombres en hexadécimal ou décimal. -1 conserve le symbole actuel.",
            ))
            .clicked()
            && let Err(e) = self.import()
        {
            self.error = e.to_string();
        }
    }
    fn matrix(&mut self, ui: &mut Ui) {
        let step = vec2(26., 22.);
        let (area, r) = ui.allocate_exact_size(step * 17., Sense::click_and_drag());
        let p = ui.painter_at(area);
        p.rect_filled(area, 3., colors().background);
        let pos = |x: usize, y: usize| area.min + vec2(x as f32 * step.x, y as f32 * step.y);
        let hovered = r
            .hover_pos()
            .or_else(|| r.interact_pointer_pos())
            .and_then(|pt| {
                let x = ((pt.x - area.left()) / step.x).floor() as i32;
                let y = ((pt.y - area.top()) / step.y).floor() as i32;
                ((1..=16).contains(&x) && (1..=16).contains(&y))
                    .then_some(((y - 1) * 16 + x - 1) as usize)
            });
        if (r.clicked() || r.dragged())
            && let Some(i) = hovered
        {
            self.index = i;
            self.input.clear();
            self.error.clear();
        }
        for i in 0..16 {
            for (x, y, on) in [
                (i + 1, 0, self.index % 16 == i),
                (0, i + 1, self.index / 16 == i),
            ] {
                p.text(
                    pos(x, y) + step / 2.,
                    Align2::CENTER_CENTER,
                    format!("{i:X}"),
                    FontId::monospace(13.),
                    if on { colors().accent } else { colors().muted },
                );
            }
        }
        let font = self.draft.font();
        for b in 0..=255u8 {
            let i = b as usize;
            let cell = Rect::from_min_size(pos(i % 16 + 1, i / 16 + 1), step);
            if i == self.index || hovered == Some(i) {
                p.rect_filled(
                    cell.shrink(1.),
                    2.,
                    if i == self.index {
                        colors().selection
                    } else {
                        colors().surface
                    },
                );
            }
            let c = self.draft.glyph(b);
            let tint = if i == self.index {
                colors().selected()
            } else if c != self.draft.symbols[i] {
                colors().zero
            } else if i >= 128 {
                colors().value
            } else {
                colors().text
            };
            p.text(cell.center(), Align2::CENTER_CENTER, c, font.clone(), tint);
        }
        if let Some(i) = hovered {
            r.on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(format!(
                    "0x{i:02X}    U+{:04X}",
                    self.draft.symbols[i] as u32
                ));
        }
    }
    fn settings(&mut self, ui: &mut Ui) {
        ui.set_width(282.);
        ui.label(small(tr("NOM DE LA TABLE")));
        ui.add(
            TextEdit::singleline(&mut self.draft.name)
                .char_limit(64)
                .desired_width(270.),
        );
        ui.horizontal(|ui| {
            ui.label(tr("Indicateur"));
            ui.add(
                TextEdit::singleline(&mut self.draft.indicator)
                    .char_limit(10)
                    .desired_width(101.),
            );
            ui.checkbox(&mut self.draft.favorite, tr("Favori"));
        });
        ui.horizontal(|ui| {
            ui.label(tr("Police"));
            ComboBox::from_id_salt("table-face")
                .width(114.)
                .selected_text(self.draft.face.label())
                .show_ui(ui, |ui| {
                    for face in Face::ALL {
                        ui.selectable_value(&mut self.draft.face, face, face.label());
                    }
                });
            ui.add(
                DragValue::new(&mut self.draft.size)
                    .range(9..=18)
                    .suffix(" pt"),
            );
        });
        ui.checkbox(
            &mut self.draft.hide_high,
            tr("Masquer les octets au-delà de 127"),
        );
        ui.horizontal(|ui| {
            ui.label(tr("Symbole de remplacement"));
            ComboBox::from_id_salt("missing-char")
                .width(48.)
                .selected_text(self.draft.fallback.to_string())
                .show_ui(ui, |ui| {
                    for c in ['·', '.', '?', '-', '□', ' '] {
                        ui.selectable_value(
                            &mut self.draft.fallback,
                            c,
                            mono(c.to_string(), colors().text),
                        );
                    }
                });
        });
        ui.separator();
        let c = self.draft.symbols[self.index];
        ui.label(mono(
            format!(
                "0x{:02X}    U+{:04X}   {}",
                self.index,
                c as u32,
                c.escape_debug()
            ),
            colors().accent,
        ));
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.input)
                    .desired_width(125.)
                    .hint_text(tr("A ou U+0041"))
                    .char_limit(14),
            );
            if ui.button(tr("Changer")).clicked() {
                match symbol(&self.input) {
                    Ok(c) => {
                        self.draft.symbols[self.index] = c;
                        self.input.clear();
                        self.error.clear();
                    }
                    Err(e) => self.error = e.to_string(),
                }
            }
        });
        ui.label(small(tr(
            "Saisissez un caractère, son code Unicode ou sa valeur décimale suivie de ,d.",
        )));
        ui.separator();
        ui.checkbox(
            &mut self.library.show_recent,
            tr("Afficher les tables récentes"),
        );
        if ui
            .add_enabled(
                self.original.is_some(),
                Button::new(tr("Supprimer du catalogue…")),
            )
            .clicked()
        {
            self.confirm_delete = true;
        }
    }
    pub fn show(&mut self, ctx: &Context, t: &mut Tab, enabled: bool) -> Option<String> {
        let mut export = None;
        let mut open = self.open;
        crate::secondary::tool(
            ctx,
            Id::unique("character-sets"),
            "Tables de caractères",
            &mut open,
            enabled,
            |window| {
                window
                    .default_pos(ctx.content_rect().center() - vec2(385., 264.))
                    .resizable(false)
            },
            |ui| {
                ui.set_width(748.);
                ui.horizontal_wrapped(|ui| {
                    self.choose(ui);
                    if ui.button(tr("Exporter CSV…")).clicked() {
                        export = Some(self.draft.csv());
                    }
                });
                ui.separator();
                ui.horizontal_top(|ui| {
                    self.matrix(ui);
                    ui.add_space(6.);
                    ui.vertical(|ui| self.settings(ui));
                });
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                } else if !self.notice.is_empty() {
                    ui.colored_label(colors().value, &self.notice);
                }
                ui.separator();
                if self.confirm_delete {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(tr("Supprimer la table enregistrée du catalogue ?"));
                        if ui.button(tr("Supprimer")).clicked()
                            && let Err(e) = self.delete(t)
                        {
                            self.error = e.to_string();
                        }
                        if ui.button(tr("Annuler")).clicked() {
                            self.confirm_delete = false;
                        }
                    });
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(small(say!("Grille de {}" => "Grid for {}", t.title())));
                        if ui.button(tr("Rétablir ASCII")).clicked() {
                            t.charset = None;
                            self.open = false;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    Button::new(tr("Enregistrer et appliquer"))
                                        .fill(colors().selection),
                                )
                                .clicked()
                                && let Err(e) = self.commit(t)
                            {
                                self.error = e.to_string();
                            }
                            if ui.button(tr("Annuler")).clicked() {
                                self.open = false;
                            }
                        });
                    });
                }
            },
        );
        self.open &= open;
        export
    }
}
