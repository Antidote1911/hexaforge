use super::*;
use crate::{dialog::Dialog, grid::Format, theme::*};
use eframe::egui::*;
use hexaforge_editor::number;

fn markdown(ui: &mut Ui, note: &str) {
    let end = note.floor_char_boundary(32 * 1024);
    let mut cache = egui_commonmark::CommonMarkCache::default();
    egui_commonmark::CommonMarkViewer::new().show(ui, &mut cache, &note[..end]);
    if end < note.len() {
        ui.label(small("Aperçu limité aux 32 premiers Kio."));
    }
}

pub struct Form {
    index: Option<usize>,
    draft: Mark,
    preview: bool,
    start: String,
    length: String,
}
impl Form {
    pub fn new(t: &Tab, index: Option<usize>) -> io::Result<Self> {
        let draft = match index {
            Some(i) => t
                .book
                .marks
                .get(i)
                .ok_or_else(|| io::Error::other("Signet introuvable"))?
                .clone(),
            None => Mark::new(t, false)?,
        };
        let start = format!("0x{:X}", t.base.display(draft.span.start));
        let length = (draft.span.end - draft.span.start).to_string();
        Ok(Self {
            index,
            draft,
            preview: true,
            start,
            length,
        })
    }
    pub fn show(&mut self, ui: &mut Ui, first: bool) -> bool {
        ui.set_width(492.);
        ui.heading(if self.index.is_none() {
            "Nouveau signet"
        } else {
            "Modifier le signet"
        });
        ui.add_space(6.);
        let draft = &mut self.draft;
        let name = ui.add(
            TextEdit::singleline(&mut draft.name)
                .desired_width(f32::INFINITY)
                .hint_text("Nom du signet"),
        );
        if first {
            name.request_focus();
        }
        ui.horizontal(|ui| {
            ui.label("Adresse");
            ui.add_enabled(
                !draft.follow,
                TextEdit::singleline(&mut self.start)
                    .font(TextStyle::Monospace)
                    .desired_width(140.),
            );
            ui.label("Longueur");
            ui.add(
                TextEdit::singleline(&mut self.length)
                    .font(TextStyle::Monospace)
                    .desired_width(114.),
            );
            ui.label(small("octets"));
        });
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("mark-kind")
                .width(125.)
                .selected_text(if draft.type_name.is_empty() {
                    "Octets"
                } else {
                    &draft.type_name
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut draft.type_name, String::new(), "Octets");
                    for &(label, _) in NUMBERS {
                        ui.selectable_value(&mut draft.type_name, label.to_string(), label);
                    }
                });
            if !draft.type_name.is_empty() {
                ui.selectable_value(&mut draft.big, false, "LE");
                ui.selectable_value(&mut draft.big, true, "BE");
            }
            ui.checkbox(&mut draft.follow, "Suivre le curseur");
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Fond");
            if ui.color_edit_button_srgb(&mut draft.bg).changed() {
                draft.attributes.auto_bg = false;
            }
            ui.label("Texte");
            if ui.color_edit_button_srgb(&mut draft.fg).changed() {
                draft.attributes.auto_fg = false;
            }
            ui.add_space(8.);
            let (bg, fg) = draft.colors();
            ui.label(
                RichText::new(Format::Hex.display(0xab, false, false))
                    .monospace()
                    .background_color(bg)
                    .color(fg),
            );
            ui.checkbox(&mut draft.hidden, "Masquer la couleur");
        });
        ui.horizontal(|ui| {
            ui.strong("Annotation");
            ui.label(small("Markdown"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.checkbox(&mut self.preview, "Aperçu");
            });
        });
        let note = ui.add(
            TextEdit::multiline(&mut draft.note)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("**Titre** · description, liste ou `valeur`"),
        );
        if self.preview && !draft.note.trim().is_empty() {
            Frame::new()
                .fill(colors().background)
                .inner_margin(9.)
                .corner_radius(4.)
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt("mark-preview")
                        .max_height(136.)
                        .show(ui, |ui| markdown(ui, &draft.note));
                });
        }
        !note.has_focus()
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        let mut mark = self.draft.clone();
        let start = if mark.follow {
            t.cursor.pos
        } else {
            t.base.parse(&self.start, t.cursor.pos, t.doc.len())?
        };
        let n = number(&self.length)?;
        let end = start
            .checked_add(n)
            .filter(|&end| end > start && end <= t.doc.len())
            .ok_or_else(|| io::Error::other("Plage vide ou hors du document"))?;
        if let Some((_, kind)) = NUMBERS.iter().find(|(name, _)| *name == mark.type_name)
            && !n.is_multiple_of(kind.width(&[]) as u64)
        {
            return Err(io::Error::other(format!(
                "La longueur doit être un multiple de {} octets",
                kind.width(&[])
            )));
        }
        mark.name = mark.name.trim().to_owned();
        if mark.name.is_empty() {
            mark.name = format!("Signet 0x{:X}", t.base.display(start));
        }
        if mark.span.end - mark.span.start != n {
            mark.attributes.array = None;
        }
        mark.span = start..end;
        mark.quick = false;
        if let Some(id) = self.index {
            let slot = t
                .book
                .marks
                .get_mut(id)
                .filter(|m| !m.locked)
                .ok_or_else(|| io::Error::other("Signet verrouillé ou absent"))?;
            *slot = mark;
        } else {
            t.book.marks.push(mark);
        }
        t.book.changed = true;
        Ok(())
    }
}

