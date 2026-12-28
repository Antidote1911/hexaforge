use super::*;
use crate::interface::tr;
use crate::{identify::Library, locations, text_view::tree};
use std::path::Path;

const LIBRARIES: &str = include_str!("../../../../../docs/licences.tsv");
const CAPSTONE_NOTICES: [&str; 3] = [
    include_str!("../../../../editor/native/capstone6/LICENSES/LICENSE.TXT"),
    include_str!("../../../../editor/native/capstone6/LICENSES/LICENSE_BSD_3_CLAUSE.txt"),
    include_str!("../../../../editor/native/capstone6/LICENSES/LICENSE_LLVM.TXT"),
];
const HISTORY: &str = include_str!("../../../../../docs/revisions.tsv");
const AUTHORS: &str = include_str!("../../../../../docs/contributeurs.tsv");

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Section {
    #[default]
    Libraries,
    Extensions,
    Folders,
    Authors,
    History,
}
use Section::*;

#[derive(Default)]
pub(super) struct About {
    section: Section,
    query: String,
}

fn path(ui: &mut Ui, label: &str, value: &Path) {
    ui.horizontal_wrapped(|ui| {
        ui.strong(label);
        if ui.small_button(tr("Copier")).clicked() {
            ui.ctx().copy_text(value.to_string_lossy().into_owned());
        }
    });
    ui.label(mono(value.to_string_lossy(), colors().value));
    ui.add_space(6.);
}

fn folders(ui: &mut Ui, library: &Library) {
    if let Ok(dir) = config::path("") {
        path(ui, tr("Préférences"), &dir);
    }
    if let Ok(folder) = library.directory() {
        path(ui, tr("Dossier des modèles"), &folder);
    }
    if let Some((folder, _)) = tree::extensions(ui.ctx()).folder {
        path(ui, tr("Grammaires Tree-sitter"), &folder);
    }
    for (name, dirs) in [
        (tr("Inclusions"), locations::includes()),
        (tr("Ressources"), locations::resources()),
    ] {
        ui.separator();
        if dirs.is_empty() {
            ui.label(small(format!(
                "{} · {}",
                tr(name),
                tr("Aucun dossier configuré")
            )));
        }
        for (i, dir) in dirs.iter().enumerate() {
            path(ui, &format!("{} {}", tr(name), i + 1), dir);
        }
    }
}

fn extensions(ui: &mut Ui) {
    let session = tree::extensions(ui.ctx());
    ui.label(tr(
        "Les grammaires Tree-sitter sont chargées à la demande dans un processus temporaire.",
    ));
    ui.add_space(8.);
    ui.label(small(format!(
        "{}  {}",
        tr("Grammaires intégrées"),
        tree::BUNDLED
    )));
    if let Some((dir, count)) = session.folder {
        path(ui, tr("Dossier actif"), &dir);
        ui.label(small(format!("{}  {count}", tr("Grammaires détectées"))));
    } else {
        ui.label(tr("Aucun dossier de grammaires actif."));
    }
    ui.separator();
    ui.strong(tr("Grammaires utilisées pendant cette session"));
    if session.used.is_empty() {
        ui.label(small(tr("Aucune grammaire chargée pour le moment.")));
    }
    for (file, (name, abi)) in session.used {
        path(ui, &format!("{name} · ABI {abi}"), &file);
    }
}

fn rows<'a>(input: &'a str, query: &'a str) -> impl Iterator<Item = &'a str> {
    input
        .lines()
        .filter(move |s| query.is_empty() || s.to_lowercase().contains(query))
}

