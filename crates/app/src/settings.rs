//! One window for the settings formerly spread over separate dialogs. Each
//! editor keeps its own draft and validation. Only one page is open at a time,
//! and leaving it requires applying or cancelling its changes.
use crate::{App, interface::tr, theme::*};
use eframe::egui::*;

const SIDE: f32 = 186.;
const GAP: f32 = 18.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Windows,
    Appearance,
    Toolbars,
    Keys,
    Files,
    Folders,
}
impl Page {
    const ALL: [Self; 6] = [
        Self::Windows,
        Self::Appearance,
        Self::Toolbars,
        Self::Keys,
        Self::Files,
        Self::Folders,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Windows => "Interface et fenêtres",
            Self::Appearance => "Apparence",
            Self::Toolbars => "Barres d’outils et menus",
            Self::Keys => "Raccourcis clavier",
            Self::Files => "Fichiers et modèles",
            Self::Folders => "Dossiers et services",
        }
    }
}

fn request() -> Id {
    Id::unique("settings-page-request")
}

fn beside(ctx: &Context) -> bool {
    ctx.content_rect().width() >= 720.
}

/// Width available to a page, next to the list or below it.
pub(crate) fn width(ctx: &Context) -> f32 {
    let side = if beside(ctx) { SIDE + GAP } else { 0. };
    let max = if ctx.viewport_id() == ViewportId::ROOT {
        676.
    } else {
        f32::INFINITY
    };
    (ctx.content_rect().width() - side - 50.).clamp(280., max)
}

fn choices(ui: &mut Ui, page: Page, modified: bool) {
    ui.add_enabled_ui(!modified, |ui| {
        for p in Page::ALL {
            let button = Button::selectable(p == page, tr(p.label()));
            let row = ui
                .add_sized([ui.available_width(), 28.], button.right_text(""))
                .on_disabled_hover_text(tr(
                    "Appliquez ou annulez les changements avant de changer de page.",
                ));
            if row.clicked() && p != page {
                ui.ctx().data_mut(|d| d.insert_temp(request(), p));
                ui.ctx().request_repaint();
                ui.close_kind(UiKind::Menu);
            }
        }
    });
}

/// Show one page inside the shared window. The identity does not depend on the
/// page, so a detached window stays in place while navigating.
pub(crate) fn modal<R>(
    ctx: &Context,
    page: Page,
    modified: bool,
    mut body: impl FnMut(&mut Ui) -> R,
) -> crate::secondary::DialogResponse<R> {
    crate::secondary::modal(
        ctx,
        Id::unique("general-settings"),
        "Paramètres généraux",
        |ui| {
            // A detached window takes its size from this first layout.
            if ctx.viewport_id() == ViewportId::ROOT {
                ui.set_min_height((ctx.content_rect().height() - 96.).clamp(220., 640.));
            }
            if !beside(ctx) {
                ui.menu_button(format!("{}  ⏷", tr(page.label())), |ui| {
                    ui.set_width(SIDE);
                    choices(ui, page, modified);
                });
                ui.separator();
                return ui.push_id(page.label(), &mut body).inner;
            }
            let area = ui.available_rect_before_wrap();
            let side = Rect::from_min_size(area.min, vec2(SIDE, area.height()));
            let left = ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
                ui.set_width(SIDE);
                ui.label(small(tr("PARAMÈTRES GÉNÉRAUX")));
                ui.add_space(6.);
                choices(ui, page, modified);
            });
            let main = Rect::from_min_size(
                pos2(side.right() + GAP, area.top()),
                vec2(width(ctx), area.height()),
            );
            let right = ui.scope_builder(
                UiBuilder::new().max_rect(main).id_salt(page.label()),
                &mut body,
            );
            let bottom = left
                .response
                .rect
                .bottom()
                .max(right.response.rect.bottom());
            ui.painter().vline(
                side.right() + GAP / 2.,
                area.top()..=bottom,
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
            right.inner
        },
    )
}

/// Closing and applying are separate, so several pages can be set in a row.
pub(crate) fn buttons(ui: &mut Ui, modified: bool, save: &mut bool, close: &mut bool) {
    *save = ui
        .add_enabled(
            modified,
            Button::new(tr("Appliquer")).fill(colors().selection),
        )
        .clicked();
    *close = ui
        .button(tr(if modified { "Annuler" } else { "Fermer" }))
        .clicked();
}

impl App {
    fn settings_page(&self) -> Option<Page> {
        Some(if self.views.editing() {
            Page::Windows
        } else if self.appearance.editing() {
            Page::Appearance
        } else if self.toolbar.editing() {
            Page::Toolbars
        } else if self.keys.editing() {
            Page::Keys
        } else if self.files.editing() {
            Page::Files
        } else if self.settings_manager.is_some() {
            Page::Folders
        } else {
            return None;
        })
    }

    pub(crate) fn close_settings(&mut self) {
        self.views.discard();
        self.appearance.discard();
        self.toolbar.discard();
        self.keys.discard();
        self.files.discard();
        self.settings_manager = None;
    }

    pub(crate) fn open_settings(&mut self, page: Page) {
        self.close_settings();
        match page {
            Page::Windows => self.views.configure(),
            Page::Appearance => self.appearance.edit(),
            Page::Toolbars => self.toolbar.configure(),
            Page::Keys => self.keys.configure(),
            Page::Files => self.files.edit(),
            Page::Folders => {
                self.settings_manager = Some(crate::preferences::Manager::new(
                    &self.files,
                    &self.services,
                ))
            }
        }
        self.last_settings = page;
    }

    /// Switch after every page had a chance to draw, so the window never skips
    /// a frame and keeps its place.
    pub(crate) fn settings_navigation(&mut self, ctx: &Context) {
        let next = ctx.data_mut(|d| d.remove_temp::<Page>(request()));
        let Some(current) = self.settings_page() else {
            return;
        };
        self.last_settings = current;
        if let Some(page) = next {
            self.open_settings(page);
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Action;

    fn frame(app: &mut App, ctx: &Context, width: f32) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 750.))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
    }

    #[test]
    fn pages_share_one_window_and_remember_the_last_one() -> std::io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.first_services = false;
        app.run(Action::Settings, &ctx);
        assert_eq!(app.settings_page(), Some(Page::Windows));
        for width in [1230., 520.] {
            for page in Page::ALL {
                ctx.data_mut(|d| d.insert_temp(request(), page));
                frame(&mut app, &ctx, width);
                assert_eq!(app.settings_page(), Some(page));
                frame(&mut app, &ctx, width);
                assert_eq!(app.settings_page(), Some(page));
                assert!(app.input_blocked());
            }
        }
        app.settings_manager = None;
        app.run(Action::Settings, &ctx);
        assert_eq!(app.settings_page(), Some(Page::Folders));
        // A direct command opens the matching page in the same window.
        app.settings_manager = None;
        app.run(Action::KeySettings, &ctx);
        assert_eq!(app.settings_page(), Some(Page::Keys));
        Ok(())
    }
}