impl Store {
    pub fn menu(&self, ui: &mut Ui) -> Option<Recent> {
        let mut open = None;
        ui.menu_button(
            (
                crate::icons::Icon::Command(crate::Action::Bookmarks).atom(),
                "Fichiers annotés",
            ),
            |ui| {
                if self.books.is_empty() {
                    ui.label(small("Aucun fichier annoté"));
                }
                ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                    for b in &self.books {
                        let filename = b
                            .source
                            .path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy();
                        let name = format!(
                            "{filename}   ·   {}{}",
                            b.marks.len(),
                            if b.source.mapped { "   Régions" } else { "" }
                        );
                        if ui
                            .button(name)
                            .on_hover_text(b.source.path.display().to_string())
                            .clicked()
                        {
                            open = Some(b.source.clone());
                            ui.close();
                        }
                    }
                });
            },
        );
        open
    }
}
pub fn panel(
    ui: &mut Ui,
    t: &mut Tab,
    visible: &mut bool,
    message: &mut String,
    action: &mut Option<crate::Action>,
) -> Option<Dialog> {
    let mut prompt = None;
    ui.horizontal_wrapped(|ui| {
        ui.strong("Signets");
        ui.label(small(t.book.marks.len().to_string()));
        if ui.button("+  Ajouter").clicked() {
            match Form::new(t, None) {
                Ok(form) => prompt = Some(Dialog::Bookmark(Box::new(form))),
                Err(e) => *message = e.to_string(),
            }
        }
        ui.add(
            TextEdit::singleline(&mut t.book.filter)
                .desired_width(175.)
                .hint_text("Filtrer les signets"),
        );
        for (back, title) in [(true, "Précédent"), (false, "Suivant")] {
            if ui.button(title).clicked()
                && let Err(e) = t.next_mark(back)
            {
                *message = e.to_string();
            }
        }
        ui.menu_button("Échanger", |ui| {
            if ui.button("Importer des signets…").clicked() {
                *action = Some(crate::Action::ImportMarks);
                ui.close();
            }
            ui.separator();
            for format in exchange::Format::ALL {
                if ui
                    .add_enabled(
                        !t.book.empty() && t.save.is_none(),
                        Button::new(format.title()),
                    )
                    .on_hover_text(format.description())
                    .clicked()
                {
                    *action = Some(crate::Action::ExportMarks(format));
                    ui.close();
                }
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("×").on_hover_text("Fermer les signets").clicked() {
                *visible = false;
            }
            if ui
                .add_enabled(!t.book.empty(), Button::new("Tout effacer…"))
                .clicked()
            {
                prompt = Some(Dialog::ClearBookmarks);
            }
        });
    });
    let filter = t.book.filter.to_lowercase();
    let rows: Vec<usize> = t
        .book
        .marks
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            filter.is_empty()
                || m.name.to_lowercase().contains(&filter)
                || m.note.to_lowercase().contains(&filter)
        })
        .map(|(i, _)| i)
        .collect();
    if rows.is_empty() {
        ui.label(small(if t.book.empty() {
            "Ajoutez un signet sur le curseur ou la sélection."
        } else {
            "Aucun signet correspondant."
        }));
        return prompt;
    }
    let mut remove = None;
    let mut lock = None;
    let mut hide = None;
    let mut go = None;
    let mut move_to = None;
    let width = ui.available_width();
    ScrollArea::both()
        .id_salt("book-list")
        .show_rows(ui, 27., rows.len(), |ui, range| {
            for &id in &rows[range] {
                let m = &t.book.marks[id];
                let span = m.span(t.cursor.pos);
                let row = ui
                    .push_id(id, |ui| {
                        ui.horizontal(|ui| {
                            let (rect, grip) =
                                ui.allocate_exact_size(vec2(17., 25.), Sense::drag());
                            crate::icons::Icon::Grip.draw(
                                ui.painter(),
                                rect.center(),
                                15.,
                                colors().muted,
                            );
                            grip.dnd_set_drag_payload(id);
                            grip.on_hover_cursor(CursorIcon::Grab);
                            let (bg, fg) = m.colors();
                            let label = RichText::new(&m.name).background_color(bg).color(fg);
                            let response = ui
                                .add_sized([168., 26.], Button::new(label).frame(false).truncate())
                                .on_hover_ui(|ui| {
                                    ui.set_max_width(370.);
                                    ui.strong(&m.name);
                                    if !m.note.is_empty() {
                                        ui.separator();
                                        markdown(ui, &m.note);
                                    }
                                });
                            if response.clicked() {
                                go = Some(span.clone());
                            }
                            ui.add_sized(
                                [160., 26.],
                                Label::new(mono(
                                    format!(
                                        "0x{:08X}   {} o",
                                        t.base.display(span.start),
                                        span.end - span.start
                                    ),
                                    colors().accent,
                                ))
                                .truncate(),
                            );
                            let value = m.value(t);
                            ui.add_sized(
                                [(width - 730.).max(125.), 26.],
                                Label::new(mono(&value, colors().text)).truncate(),
                            )
                            .on_hover_text(&value);
                            if ui
                                .add_enabled(
                                    !span.is_empty() && span.end <= t.doc.len(),
                                    Button::new("Vue").small(),
                                )
                                .on_hover_text(
                                    "Ouvrir cette plage dans un nouvel onglet en lecture seule",
                                )
                                .clicked()
                            {
                                *action = Some(crate::Action::MarkRange(id));
                            }
                            if ui
                                .small_button(if m.hidden { "Afficher" } else { "Masquer" })
                                .clicked()
                            {
                                hide = Some(id);
                            }
                            if ui
                                .small_button(if m.locked {
                                    "Déverrouiller"
                                } else {
                                    "Verrouiller"
                                })
                                .clicked()
                            {
                                lock = Some(id);
                            }
                            if ui
                                .add_enabled(!m.locked, Button::new("Modifier").small())
                                .clicked()
                                && let Ok(f) = Form::new(t, Some(id))
                            {
                                prompt = Some(Dialog::Bookmark(Box::new(f)));
                            }
                            if ui
                                .add_enabled(!m.locked, Button::new("×").small())
                                .on_hover_text("Supprimer")
                                .clicked()
                            {
                                remove = Some(id);
                            }
                        });
                    })
                    .response;
                if let Some(from) = row.dnd_hover_payload::<usize>()
                    && *from != id
                {
                    ui.painter()
                        .hline(row.rect.x_range(), row.rect.top(), (2., colors().accent));
                }
                if let Some(from) = row.dnd_release_payload::<usize>() {
                    move_to = Some((*from, id));
                }
            }
        });
    if let Some(r) = go {
        if r.end <= t.doc.len() {
            t.cursor.select(r);
            t.reason = Some("Signet");
        } else {
            *message = "Ce signet est hors du document".into();
        }
    }
    let book = &mut t.book;
    if let Some(id) = remove {
        book.marks.remove(id);
        book.changed = true;
    } else if let Some(id) = lock {
        book.marks[id].locked ^= true;
        book.changed = true;
    } else if let Some(id) = hide {
        book.marks[id].hidden ^= true;
        book.changed = true;
    } else if let Some((from, to)) = move_to
        && from < book.marks.len()
        && from != to
        && !book.marks[from].locked
    {
        let entry = book.marks.remove(from);
        book.marks.insert(to, entry);
        book.changed = true;
    }
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    #[test]
    fn typed_bookmarks_validate_arrays_and_follow_the_cursor() -> io::Result<()> {
        let mut t = Tab {
            doc: Document::from_bytes(vec![1, 0, 2, 0, 3, 0], Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(0..4);
        let mut form = Form::new(&t, None)?;
        form.draft.name = "Mesures".into();
        form.draft.type_name = "UInt16".into();
        form.draft.follow = true;
        form.apply(&mut t)?;
        assert_eq!(t.book.marks[0].value(&t), "UInt16 LE   1, 2");
        t.cursor.go(2, false, 6);
        assert_eq!(t.book.marks[0].value(&t), "UInt16 LE   2, 3");
        let mut edit = Form::new(&t, Some(0))?;
        edit.length = "3".into();
        assert!(edit.apply(&mut t).is_err());
        edit.length = "4".into();
        edit.draft.big = true;
        edit.draft.note = "Échantillon".into();
        edit.apply(&mut t)?;
        assert_eq!(t.book.marks[0].value(&t), "UInt16 BE   512, 768");
        assert!(t.book.tooltip(3, 2).contains("Échantillon"));
        assert!(t.book.highlight(2, 0..6)[1].is_none());
        assert!(t.book.highlight(2, 0..6)[3].is_some());
        assert!(!t.doc.dirty());
        Ok(())
    }
}
