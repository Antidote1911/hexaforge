use crate::interface::say;
use crate::interface::tr;
use crate::{
    Tab,
    addressing::Base,
    job::Job,
    query::Pattern,
    tab::hex_string,
    table::{Column, Data, Format, Table, Value},
    theme::*,
    widgets::progress,
};
use eframe::egui::*;
use hexaforge_core::Snapshot;
use hexaforge_search::catalog;
use serde::Deserialize;
use std::{
    io::{self, Read},
    ops::Range,
    path::PathBuf,
    time::Duration,
};

const FORMATS: &str = include_str!("../../../examples/constantes/formats.json");
const MAX_JSON: usize = 4 << 20;

#[derive(Deserialize)]
struct Group {
    name: String,
    values: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    name: String,
    value: String,
    #[serde(default)]
    desc: String,
}
struct Constant {
    group: usize,
    item: Entry,
    pattern: Pattern,
}
#[derive(Default)]
struct Catalog {
    groups: Vec<String>,
    entries: Vec<Constant>,
}
impl Catalog {
    fn add(&mut self, data: &str) -> io::Result<()> {
        let data = data.trim_start_matches('\u{feff}').trim_start();
        let groups: Vec<Group> = if data.starts_with('[') {
            serde_json::from_str(data)?
        } else {
            vec![serde_json::from_str(data)?]
        };
        if groups.is_empty() {
            return Err(io::Error::other(tr("Catalogue vide")));
        }
        for group in groups {
            if group.name.trim().is_empty() || group.name.len() > 512 || group.values.is_empty() {
                return Err(io::Error::other(tr(
                    "Nom de groupe manquant, trop long ou groupe vide",
                )));
            }
            if group.values.len() + self.entries.len() > catalog::MAX_PATTERNS {
                return Err(io::Error::other(tr(
                    "Maximum de 4 096 constantes par recherche",
                )));
            }
            let id = self
                .groups
                .iter()
                .position(|g| *g == group.name)
                .unwrap_or_else(|| {
                    self.groups.push(group.name.clone());
                    self.groups.len() - 1
                });
            for item in group.values {
                if item.name.trim().is_empty()
                    || item.name.len() > 512
                    || item.desc.len() > 4096
                    || item.value.len() > 16384
                {
                    return Err(io::Error::other(say!(
                        "Entrée vide ou trop longue dans « {} »" => "Entry is empty or too long in “{}”",
                        group.name
                    )));
                }
                let pattern = Pattern::signature(&item.value).map_err(|e| {
                    io::Error::other(format!("{} · {} — {e}", group.name, item.name))
                })?;
                self.entries.push(Constant {
                    group: id,
                    item,
                    pattern,
                });
            }
        }
        Ok(())
    }
    fn load(paths: &[PathBuf]) -> io::Result<Self> {
        let mut catalog = Self::default();
        if paths.is_empty() {
            catalog.add(FORMATS)?;
        }
        let mut budget = MAX_JSON;
        for path in paths {
            if !path.is_file() {
                return Err(io::Error::other(say!(
                    "Fichier attendu — {}" => "Expected a file — {}",
                    path.display()
                )));
            }
            let mut input = String::new();
            std::fs::File::open(path)?
                .take(budget as u64 + 1)
                .read_to_string(&mut input)?;
            budget = budget
                .checked_sub(input.len())
                .ok_or_else(|| io::Error::other(tr("Catalogues limités à 4 Mio au total")))?;
            catalog
                .add(&input)
                .map_err(|e| io::Error::other(format!("{} — {e}", path.display())))?;
        }
        Ok(catalog)
    }
    fn search(
        self,
        data: &Snapshot,
        range: Range<u64>,
        alignment: u64,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<List> {
        let patterns: Vec<_> = self.entries.iter().map(|e| e.pattern.masked()).collect();
        let found = catalog::search(data, range.clone(), &patterns, alignment, |n, total| {
            progress(((n as u128 * 90) / (total.max(1) as u128)) as u64, 100)
        })?;
        let n = found.hits.len();
        let mut hits = Vec::with_capacity(n);
        for (i, h) in found.hits.into_iter().enumerate() {
            if i.is_multiple_of(512) && !progress((90 + 10 * i / n) as u64, 100) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            hits.push(Hit {
                span: h.start..h.start + h.data.len() as u64,
                id: h.id,
                value: hex_string(&h.data),
            });
        }
        if !progress(100, 100) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        Ok(List {
            catalog: self,
            hits,
            truncated: found.truncated,
            range,
            alignment,
        })
    }
}
struct Hit {
    span: Range<u64>,
    id: usize,
    value: String,
}
struct List {
    catalog: Catalog,
    hits: Vec<Hit>,
    truncated: bool,
    range: Range<u64>,
    alignment: u64,
}
impl List {
    fn filter(&self, group: Option<usize>, text: &str) -> Vec<usize> {
        let needle = text.trim().to_lowercase();
        let hex = hexaforge_editor::parse_bytes(&needle)
            .ok()
            .map(|b| hex_string(&b))
            .unwrap_or_else(|| needle.to_uppercase());
        let meta: Vec<_> = self
            .catalog
            .entries
            .iter()
            .map(|e| {
                needle.is_empty()
                    || [&self.catalog.groups[e.group], &e.item.name, &e.item.desc]
                        .iter()
                        .any(|s| s.to_lowercase().contains(&needle))
            })
            .collect();
        self.hits
            .iter()
            .enumerate()
            .filter_map(|(i, h)| {
                let entry = &self.catalog.entries[h.id];
                (group.is_none_or(|g| g == entry.group) && (meta[h.id] || h.value.contains(&hex)))
                    .then_some(i)
            })
            .collect()
    }
}
struct Rows<'a> {
    list: &'a List,
    indices: &'a [usize],
    base: Base,
}
impl Data for Rows<'_> {
    fn len(&self) -> usize {
        self.indices.len()
    }
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: [Column; 6] = [
            Column::new("Adresse", 135., Format::Address),
            Column::new("Groupe", 130., Format::Text),
            Column::new("Constante", 170., Format::Text),
            Column::new("Octets", 82., Format::Decimal),
            Column::new("Valeur", 240., Format::Text),
            Column::new("Description", 245., Format::Text),
        ];
        &COLUMNS
    }
    fn get(&self, row: usize, col: usize) -> Value<'_> {
        let hit = &self.list.hits[self.indices[row]];
        let c = &self.list.catalog.entries[hit.id];
        match col {
            0 => Value::Integer(self.base.display(hit.span.start)),
            1 => Value::Text(&self.list.catalog.groups[c.group]),
            2 => Value::Text(&c.item.name),
            3 => Value::Integer(hit.span.end - hit.span.start),
            4 => Value::Text(&hit.value),
            _ => Value::Text(&c.item.desc),
        }
    }
}

