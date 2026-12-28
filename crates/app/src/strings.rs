use crate::converters::symbols::{self, name as symbol};
use crate::interface::say;
use crate::interface::tr;
use crate::table::{Column, Data, Format, Table, Value};
use crate::{Tab, job::Job, theme::*, widgets::progress};
use eframe::egui::*;
use hexaforge_editor::text::strings::{List, MAX_ROWS, Options};
use std::{io, ops::Range, time::Duration};

struct Run {
    revision: u64,
    options: Options,
    range: Range<u64>,
}
#[derive(Default)]
pub struct Strings {
    options: Options,
    within: bool,
    scope: Option<Range<u64>>,
    run: Option<Run>,
    job: Option<Job<List>>,
    list: Option<List>,
    table: Table,
    message: String,
}
impl Strings {
    pub fn invalidate(&mut self, revision: u64) {
        if self.run.as_ref().is_some_and(|r| r.revision != revision) {
            self.job = None;
            self.list = None;
            self.table.invalidate();
            self.run = None;
            self.scope = None;
            self.within = false;
            self.message = tr("Le contenu a changé. Relancez l’extraction.").into();
        }
    }
    pub(crate) fn start(&mut self, doc: &hexaforge_core::Document) -> io::Result<()> {
        let range = if self.within {
            self.scope
                .clone()
                .ok_or_else(|| io::Error::other(tr("Sélectionnez une plage à examiner")))?
        } else {
            0..doc.len()
        };
        let options = self.options.clone();
        let data = doc.snapshot().clone();
        self.message.clear();
        self.list = None;
        self.table.invalidate();
        self.run = Some(Run {
            revision: doc.revision(),
            options: options.clone(),
            range: range.clone(),
        });
        self.job = Some(Job::named(tr("Extraction de chaînes"), move |progress| {
            options.scan(&data, range, progress)
        }));
        Ok(())
    }
    fn poll(&mut self, ui: &mut Ui) {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(hits) => self.list = Some(hits),
                Err(e) => self.message = e.to_string(),
            }
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
    fn menu(&mut self, ui: &mut Ui) {
        let response = ui.button("Classes…");
        Popup::menu(&response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(232.);
                ui.strong(tr("Caractères admis"));
                let c = &mut self.options.classes;
                ui.checkbox(&mut c.letters, tr("Lettres et accents"));
                ui.checkbox(&mut c.digits, tr("Chiffres et nombres"));
                ui.checkbox(&mut c.punctuation, tr("Ponctuation"));
                ui.checkbox(&mut c.symbols, tr("Symboles"));
                ui.checkbox(&mut c.spaces, tr("Espaces"));
                ui.checkbox(&mut c.tabs, tr("Tabulations"));
                ui.checkbox(&mut c.newlines, tr("Retours à la ligne"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(tr("Lignes conservées"));
                    ui.add(DragValue::new(&mut self.options.limit).range(1..=MAX_ROWS));
                });
                if ui.button(tr("Réinitialiser les classes")).clicked() {
                    *c = Default::default();
                }
            });
    }
}
struct Extracted<'a> {
    list: &'a List,
    base: crate::addressing::Base,
}
impl Data for Extracted<'_> {
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: [Column; 5] = [
            Column::new("Adresse", 145., Format::Address),
            Column::new("Octets", 83., Format::Decimal),
            Column::new("Caractères", 97., Format::Decimal),
            Column::new("Fin", 54., Format::Text),
            Column::new("Aperçu", 300., Format::Text),
        ];
        &COLUMNS
    }
    fn len(&self) -> usize {
        self.list.entries.len()
    }
    fn get(&self, row: usize, column: usize) -> Value<'_> {
        let r = &self.list.entries[row];
        match column {
            0 => Value::Integer(self.base.display(r.range.start)),
            1 => Value::Integer(r.range.end - r.range.start),
            2 => Value::Integer(r.chars),
            3 => Value::Text(if r.terminated { "NUL" } else { "—" }),
            _ => Value::Text(&r.preview),
        }
    }
}
pub fn show(ui: &mut Ui, t: &mut Tab, visible: &mut bool, message: &mut String) {
    ui.set_min_height(ui.available_height());
    let state = &mut t.strings;
    state.poll(ui);
    let len = t.doc.len();
    let selection = t.cursor.selection(len);
    let mut launch = false;
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Chaînes"));
        crate::encodings::select(ui, "strings-encoding", 126., &mut state.options.encoding);
        ui.label("Minimum");
        ui.add(DragValue::new(&mut state.options.min).range(1..=1_000_000))
            .on_hover_text(tr("Nombre de caractères Unicode"));
        ui.checkbox(&mut state.options.nul, tr("Fin NUL"))
            .on_hover_text(tr("Exiger un zéro après la chaîne, sans le sélectionner"));
        state.menu(ui);
        let scope = ui.add_enabled(
            selection.is_some() || state.within,
            Checkbox::new(&mut state.within, tr("Sélection")),
        );
        if scope.changed() {
            state.scope = selection.clone().filter(|_| state.within);
        }
        if let Some(range) = &state.scope {
            scope.on_hover_text(format!(
                "0x{:X} – 0x{:X}",
                t.base.display(range.start),
                t.base.display(range.end - 1)
            ));
            if ui
                .add_enabled(selection.is_some(), Button::new(tr("Actualiser")))
                .on_hover_text(tr("Fixer la recherche sur la sélection actuelle"))
                .clicked()
            {
                state.scope = selection;
            }
        }
        if state.job.is_none() {
            launch = ui
                .add_enabled(
                    len > 0,
                    Button::new(crate::interface::command("Extraire")).fill(colors().selection),
                )
                .clicked();
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.button("×").on_hover_text(tr("Fermer")).clicked() {
                *visible = false;
                state.job = None;
            }
        });
    });
    ui.horizontal_wrapped(|ui| {
        let r = ui
            .add(
                TextEdit::singleline(&mut state.options.pattern)
                    .font(TextStyle::Monospace)
                    .hint_text(tr("Expression régulière complète"))
                    .desired_width(270.),
            )
            .on_hover_text(tr("Le filtre s’applique à la chaîne entière. Exemple  .*journal.*"));
        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            launch = true;
        }
        ui.checkbox(&mut state.options.ignore_case, tr("Ignorer la casse"));
        if let Some(job) = state.job.as_ref() {
            progress(ui, "Extraction", job);
        }
        if let Some(list) = &state.list {
            ui.separator();
            if list.total > list.entries.len() as u64 {
                ui.colored_label(
                    colors().warning,
                    say!("{} affichées sur {}" => "{} of {} shown", list.entries.len(), list.total),
                );
            } else {
                ui.colored_label(
                    colors().value,
                    if list.total == 1 {
                        tr("1 résultat").to_owned()
                    } else {
                        say!("{} résultats" => "{} results", list.total)
                    },
                );
            }
            if list.excluded > 0 {
                ui.colored_label(
                    colors().warning,
                    say!("{} au-delà de 1 Mio ignorées par le filtre" => "{} over 1 MiB ignored by the filter", list.excluded),
                );
            }
            if let Some(run) = &state.run {
                let current = if state.within {
                    state.scope.clone()
                } else {
                    Some(0..len)
                };
                if state.options != run.options || current.as_ref() != Some(&run.range) {
                    ui.colored_label(colors().warning, tr("Relancer pour actualiser"));
                }
            }
        }
    });
    if launch && let Err(err) = state.start(&t.doc) {
        state.message = err.to_string();
    }
    if !state.message.is_empty() {
        ui.colored_label(colors().warning, &state.message);
        return;
    }
    let (Some(run), Some(list)) = (&state.run, &state.list) else {
        if state.job.is_none() {
            ui.label(small(tr(
                "Choisissez un encodage, puis lancez l’extraction.",
            )));
        }
        return;
    };
    if list.entries.is_empty() {
        ui.label(small(tr("Aucune chaîne ne correspond à ces critères.")));
        return;
    }
    ui.separator();
    let mut copy = None;
    let selected = state.table.selected();
    ui.horizontal_wrapped(|ui| {
        ui.label(small(tr(run.options.encoding.name())));
        if ui
            .add_enabled(
                selected.is_some(),
                Button::new(tr("Copier la chaîne entière")),
            )
            .clicked()
        {
            copy = selected.map(|i| (i, false));
        }
        let symbol = selected.filter(|&i| {
            let row = &list.entries[i];
            row.chars <= symbols::MAX_INPUT as u64 && symbols::candidate(&row.preview)
        });
        if ui
            .add_enabled(
                symbol.is_some(),
                Button::new(tr("Copier le symbole décodé")),
            )
            .on_hover_text(tr("Nom Rust, C++ Itanium, MSVC ou D"))
            .clicked()
        {
            copy = symbol.map(|i| (i, true));
        }
    });
    let results = Extracted { list, base: t.base };
    if let Some(i) = state.table.show(ui, &results, tr("Résultats")) {
        t.cursor.select(list.entries[i].range.clone());
        t.reason = Some(tr("Chaîne extraite"));
    }
    if let Some((i, decode)) = copy {
        let value = list.entries[i]
            .text(t.doc.snapshot(), run.options.encoding)
            .and_then(|text| {
                if decode {
                    symbol(&text).ok_or_else(|| {
                        io::Error::other(tr("Aucun symbole Rust, C++ Itanium, MSVC ou D reconnu"))
                    })
                } else {
                    Ok(text)
                }
            });
        match value {
            Ok(text) => {
                ui.ctx().copy_text(text);
                *message = if decode {
                    tr("Nom décodé copié")
                } else {
                    tr("Chaîne copiée")
                }
                .into();
            }
            Err(err) => *message = err.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn symbol_formats() {
        assert_eq!(super::symbol("_Z3fooi").as_deref(), Some("foo(int)"));
        assert_eq!(
            super::symbol("_ZN4demo4main17h0123456789abcdefE").as_deref(),
            Some("demo::main")
        );
        assert!(super::symbol("notes du projet").is_none());
    }
}
