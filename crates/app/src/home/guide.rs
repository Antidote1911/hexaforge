use super::*;
mod about;
mod support;
use crate::interface::{Language, tr};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};

const MANUAL: [&str; 2] = [
    include_str!("../../../../README.technical.md"),
    include_str!("../../../../docs/en/manual.md"),
];
const TUTORIALS: [&str; 2] = [
    include_str!("../../../../docs/tutoriels.md"),
    include_str!("../../../../docs/en/tutorials.md"),
];
const MODELS: [&str; 2] = [
    include_str!("../../../../docs/modeles.md"),
    include_str!("../../../../docs/en/templates.md"),
];
const RELEASES: [&str; 2] = [
    include_str!("../../../../docs/versions.md"),
    include_str!("../../../../docs/en/versions.md"),
];

pub const PAGES: [Page; 8] = [
    Page::Manual,
    Page::Tutorials,
    Page::Models,
    Page::Releases,
    Page::Updates,
    Page::Support,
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
    about: about::About,
    support: support::Support,
    filter: String,
    chapters: Vec<Chapter>,
    index: usize,
    language: Language,
    cache: CommonMarkCache,
}
impl Guide {
    pub fn select(&mut self, page: Page) {
        self.language = Language::current();
        let document = match page {
            Page::Manual => MANUAL[self.language as usize],
            Page::Tutorials => TUTORIALS[self.language as usize],
            Page::Models => MODELS[self.language as usize],
            Page::Releases => RELEASES[self.language as usize],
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
    fn read(&mut self, ui: &mut Ui, page: Page, height: f32) {
        if self.language != Language::current() {
            let index = self.index;
            self.select(page);
            self.index = index;
        }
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
                                .hint_text(tr("Filtrer les chapitres…")),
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
                            ui.label(small(tr("Aucun chapitre trouvé")));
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
        if ui
            .button((
                crate::icons::Icon::Command(Action::HomeScreen).atom(),
                tr("Accueil"),
            ))
            .clicked()
        {
            *action = Some(Action::HomeScreen);
            ui.close();
        }
        for page in PAGES {
            if matches!(page, Page::Manual | Page::Options | Page::About) {
                ui.separator();
            }
            let a = Action::Help(page);
            if ui
                .add(
                    Button::new((crate::icons::Icon::Command(a).atom(), page.label()))
                        .shortcut_text(keys.label(a)),
                )
                .clicked()
            {
                *action = Some(a);
                ui.close();
            }
        }
    }
    pub fn modal(
        &mut self,
        ctx: &Context,
        library: &crate::identify::Library,
        settings: &crate::services::Settings,
    ) {
        let Some(mut page) = self.page else {
            return;
        };
        let mut close = false;
        let size = ctx.content_rect().size();
        let response = crate::secondary::modal(ctx, Id::unique("guide"), "Aide", |ui| {
            let native = ui.ctx().viewport_id() != ViewportId::ROOT;
            ui.set_width(if native {
                ui.available_width().max(280.)
            } else {
                (size.x - 72.).clamp(300., 983.)
            });
            ui.horizontal_wrapped(|ui| {
                for p in PAGES {
                    if ui.selectable_value(&mut page, p, p.label()).changed() {
                        self.open(page);
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(tr("Fermer")).clicked() {
                        close = true;
                    }
                });
            });
            ui.separator();
            ui.add_space(9.);
            let height = if native {
                (ui.available_height() - 6.).max(154.)
            } else {
                (size.y - 154.).clamp(154., 650.)
            };
            ui.set_min_height(height);
            match page {
                Page::About => self.guide.about.show(ui, library, height),
                Page::Updates => self.updates.show(ui, height, settings),
                Page::Support => self.guide.support.show(
                    ui,
                    height,
                    *settings != crate::services::Settings::Offline,
                ),
                Page::Options => {
                    ScrollArea::vertical()
                        .id_salt(("help", page.label()))
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.options(ui));
                }
                _ => self.guide.read(ui, page, height),
            }
        });
        if response.should_close() || close {
            self.page = None;
            self.guide.support = Default::default();
        }
    }
}