#[derive(Default)]
pub struct Search {
    files: Vec<PathBuf>,
    job: Option<Job<List>>,
    run: Option<u64>,
    scope: Option<Range<u64>>,
    alignment: u64,
    result: Option<List>,
    table: Table,
    group: Option<usize>,
    filter: String,
    indices: Vec<usize>,
    error: String,
}

impl Search {
    fn reset(&mut self) {
        self.job = None;
        self.run = None;
        self.result = None;
        self.indices.clear();
        self.group = None;
        self.table.invalidate();
        self.error.clear();
    }
    pub fn invalidate(&mut self, revision: u64) {
        if self.run.is_some_and(|r| r != revision) {
            self.reset();
            self.scope = None;
            self.error = tr("Document modifié. Relancez la recherche de constantes.").into();
        }
    }
    fn start(&mut self, doc: &hexaforge_core::Document) {
        self.reset();
        self.run = Some(doc.revision());
        let paths = self.files.clone();
        let range = self.scope.clone().unwrap_or(0..doc.len());
        let source = doc.snapshot().clone();
        let alignment = self.alignment.max(1);
        self.job = Some(Job::named(tr("Recherche de constantes"), move |progress| {
            Catalog::load(&paths)?.search(&source, range, alignment, progress)
        }));
    }
    fn poll(&mut self) {
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Err(e) => self.error = e.to_string(),
                Ok(list) => {
                    self.indices = list.filter(self.group, &self.filter);
                    self.result = Some(list);
                    self.table.invalidate();
                }
            }
        }
    }
}

