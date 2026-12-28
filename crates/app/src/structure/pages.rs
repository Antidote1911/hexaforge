use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::job::Job;
use hexaforge_models::language::Page;
use std::{collections::BTreeMap, io};

pub(super) enum Row {
    Single(usize),
    Repeated(String, Vec<usize>),
}

// Only the tree groups repeated declarations. Each occurrence keeps its own
// address, parent and path in the report, including interleaved declarations.
#[derive(Default)]
pub(super) struct Groups(BTreeMap<String, Vec<Row>>);

fn base_name(name: &str) -> Option<&str> {
    let (base, index) = name.strip_suffix(']')?.rsplit_once('[')?;
    (!base.is_empty() && index.parse::<u64>().is_ok()).then_some(base)
}

impl Groups {
    pub(super) fn collect(&mut self, parent: &Field) {
        let mut positions = BTreeMap::<&str, Vec<usize>>::new();
        for (i, f) in parent.children.iter().enumerate() {
            if let Some(base) = base_name(&f.name) {
                positions.entry(base).or_default().push(i);
            }
            if !f.children.is_empty() {
                self.collect(f);
            }
        }
        positions.retain(|_, indices| indices.len() > 1);
        if positions.is_empty() {
            return;
        }
        let mut rows = vec![];
        for (i, f) in parent.children.iter().enumerate() {
            if let Some(base) = base_name(&f.name)
                && let Some(indices) = positions.get_mut(base)
            {
                if indices.first() == Some(&i) {
                    rows.push(Row::Repeated(base.into(), std::mem::take(indices)));
                }
            } else {
                rows.push(Row::Single(i));
            }
        }
        self.0.insert(parent.path.clone(), rows);
    }

    pub(super) fn rows(&self, parent: &Field) -> Option<&[Row]> {
        self.0.get(&parent.path).map(Vec::as_slice)
    }
}

