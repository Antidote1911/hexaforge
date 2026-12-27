use super::*;
use crate::{
    App, secondary,
    theme::{colors, small},
};
use eframe::egui::*;

impl App {
    pub(crate) fn show_wiki(&mut self, ctx: &Context, enabled: bool) {
        if !self.wiki.open {
            return;
        }
        let online = self.services != Settings::Offline;
        self.wiki.poll(online);
        let mut open = true;
        let mut settings = false;
        secondary::tool(
            ctx,
            Id::unique("wikipedia"),
            "Wikipédia",
            &mut open,
            enabled,
            |w| w.default_size([734., 450.]).resizable(true),
            |ui| {
                ui.set_min_width(ui.available_width().min(500.));
                ui.set_min_height(ui.available_height().min(300.));
                settings |= self.wiki.content(ui, &self.services);
            },
        );
        if !open {
            self.wiki.toggle();
        } else if self.wiki.loading.is_some() || self.wiki.browser.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(95));
        }
        if settings {
            self.settings_manager = Some(crate::preferences::Manager::services(self));
        }
    }
}

impl Tool {
    pub(super) fn content(&mut self, ui: &mut Ui, settings: &Settings) -> bool {
        let online = *settings != Settings::Offline;
        let mut configure = false;
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Définition sur Wikipédia"));
            if !online {
                ui.colored_label(colors().warning, tr("Hors ligne"));
                configure = ui.button(tr("Réglages des services…")).clicked();
            }
        });
        ui.separator();
        let mut search = false;
        ui.add_enabled_ui(self.loading.is_none(), |ui| {
            let index = self.edition.get_or_insert(0);
            let before = *index;
            ui.horizontal_wrapped(|ui| {
                ComboBox::from_id_salt("wiki-language")
                    .width(134.)
                    .selected_text(format!(
                        "{} · {}",
                        EDITIONS[*index].0,
                        tr(EDITIONS[*index].1)
                    ))
                    .show_ui(ui, |ui| {
                        for (i, (code, name)) in EDITIONS.iter().enumerate() {
                            ui.selectable_value(index, i, format!("{code} · {}", tr(name)));
                        }
                    });
                let field = ui.add(
                    TextEdit::singleline(&mut self.term)
                        .desired_width((ui.available_width() - 266.).max(156.))
                        .char_limit(255)
                        .hint_text(tr("Titre de l’article")),
                );
                if self.focus {
                    field.request_focus();
                    self.focus = false;
                }
                if field.changed() || *index != before {
                    self.result = None;
                    self.error.clear();
                }
                let ready = online && !self.term.trim().is_empty();
                search = ui
                    .add_enabled(ready, Button::new(tr("Rechercher")))
                    .clicked()
                    || (ready && field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            });
            ui.label(small(format!(
                "{}  ·  {}.wikipedia.org",
                tr("Seul le titre saisi sera envoyé"),
                EDITIONS[*index].0
            )));
        });
        if search {
            self.start(settings);
        }
        ui.separator();
        if self.loading.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tr("Recherche dans Wikipédia…"));
            });
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if let Some(article) = &self.result {
            let mut url = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        online && self.browser.is_none(),
                        Button::new(tr("Lire l’article")),
                    )
                    .on_hover_text(&article.url)
                    .clicked()
                {
                    url = Some(article.url.clone());
                }
                if ui
                    .add_enabled(
                        !article.text.is_empty(),
                        Button::new(tr("Copier avec la source")),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(article.citation());
                }
                if ui
                    .add_enabled(
                        online && self.browser.is_none(),
                        Button::new("CC BY-SA 4.0"),
                    )
                    .on_hover_text(LICENSE)
                    .clicked()
                {
                    url = Some(LICENSE.to_owned());
                }
            });
            if let Some(url) = url {
                self.browser = Some(Job::spawn(move |_| {
                    crate::documents::open_with_system(url.as_ref())
                }));
            }
            ScrollArea::vertical().id_salt(("wiki", &article.url)).show(ui,|ui|{
                ui.heading(&article.title);
                ui.label(small(format!("{} ({}) · {}",tr("Extrait de Wikipédia"),article.code,tr("contributeurs de Wikipédia"))));
                ui.add_space(6.);
                if article.text.is_empty(){
                    ui.label(tr("Aucune introduction disponible. L’article complet reste accessible dans le navigateur."));
                } else {
                    ui.add(Label::new(&article.text).selectable(true).wrap());
                }
                ui.add_space(8.);
                ui.add(Label::new(small(&article.url)).selectable(true).wrap());
            });
        } else if self.loading.is_none() && self.error.is_empty() {
            ui.label(tr("Choisissez la langue de l’article et saisissez son titre, par exemple « Hexadécimal ». Validez avec Entrée."));
        }
        configure
    }
}