pub fn show(ui: &mut Ui, t: &mut Tab, visible: &mut bool) {
    ui.set_min_height(ui.available_height());
    let state = &mut t.constants;
    state.alignment = state.alignment.max(1);
    state.invalidate(t.doc.revision());
    state.poll();
    let mut launch = false;
    let selection = t.cursor.selection(t.doc.len());
    ui.horizontal_wrapped(|ui| {
        ui.strong(tr("Constantes"));
        if ui
            .add_enabled(state.job.is_none(), Button::new(tr("Catalogues…")))
            .on_hover_text(tr("Choisir un ou plusieurs fichiers JSON"))
            .clicked()
            && let Some(files) = crate::locations::Constants
                .dialog()
                .add_filter(tr("Catalogue JSON"), &["json"])
                .pick_files()
        {
            state.reset();
            state.files = files;
            state.filter.clear();
        }
        match state.files.as_slice() {
            [] => {
                ui.label(small(tr("Formats intégrés")));
            }
            paths => {
                let name = if paths.len() == 1 {
                    paths[0]
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string()
                } else {
                    say!("{} catalogues" => "{} catalogs", paths.len())
                };
                ui.add(Label::new(small(name)).truncate()).on_hover_text(
                    paths
                        .iter()
                        .take(8)
                        .map(|p| p.display().to_string())
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                if ui.small_button(tr("Formats intégrés")).clicked() {
                    state.reset();
                    state.files.clear();
                    state.filter.clear();
                }
            }
        }
        ui.label(tr("Alignement"));
        ui.add(
            DragValue::new(&mut state.alignment)
                .range(1..=1 << 30)
                .suffix(tr(" o")),
        )
        .on_hover_text(tr("Offsets physiques multiples de cette valeur"));
        let mut limited = state.scope.is_some();
        if ui
            .add_enabled(
                limited || selection.is_some(),
                Checkbox::new(&mut limited, tr("Sélection")),
            )
            .changed()
        {
            state.scope = selection.clone().filter(|_| limited);
        }
        if limited
            && ui
                .add_enabled(selection.is_some(), Button::new(tr("Actualiser")))
                .clicked()
        {
            state.scope = selection;
        }
        if let Some(job) = state.job.as_ref() {
            progress(ui, "Recherche", job);
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        } else {
            launch = ui
                .add_enabled(
                    !t.doc.is_empty(),
                    Button::new(tr("Rechercher")).fill(colors().selection),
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
    if launch {
        state.start(&t.doc);
    }
    if !state.error.is_empty() {
        ui.colored_label(colors().warning, &state.error);
    }
    let Some(list) = &state.result else {
        if state.job.is_none() && state.error.is_empty() {
            ui.label(small(tr("Les formats intégrés reconnaissent des signatures d’images, d’archives et de fichiers audio. Vous pouvez charger vos propres groupes JSON.")));
        }
        return;
    };
    ui.horizontal_wrapped(|ui|{
        let old=state.group;
        ComboBox::from_id_salt("constant-group").width(152.)
            .selected_text(old.map_or(tr("Tous les groupes"),|g|&list.catalog.groups[g]))
            .show_ui(ui,|ui|{
                ui.selectable_value(&mut state.group,None,tr("Tous les groupes"));
                for (i,name) in list.catalog.groups.iter().enumerate(){ui.selectable_value(&mut state.group,Some(i),name);}
            });
        let mut filter=ui.add(TextEdit::singleline(&mut state.filter).hint_text(tr("Nom, description ou octets")).desired_width(218.).char_limit(1024)).changed() || state.group!=old;
        if !state.filter.is_empty() && ui.small_button(tr("Effacer")).clicked(){state.filter.clear();filter=true;}
        if filter {state.indices=list.filter(state.group,&state.filter);state.table.invalidate();}
        ui.label(mono(say!("{} / {} résultats" => "{} / {} results",state.indices.len(),list.hits.len()),colors().accent));
        ui.label(small(say!("{} motifs" => "{} patterns",list.catalog.entries.len())));
        if list.truncated {ui.colored_label(colors().warning,tr("Résultats partiels")).on_hover_text(tr("Limite de 100 000 résultats ou de 8 Mio d’octets atteinte. Réduisez la plage ou le catalogue."));}
        if list.alignment!=state.alignment || state.scope.clone().unwrap_or(0..t.doc.len())!=list.range{ui.colored_label(colors().warning,tr("Relancer pour actualiser"));}
    });
    let rows = Rows {
        list,
        indices: &state.indices,
        base: t.base,
    };
    if let Some(i) = state.table.show(ui, &rows, "Occurrences") {
        let span = list.hits[state.indices[i]].span.clone();
        t.clear_columns();
        t.cursor.select(span);
        t.reason = Some(tr("Constante"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalogs_mix_strings_numbers_groups_and_actual_values() -> io::Result<()> {
        let mut c = Catalog::default();
        c.add(r#"{"name":"Mesures","values":[{"name":"Vitesse","value":"u16le(513) 3?","desc":"valeur décimale"}]}"#)?;
        c.add(r#"[{"name":"État","values":[{"name":"Minimum","value":"s8(-1)"}]},{"name":"Mesures","values":[{"name":"Format","value":"u24be(66051)"}]}]"#)?;
        let data = Snapshot::bytes(vec![1, 2, 0x33, 255, 1, 2, 3]);
        let result = c.search(&data, 0..7, 1, &mut |_, _| true)?;
        assert_eq!(result.hits.len(), 3);
        assert_eq!(result.hits[0].value, "01 02 33");
        assert_eq!(result.filter(Some(0), ""), [0, 2]);
        assert_eq!(result.filter(None, "ÉTAT"), [1]);
        assert_eq!(result.filter(None, "DÉCIMALE"), [0]);
        assert_eq!(result.filter(Some(0), "FF"), Vec::<usize>::new());
        assert_eq!(result.filter(None, "010233"), [0]);
        Ok(())
    }
    #[test]
    fn embedded_examples_match_headers_and_invalid_dictionaries_are_rejected() -> io::Result<()> {
        let data = Snapshot::bytes(b"GIF89aPK\x03\x04".to_vec());
        let list = Catalog::load(&[])?.search(&data, 0..10, 2, &mut |_, _| true)?;
        assert_eq!(list.hits.len(), 2);
        for bad in [
            "[]",
            "{}",
            r#"{"name":"X","values":[]}"#,
            r#"{"name":"X","values":[{"name":"vides","value":"????"}]}"#,
        ] {
            assert!(Catalog::default().add(bad).is_err());
        }
        Ok(())
    }
    #[test]
    fn edited_document_releases_hits_and_the_frozen_selection() {
        let mut s = Search {
            run: Some(4),
            scope: Some(2..7),
            indices: vec![0, 1],
            ..Default::default()
        };
        s.invalidate(5);
        assert!(s.run.is_none() && s.scope.is_none() && s.indices.is_empty());
    }
}