pub(super) fn grouped<'a>(
    ui: &mut Ui,
    parent: &'a Field,
    state: &mut ResponseState<'a, '_>,
    rows: &[Row],
    reveal: Option<usize>,
) {
    let visible = reveal.and_then(|index| {
        rows.iter().position(|row| match row {
            Row::Single(i) => *i == index,
            Row::Repeated(_, indices) => indices.contains(&index),
        })
    });
    let range = view::page(ui, rows.len(), state.view.size, visible);
    for row in &rows[range] {
        match row {
            Row::Single(i) => node(ui, &parent.children[*i], parent, state),
            Row::Repeated(name, indices) => {
                let item = reveal.and_then(|index| indices.iter().position(|&i| i == index));
                CollapsingHeader::new(
                    RichText::new(format!("{name}  ·  {} occurrences", indices.len()))
                        .color(colors().value)
                        .strong(),
                )
                .id_salt(("duplicates", &parent.path, name))
                .open(state.expand.or(item.map(|_| true)))
                .show(ui, |ui| {
                    let range = view::page(ui, indices.len(), state.view.size, item);
                    for &i in &indices[range] {
                        node(ui, &parent.children[i], parent, state);
                    }
                });
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Loader {
    job: Option<Job<Report>>,
    pub groups: Groups,
}

impl Loader {
    pub(super) fn reset(&mut self, report: &Report) {
        *self = Self::default();
        if matches!(report.model, Model::Source(_)) {
            self.groups.collect(&report.root);
        }
    }
    pub(super) fn request(&mut self, report: Arc<Report>, path: String, start: u64, size: usize) {
        if self.job.is_none() {
            self.job = Some(Job::named(
                tr("Lecture d’une page du modèle"),
                move |progress| {
                    report
                        .load_page(&path, start, size as u64, progress)
                        .map_err(io::Error::other)
                },
            ));
        }
    }
    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }
}

impl Structure {
    pub(super) fn poll_page(&mut self, ui: &mut Ui, revision: u64, message: &mut String) {
        if let Some(result) = Job::poll(&mut self.loader.job) {
            match result {
                Ok(report) if report.revision == revision => {
                    let cursor = self.last_cursor;
                    // Replaying a page does not change the report source or the field paths.
                    let visuals = std::mem::take(&mut self.visuals);
                    self.apply(report);
                    self.visuals = visuals;
                    self.last_cursor = cursor;
                }
                Ok(_) => (),
                Err(e) => *message = say!("Page non chargée — {e}" => "Page not loaded — {e}"),
            }
        }
        if let Some(job) = &self.loader.job {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(small(tr("Lecture en cours")));
                if ui.small_button(tr("Annuler")).clicked() {
                    job.cancel();
                }
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(32));
        }
    }
}

fn navigation(ui: &mut Ui, page: &Page, size: u64, at: Option<u64>) -> Option<u64> {
    let mut go = None;
    ui.spacing_mut().item_spacing.x = 3.;
    if !page.array {
        if page.loaded.is_empty() && ui.button(tr("Charger")).clicked() {
            go = Some(0);
        }
        return go;
    }
    let pages = page.total.div_ceil(size);
    let mut number = page.loaded.start / size + 1;
    let empty = page.loaded.is_empty();
    let start = (number - 1) * size;
    let resized = !empty && page.loaded != (start..start.saturating_add(size).min(page.total));
    if ui
        .add_enabled(!empty && number > 1, Button::new("‹"))
        .on_hover_text(tr("Page précédente"))
        .clicked()
    {
        go = Some((number - 2) * size);
    }
    let id = ui.make_persistent_id("numero");
    let mut target = ui
        .data_mut(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| number.to_string());
    let input = ui
        .add(
            TextEdit::singleline(&mut target)
                .desired_width(50.)
                .char_limit(20)
                .font(TextStyle::Monospace),
        )
        .on_hover_text(say!("Saisir une page entre 1 et {pages}, puis Entrée" => "Enter a page from 1 to {pages}, then press Enter"));
    if input.lost_focus() {
        if ui.input(|i| i.key_pressed(Key::Enter))
            && let Ok(n) = target.parse::<u64>()
        {
            number = n.clamp(1, pages);
            go = Some((number - 1) * size);
        }
        ui.data_mut(|d| d.remove::<String>(id));
    } else if input.has_focus() {
        ui.data_mut(|d| d.insert_temp(id, target));
    }
    ui.label(small(format!("/ {pages}")));
    if ui
        .add_enabled(
            empty || number < pages,
            Button::new(if empty { tr("Charger") } else { "›" }),
        )
        .on_hover_text(if empty {
            tr("Charger les premiers éléments")
        } else {
            tr("Page suivante")
        })
        .clicked()
    {
        go = Some(if empty { 0 } else { number * size });
    }
    if resized
        && ui
            .small_button(tr("Actualiser"))
            .on_hover_text(tr("Recharger avec la nouvelle taille de page"))
            .clicked()
    {
        go = Some(start);
    }
    if let Some(index) = at
        && !page.loaded.contains(&index)
        && ui
            .small_button(tr("Ici"))
            .on_hover_text(say!("Charger la page de l’élément [{index}] au curseur" => "Load the page for item [{index}] at the cursor"))
            .clicked()
    {
        go = Some(index / size * size);
    }
    go
}

pub(super) fn row<'a>(
    ui: &mut Ui,
    f: &'a Field,
    page: &Page,
    display: &str,
    state: &mut ResponseState<'a, '_>,
    reveal: bool,
) -> Response {
    let color = if state.selected.is_some_and(|s| std::ptr::eq(f, s)) {
        colors().accent
    } else {
        colors().value
    };
    let label = RichText::new(format!("{display}  ·  {}", f.value))
        .strong()
        .color(color);
    let open = state.expand.or(reveal.then_some(true));
    let flat = state.view.flat();
    let mut body = |ui: &mut Ui| {
        if page.array || page.loaded.is_empty() {
            let at = f
                .range
                .contains(&state.at)
                .then(|| (state.at - f.range.start) / page.stride);
            let mut selected = None;
            ui.add_enabled_ui(!state.loading, |ui| {
                ui.horizontal_wrapped(|ui| {
                    selected = navigation(ui, page, state.view.size as u64, at);
                });
            });
            if let Some(index) = selected {
                state.page = Some((f, index));
            }
        }
        if !flat {
            children(ui, f, state);
        }
    };
    if flat {
        let response = ui.add(Label::new(label).truncate().sense(Sense::click()));
        ui.push_id(&f.path, &mut body);
        response
    } else {
        CollapsingHeader::new(label)
            .id_salt(("page", &f.path))
            .open(open)
            .default_open(f.range.start == 0)
            .show(ui, body)
            .header_response
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Snapshot};
    use hexaforge_models::language::{Language, Request, evaluate};

    #[test]
    fn interleaved_duplicates_keep_the_original_field_indices() {
        let report = evaluate(
            "ubyte sample; ubyte other; ubyte sample; for(local int i=0; i<2; i++) { ubyte item; }",
            &Snapshot::bytes(vec![0; 5]),
            Request::new(Language::Template, 0..5),
            &mut |_, _| true,
        )
        .unwrap();
        let mut groups = Groups::default();
        groups.collect(&report.root);
        let rows = groups.rows(&report.root).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(matches!(&rows[0],Row::Repeated(name,index) if name=="sample" && index==&[0,2]));
        assert!(matches!(rows[1], Row::Single(1)));
        assert!(matches!(&rows[2],Row::Repeated(name,index) if name=="item" && index==&[3,4]));
        assert_eq!(report.root.at(1).unwrap().path, "other");
    }

    #[test]
    fn replacing_the_document_cancels_the_pending_page() {
        let mut doc = Document::from_bytes(vec![0; 1024], Access::Resizable);
        let mut request = Request::new(Language::Template, 0..1024);
        request.revision = doc.revision();
        let report = Arc::new(
            evaluate(
                include_str!("../../../../examples/models/pages.bt"),
                doc.snapshot(),
                request,
                &mut |_, _| true,
            )
            .unwrap(),
        );
        let mut s = Structure::default();
        s.apply(report.clone());
        s.loader.request(report, "releves".into(), 10, 32);
        assert!(s.loader.busy());
        doc.replace(4..5, vec![4], "Changer la cible").unwrap();
        s.invalidate(doc.revision());
        assert!(!s.loader.busy());
        assert!(s.report().is_none());
    }
}