impl About {
    pub fn show(&mut self, ui: &mut Ui, library: &Library, height: f32) {
        let start = ui.cursor().top();
        ui.horizontal_wrapped(|ui| {
            logo(ui);
            ui.heading(format!("HexaForge   {}", env!("CARGO_PKG_VERSION")));
            ui.label(small(format!(
                "{}   ·   {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            )));
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui| {
            for (section, name) in [
                (Libraries, tr("Bibliothèques")),
                (Extensions, "Extensions"),
                (Folders, tr("Dossiers")),
                (Authors, tr("Contributeurs")),
                (History, tr("Révisions")),
            ] {
                if ui
                    .selectable_value(&mut self.section, section, tr(name))
                    .changed()
                {
                    self.query.clear();
                }
            }
        });
        ui.separator();
        ui.add_space(4.);
        let table = match self.section {
            Libraries => {
                let (platform, data) = LIBRARIES.split_once('\n').unwrap_or_default();
                ui.label(small(format!(
                    "{} · {platform} · {}",
                    tr("Métadonnées Cargo"),
                    tr("Dépendances de compilation comprises")
                )));
                Some((data, &["Paquet", "Version", "Licence déclarée"][..]))
            }
            Authors => {
                ui.label(small(tr("Auteurs du dépôt local, regroupés par nom.")));
                Some((AUTHORS, &["Contributeur", "Révisions"][..]))
            }
            History => {
                ui.label(small(tr("Révisions Git intégrées à cette version, de la plus récente à la plus ancienne.")));
                Some((HISTORY, &["Révision", "Date", "Auteur", "Résumé"][..]))
            }
            _ => None,
        };
        let mut reset = false;
        if let Some((data, _)) = table {
            ui.horizontal(|ui| {
                reset = ui
                    .add(
                        TextEdit::singleline(&mut self.query)
                            .desired_width((ui.available_width() - 105.).max(90.))
                            .hint_text(tr("Filtrer la liste…"))
                            .char_limit(120),
                    )
                    .changed();
                ui.label(small(format!(
                    "{} / {}",
                    rows(data, &self.query.to_lowercase()).count(),
                    data.lines().count()
                )));
            });
        }
        ui.add_space(6.);
        let key = self.query.to_lowercase();
        let body_height = (height - ui.cursor().top() + start).max(100.);
        let mut area = ScrollArea::both()
            .id_salt(("about", self.section))
            .max_height(body_height)
            .auto_shrink(false);
        if reset {
            area = area.scroll_offset(Vec2::ZERO);
        }
        area.show(ui, |ui| {
            if self.section == History && ui.available_width() < 780. {
                for line in rows(HISTORY, &key) {
                    let mut cells = line.split('\t');
                    ui.horizontal_wrapped(|ui| {
                        ui.label(mono(cells.next().unwrap_or_default(), colors().value));
                        ui.label(small(cells.next().unwrap_or_default()));
                        ui.strong(cells.next().unwrap_or_default());
                    });
                    ui.add(Label::new(cells.next().unwrap_or_default()).wrap());
                    ui.separator();
                }
                return;
            }
            if let Some((data, columns)) = table {
                if self.section == Libraries && "capstone".contains(&key) {
                    ui.collapsing(tr("Licences de Capstone 6"), |ui| {
                        for text in CAPSTONE_NOTICES {
                            ui.add(Label::new(text).wrap());
                            ui.separator();
                        }
                    });
                }
                Grid::new(("about-table", self.section))
                    .striped(true)
                    .min_col_width(85.)
                    .max_col_width((ui.available_width() - 355.).max(230.))
                    .spacing([18., 6.])
                    .show(ui, |ui| {
                        for column in columns {
                            ui.strong(tr(column));
                        }
                        ui.end_row();
                        for line in rows(data, &key) {
                            for (i, cell) in line.split('\t').enumerate() {
                                if i == 0 {
                                    ui.label(mono(cell, colors().value));
                                } else if self.section == History && i == 3 {
                                    ui.add(Label::new(cell).wrap());
                                } else {
                                    ui.label(cell);
                                }
                            }
                            ui.end_row();
                        }
                    });
            } else if self.section == Extensions {
                extensions(ui);
            } else {
                folders(ui, library);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_history_uses_names_without_git_mailboxes() {
        let authors = AUTHORS
            .lines()
            .map(|line| {
                let (author, count) = line.split_once('\t').unwrap();
                assert!(!author.is_empty());
                (author, count.parse::<usize>().unwrap())
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert!(!authors.is_empty());
        assert!((1..=100).contains(&HISTORY.lines().count()));
        for line in HISTORY.lines() {
            let row = line.split('\t').collect::<Vec<_>>();
            assert_eq!(row.len(), 4);
            assert!(row[0].bytes().all(|b| b.is_ascii_hexdigit()));
            assert_eq!(row[1].len(), 10);
            assert!(authors[row[2]] > 0);
        }
        assert!(rows(LIBRARIES, "egui").count() > 0);
        assert!(rows("Été\t3", "été").next().is_some());
    }

    #[test]
    fn all_information_views_render_locally_at_two_widths() {
        let ctx = Context::default();
        let library = Library::default();
        let mut about = About::default();
        for width in [380., 1000.] {
            for section in [Libraries, Extensions, Folders, Authors, History] {
                about.section = section;
                let input = RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 530.))),
                    ..Default::default()
                };
                ctx.run_ui(input, |ui| about.show(ui, &library, 480.))
                    .textures_delta
                    .clear();
            }
        }
    }
}
