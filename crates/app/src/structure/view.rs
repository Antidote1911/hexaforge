use super::*;
use crate::interface::{say, tr};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::PathBuf,
};

#[derive(Default)]
pub struct Favorites {
    paths: BTreeMap<String, BTreeSet<String>>,
    path: Option<PathBuf>,
}
impl Favorites {
    pub fn load(&mut self) -> io::Result<()> {
        let path = crate::config::path("field-favorites.json")?;
        self.paths = crate::config::load(&path)?;
        self.path = Some(path);
        Ok(())
    }
    pub fn toggle(&mut self, model: &str, field: &str) -> io::Result<()> {
        let paths = self.paths.entry(model.into()).or_default();
        if !paths.remove(field) {
            paths.insert(field.into());
        }
        if let Some(path) = &self.path {
            crate::config::save(path, &self.paths)?;
        }
        Ok(())
    }
    pub fn contains(&self, model: &str, field: &str) -> bool {
        self.paths
            .get(model)
            .is_some_and(|paths| paths.contains(field))
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
    Tree,
    Compact,
    Flat,
    Simple,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Target {
    #[default]
    All,
    Names,
    Values,
    Comments,
    Types,
}

impl Target {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Names,
        Self::Values,
        Self::Comments,
        Self::Types,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::All => tr("Tout"),
            Self::Names => tr("Noms"),
            Self::Values => tr("Valeurs"),
            Self::Comments => tr("Commentaires"),
            Self::Types => "Types",
        }
    }
}

struct Filter<'a> {
    query: &'a str,
    condition: Option<(&'a str, &'a str)>,
    target: Target,
    case: bool,
}
impl<'a> Filter<'a> {
    fn new(query: &'a str, target: Target, case: bool) -> Self {
        let condition = if target == Target::All {
            query
                .split_once('=')
                .map(|(key, value)| (key.trim(), value.trim()))
                .filter(|(key, _)| !key.is_empty())
        } else {
            None
        };
        Self {
            query,
            condition,
            target,
            case,
        }
    }

    fn accepts(&self, field: &Field) -> bool {
        if self.query.is_empty() {
            return true;
        }
        let compare = |s: &str, needle: &str, exact: bool| {
            let lower;
            let s = if self.case {
                s
            } else {
                lower = s.to_lowercase();
                &lower
            };
            if exact {
                s == needle
            } else {
                s.contains(needle)
            }
        };
        if let Some((name, value)) = self.condition {
            return (compare(&field.name, name, true)
                || compare(field.label(), name, true)
                || compare(&field.path, name, true))
                && compare(&field.value, value, true);
        }
        let matches = |s: &str| compare(s, self.query, false);
        let names = || matches(&field.path) || matches(&field.name) || matches(field.label());
        match self.target {
            Target::Names => names(),
            Target::Values => matches(&field.value),
            Target::Comments => matches(&field.comment),
            Target::Types => matches(&field.type_name),
            Target::All => {
                names()
                    || matches(&field.value)
                    || matches(&field.comment)
                    || matches(&field.type_name)
            }
        }
    }
}

pub(super) struct View {
    pub mode: Mode,
    pub auto: bool,
    pub group: bool,
    pub query: String,
    target: Target,
    case: bool,
    pub selected_path: Option<String>,
    pub favorites: bool,
    pub size: usize,
}
impl Default for View {
    fn default() -> Self {
        Self {
            mode: Mode::Tree,
            auto: true,
            group: true,
            query: String::new(),
            target: Target::All,
            case: false,
            selected_path: None,
            favorites: false,
            size: 128,
        }
    }
}

