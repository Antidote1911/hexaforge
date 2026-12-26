use super::*;
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

const MANUAL: &str = include_str!("../../../../README.md");
const TUTORIALS: &str = include_str!("../../../../docs/tutoriels.md");
const MODELS: &str = include_str!("../../../../docs/modeles.md");
const RELEASES: &str = include_str!("../../../../docs/versions.md");
const LICENSES: &str = include_str!("../../../../docs/licences.tsv");

pub const PAGES: [Page; 6] = [
    Page::Manual,
    Page::Tutorials,
    Page::Models,
    Page::Releases,
    Page::Options,
    Page::About,
];

struct Chapter {
    name: &'static str,
    content: &'static str,
    search: String,
}
#[derive(Default)]
pub(super) struct Guide {
    filter: String,
    chapters: Vec<Chapter>,
    index: usize,
    cache: CommonMarkCache,
}
impl Guide {
    pub fn select(&mut self, page: Page) {
        let document = match page {
            Page::Manual => MANUAL,
            Page::Tutorials => TUTORIALS,
            Page::Models => MODELS,
            Page::Releases => RELEASES,
            _ => "",
        };
        self.filter.clear();
        self.index = 0;
        self.chapters = document
            .split("\n## ")
            .skip(1)
            .map(|s| {
                let (name, content) = s.split_once('\n').unwrap_or((s, ""));
                Chapter {
                    name: name.trim(),
                    content: content.trim(),
                    search: s.to_lowercase(),
                }
            })
            .collect();
    }
    fn about(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            logo(ui);
            ui.heading(format!("HexaForge   {}", env!("CARGO_PKG_VERSION")));
        });
        ui.add_space(5.);
        ui.label("Éditeur hexadécimal natif en Rust et egui");
        ui.label(small(format!(
            "Plateforme     {}   ·   {}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )));
        ui.add_space(14.);
        ui.separator();
        ui.heading("Licences des dépendances");
        let mut lines = LICENSES.lines();
        ui.label(small(format!(
            "Métadonnées Cargo   ·   {}   ·   dépendances de compilation comprises",
            lines.next().unwrap_or_default()
        )));
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .desired_width(f32::INFINITY)
                .hint_text("Rechercher un paquet ou une licence…"),
        );
        let query = self.filter.to_lowercase();
        ui.add_space(6.);
        Grid::new("license-list")
            .striped(true)
            .min_col_width(110.)
            .show(ui, |ui| {
                ui.strong("Paquet");
                ui.strong("Version");
                ui.strong("Licence déclarée");
                ui.end_row();
                for line in lines.filter(|s| query.is_empty() || s.to_lowercase().contains(&query))
                {
                    let mut fields = line.split('\t');
                    ui.label(fields.next().unwrap_or_default());
                    ui.label(mono(fields.next().unwrap_or_default(), colors().muted));
                    ui.label(fields.next().unwrap_or_default());
                    ui.end_row();
                }
            });
    }
    fn read(&mut self, ui: &mut Ui, page: Page, height: f32) {
        let width = (ui.available_width() * 0.31).clamp(152., 275.);
        ui.horizontal_top(|ui| {
            if self.chapters.len() > 1 {
                ui.allocate_ui_with_layout(
                    vec2(width, height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(width);
                        ui.add(
                            TextEdit::singleline(&mut self.filter)
                                .desired_width(width)
                                .hint_text("Filtrer les chapitres…"),
                        );
                        let filter = self.filter.to_lowercase();
                        let matches: Vec<_> = self
                            .chapters
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.search.contains(&filter))
                            .collect();
                        if let Some((i, _)) = matches.first()
                            && !matches.iter().any(|(i, _)| *i == self.index)
                        {
                            self.index = *i;
                        }
                        if matches.is_empty() {
                            ui.label(small("Aucun chapitre trouvé"));
                        }
                        ScrollArea::vertical()
                            .id_salt(("toc", page.label()))
                            .max_height((height - 34.).max(60.))
                            .show(ui, |ui| {
                                for (i, c) in matches {
                                    if ui.selectable_label(i == self.index, c.name).clicked() {
                                        self.index = i;
                                    }
                                }
                            });
                    },
                );
                ui.separator();
            }
            ui.vertical(|ui| {
                if let Some(c) = self.chapters.get(self.index) {
                    ScrollArea::vertical()
                        .id_salt(("guide", page.label(), self.index))
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.heading(c.name);
                            ui.add_space(8.);
                            CommonMarkViewer::new().show(ui, &mut self.cache, c.content);
                        });
                }
            });
        });
    }
}

impl Home {
    pub fn menu(&self, ui: &mut Ui, keys: &crate::shortcuts::Keys, action: &mut Option<Action>) {
        if ui.button("Accueil").clicked() {
            *action = Some(Action::HomeScreen);
            ui.close();
        }
        for page in PAGES {
            if matches!(page, Page::Manual | Page::Options | Page::About) {
                ui.separator();
            }
            let a = Action::Help(page);
            if ui
                .add(Button::new(page.label()).shortcut_text(keys.label(a)))
                .clicked()
            {
                *action = Some(a);
                ui.close();
            }
        }
    }
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut page) = self.page else {
            return;
        };
        let mut close = false;
        let size = ctx.content_rect().size();
        let response = Modal::new(Id::unique("guide")).show(ctx, |ui| {
            ui.set_width((size.x - 72.).clamp(300., 983.));
            ui.horizontal_wrapped(|ui| {
                for p in PAGES {
                    if ui.selectable_value(&mut page, p, p.label()).changed() {
                        self.open(page);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Fermer").clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();
            ui.add_space(9.);
            let height = (size.y - 154.).clamp(154., 650.);
            ui.set_min_height(height);
            match page {
                Page::Options | Page::About => {
                    ScrollArea::vertical()
                        .id_salt(("help", page.label()))
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if page == Page::Options {
                                self.options(ui);
                            } else {
                                self.guide.about(ui);
                            }
                        });
                }
                _ => self.guide.read(ui, page, height),
            }
        });
        if response.should_close() || close {
            self.page = None;
        }
    }
}