impl View {
    // Two union members or a promoted field can cover the same bytes. Retain
    // the clicked row until the selection or the report no longer matches.
    pub fn selected<'a>(&self, root: &'a Field, range: Range<u64>) -> Option<&'a Field> {
        self.selected_path
            .as_deref()
            .and_then(|path| Field::by_path(&root.children, path))
            .filter(|f| f.range == range)
            .or_else(|| root.at(range.start))
    }

    pub fn controls(&mut self, ui: &mut Ui, action: &mut Option<crate::Action>) -> bool {
        let mut enter = false;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            ui.spacing_mut().button_padding.x = 5.;
            let field=ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text(tr("Filtre ou nom=valeur"))
                    .desired_width((ui.available_width() - 167.).clamp(68., 205.))
                    .char_limit(512),
            ).on_hover_text(tr("Nom, chemin, valeur, commentaire ou type. Exemple de condition exacte — Largeur=16"));
            if field.changed(){self.selected_path=None;}
            enter=field.lost_focus() && ui.input(|i|i.key_pressed(Key::Enter));
            if enter{field.request_focus();}
            if !self.query.is_empty() && ui.small_button("×").clicked() {
                self.query.clear();
                self.selected_path=None;
            }
            ui.menu_button(if self.favorites { tr("Favoris") } else { tr("Vue") }, |ui| {
                for (m, name) in [
                    (Mode::Tree, tr("Arbre")),
                    (Mode::Compact, tr("Arbre compact")),
                    (Mode::Flat, tr("Liste des chemins")),
                    (Mode::Simple, tr("Valeurs seules")),
                ] {
                    ui.selectable_value(&mut self.mode, m, name);
                }
                ui.separator();
                ui.checkbox(&mut self.favorites, tr("Favoris uniquement"))
                    .on_hover_text(tr("Clic droit sur un champ pour l’ajouter"));
                ui.checkbox(&mut self.auto, tr("Déplier au déplacement"));
                ui.checkbox(&mut self.group, tr("Regrouper les déclarations répétées"));
                ui.horizontal(|ui| {
                    ui.label(tr("Par page"));
                    for size in [32, 128, 512] {
                        ui.selectable_value(&mut self.size, size, size.to_string());
                    }
                });
            });
            ui.menu_button(tr("Exporter"), |ui| {
                ui.label(small(tr("Tous les champs chargés du résultat")));
                for format in Format::ALL {
                    if ui.button(format.label()).clicked() {
                        *action = Some(crate::Action::ExportFields(format));
                        ui.close();
                    }
                }
            });
        });
        if !self.query.trim().is_empty() {
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("fields-target")
                    .width(134.)
                    .selected_text(self.target.label())
                    .show_ui(ui, |ui| {
                        for option in Target::ALL {
                            if ui
                                .selectable_value(&mut self.target, option, option.label())
                                .changed()
                            {
                                self.selected_path = None;
                            }
                        }
                    })
                    .response
                    .on_hover_text(tr(
                        "Tout accepte nom=valeur. Les autres choix recherchent le texte littéral.",
                    ));
                if ui
                    .toggle_value(&mut self.case, "Aa")
                    .on_hover_text(tr("Respecter la casse"))
                    .changed()
                {
                    self.selected_path = None;
                }
                if self.target == Target::All && self.query.contains('=') {
                    ui.label(small(tr("Nom = valeur")));
                }
            });
        }
        enter
    }
    pub fn flat(&self) -> bool {
        self.favorites
            || !self.query.trim().is_empty()
            || matches!(self.mode, Mode::Simple | Mode::Flat)
    }
    pub fn rows<'a>(
        &self,
        report: &'a Report,
        favorites: &Favorites,
    ) -> Vec<(&'a Field, &'a Field)> {
        fn collect<'a>(
            parent: &'a Field,
            accept: &impl Fn(&Field) -> bool,
            rows: &mut Vec<(&'a Field, &'a Field)>,
        ) {
            for field in &parent.children {
                if accept(field) {
                    rows.push((field, parent));
                }
                collect(field, accept, rows);
            }
        }
        let query = if self.case {
            self.query.trim().to_owned()
        } else {
            self.query.trim().to_lowercase()
        };
        let filter = Filter::new(&query, self.target, self.case);
        let mut rows = Vec::new();
        let accept = |f: &Field| {
            (self.mode != Mode::Simple || f.children.is_empty())
                && (!self.favorites || favorites.contains(report.model.label(), &f.path))
                && filter.accepts(f)
        };
        collect(&report.root, &accept, &mut rows);
        rows
    }
}
pub(super) fn page(ui: &mut Ui, len: usize, size: usize, reveal: Option<usize>) -> Range<usize> {
    if len <= size {
        return 0..len;
    }
    let pages = len.div_ceil(size);
    let id = ui.make_persistent_id("fields-page");
    let mut current = ui
        .data(|d| d.get_temp::<usize>(id))
        .unwrap_or_default()
        .min(pages - 1);
    if let Some(i) = reveal {
        current = i / size;
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(current > 0, Button::new("‹"))
            .on_hover_text(tr("Page précédente"))
            .clicked()
        {
            current -= 1;
        }
        let mut n = current + 1;
        if ui.add(DragValue::new(&mut n).range(1..=pages)).changed() {
            current = n - 1;
        }
        ui.label(small(format!("/ {pages}")));
        if ui
            .add_enabled(current + 1 < pages, Button::new("›"))
            .on_hover_text(tr("Page suivante"))
            .clicked()
        {
            current += 1;
        }
        ui.label(small(say!("{len} champs" => "{len} fields")));
    });
    ui.data_mut(|d| d.insert_temp(id, current));
    current * size..((current + 1) * size).min(len)
}
#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use hexaforge_models::language::{Language, Request, evaluate};
    #[test]
    fn overlapping_fields_follow_the_click_until_the_cursor_moves() {
        let report = evaluate(
            "struct H { u16 x; u8 y; }; H t @ 0; builtin::std::core::insert_pattern(t.x);",
            &Snapshot::bytes(vec![0, 255, 1]),
            Request::new(Language::Pattern, 0..3),
            &mut |_, _| true,
        )
        .unwrap();
        let view = View {
            selected_path: Some("x".into()),
            ..Default::default()
        };
        assert_eq!(view.selected(&report.root, 0..2).unwrap().path, "x");
        assert_eq!(view.selected(&report.root, 0..1).unwrap().path, "t.x");
        assert_eq!(view.selected(&report.root, 2..3).unwrap().path, "t.y");
    }
    #[test]
    fn search_targets_names_paths_values_and_comments_independently() {
        let mut report = evaluate(
            "struct H { u8 x; u8 y; }; H t[2] @ 0;",
            &Snapshot::bytes(vec![0, 255, 1, 25]),
            Request::new(Language::Pattern, 0..4),
            &mut |_, _| true,
        )
        .unwrap();
        let favorites = Favorites::default();
        let mut view = View::default();
        fn annotate(f: &mut Field) {
            if f.path == "t[0].y" {
                f.comment = "État=A".into();
            }
            for child in &mut f.children {
                annotate(child);
            }
        }
        annotate(&mut report.root);
        for (target, text, case, want) in [
            (Target::All, " y = 25 ", false, 1),
            (Target::All, "t[0].Y=255", false, 1),
            (Target::All, "t[0].Y=255", true, 0),
            (Target::All, "y=2", false, 0),
            (Target::Names, "y", false, 2),
            (Target::Names, "25", false, 0),
            (Target::Values, "25", false, 2),
            (Target::Values, "y", false, 0),
            (Target::Comments, "état=a", false, 1),
            (Target::Comments, "état=a", true, 0),
            (Target::Comments, "État=A", true, 1),
        ] {
            view.target = target;
            view.query = text.into();
            view.case = case;
            assert_eq!(view.rows(&report, &favorites).len(), want, "{text}");
        }
    }

    #[test]
    fn favorites_by_path_survive_reload_and_intersect_with_the_filter() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("favorites.json");
        let mut favorites = Favorites {
            path: Some(path.clone()),
            ..Default::default()
        };
        let report = evaluate(
            "struct H { u8 x; u8 y; }; H t[2] @ 0;",
            &Snapshot::bytes(vec![0, 255, 1, 7]),
            Request::new(Language::Pattern, 0..4),
            &mut |_, _| true,
        )
        .unwrap();
        favorites.toggle(report.model.label(), "t[1].y")?;
        let favorites = Favorites {
            paths: crate::config::load(&path)?,
            path: Some(path),
        };
        let mut view = View {
            favorites: true,
            query: "Y".into(),
            ..Default::default()
        };
        assert_eq!(view.rows(&report, &favorites)[0].0.value, "7");
        view.query = "255".into();
        assert!(view.rows(&report, &favorites).is_empty());
        view.favorites = false;
        assert_eq!(view.rows(&report, &favorites)[0].0.path, "t[0].y");
        view.query.clear();
        view.mode = Mode::Simple;
        assert_eq!(view.rows(&report, &favorites).len(), 4);
        Ok(())
    }
}
