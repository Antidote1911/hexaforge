use super::*;
use crate::interface::tr;
use crate::{icons::Icon, projects::Command};
use std::path::Path;

const TIPS: &[(&str, Action)] = &[
    (
        "Pour sélectionner un bloc précis, saisissez son adresse puis sa longueur dans la barre de navigation.",
        Action::Jump,
    ),
    (
        "La palette retrouve une commande, un onglet avec @ ou une adresse avec >.",
        Action::Palette,
    ),
    (
        "Dans la grille, Alt et un glissement de souris sélectionnent plusieurs colonnes.",
        Action::Rectangle,
    ),
    (
        "Une analyse de fréquence peut porter sur le document entier ou sur la sélection.",
        Action::Analyse,
    ),
    (
        "Enregistrez une session en projet pour retrouver vos sources et vos sélections.",
        Action::NewProject,
    ),
    (
        "La vue texte partage l’historique d’annulation avec la grille hexadécimale.",
        Action::TextView,
    ),
];
pub(super) fn wordmark(p: &Painter, left: Pos2, s: f32) {
    let c = left + vec2(24. * s, 0.);
    let points = (0..6)
        .map(|i| c + Vec2::angled((i as f32 - 1.5) * std::f32::consts::TAU / 6.) * 25. * s)
        .collect();
    p.add(Shape::convex_polygon(points, colors().accent, Stroke::NONE));
    let pen = Stroke::new(s * 4., colors().background);
    for x in [-6., 6.] {
        p.line_segment([c + vec2(x, -10.) * s, c + vec2(x, 10.) * s], pen);
    }
    p.line_segment([c - vec2(6. * s, 0.), c + vec2(6. * s, 0.)], pen);
    p.text(
        left + vec2(62. * s, -2. * s),
        Align2::LEFT_CENTER,
        "HexaForge",
        FontId::proportional(35. * s),
        colors().text,
    );
}
fn item(ui: &mut Ui, a: Action, label: &str, key: &str) -> bool {
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), (ui_size() + 24.).max(38.)),
        Sense::click(),
    );
    let p = ui.painter_at(r);
    let color = if response.hovered() {
        p.rect_filled(r, 5., colors().surface);
        colors().accent
    } else {
        colors().text
    };
    Icon::Command(a).draw(&p, r.left_center() + vec2(15., 0.), 17., colors().accent);
    p.text(
        r.left_center() + vec2(36., 0.),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(ui_size() + 1.),
        color,
    );
    p.text(
        r.right_center() - vec2(8., 0.),
        Align2::RIGHT_CENTER,
        key,
        FontId::monospace(ui_size() - 2.),
        colors().muted,
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}
fn recent(ui: &mut Ui, p: &Path, mapped: bool) -> bool {
    let filename = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
    let folder = p.parent().unwrap_or(p).display().to_string();
    let (r, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ui_size() * 2. + 20.),
        Sense::click(),
    );
    let paint = ui.painter_at(r);
    if response.hovered() {
        paint.rect_filled(r, 5., colors().surface);
    }
    let color = if response.hovered() {
        colors().accent
    } else {
        colors().text
    };
    let label = if mapped {
        format!("{filename}   ·   image")
    } else {
        filename.into_owned()
    };
    let c = r.left_center() + vec2(10., 0.);
    paint.text(
        c - vec2(0., ui_size() * 0.62),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(ui_size() + 1.),
        color,
    );
    paint.text(
        c + vec2(0., ui_size() * 0.65),
        Align2::LEFT_CENTER,
        folder,
        FontId::proportional(ui_size() - 1.),
        colors().muted,
    );
    response
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(p.display().to_string())
        .clicked()
}

impl App {
    fn quick(&self, ui: &mut Ui, action: &mut Option<Action>) {
        ui.label(RichText::new(tr("Démarrer")).strong().size(ui_size() + 4.));
        ui.add_space(10.);
        for (a, name) in [
            (Action::Open, tr("Ouvrir un fichier")),
            (Action::New, tr("Nouveau document")),
            (Action::OpenProject, tr("Ouvrir un projet")),
            (Action::NewProject, tr("Créer un projet")),
            (Action::Import, tr("Importer une image")),
        ] {
            if item(ui, a, name, &self.keys.label(a)) {
                *action = Some(a);
            }
        }
        ui.add_space(10.);
        ui.separator();
        ui.add_space(8.);
        let a = Action::Learning;
        if item(ui, a, tr("Visite guidée"), &self.keys.label(a)) {
            *action = Some(a);
        }
        for (page, name) in [
            (Page::Manual, tr("Manuel")),
            (Page::Tutorials, tr("Tutoriels")),
        ] {
            let a = Action::Help(page);
            if item(ui, a, name, &self.keys.label(a)) {
                *action = Some(a);
            }
        }
    }
    fn recents(&mut self, ui: &mut Ui, command: &mut Option<Command>) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Récents")).strong().size(ui_size() + 4.));
            ui.add_space(12.);
            ui.selectable_value(&mut self.home.projects, false, tr("Fichiers"));
            ui.selectable_value(&mut self.home.projects, true, tr("Projets"));
        });
        ui.add_space(7.);
        let project = self.home.projects;
        let empty = if project {
            self.projects.recent().is_empty()
        } else {
            self.files.recent().is_empty()
        };
        if empty {
            ui.add_space(14.);
            ui.label(small(if project {
                tr("Aucun projet récent")
            } else {
                tr("Aucun fichier récent")
            }));
        } else {
            ScrollArea::vertical()
                .id_salt(("welcome-recent", project))
                .max_height(302.)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if project {
                        for path in self.projects.recent() {
                            if recent(ui, path, false) {
                                *command = Some(Command::Open(path.clone()));
                            }
                        }
                    } else {
                        for r in self.files.recent() {
                            if recent(ui, &r.path, r.mapped) {
                                *command = Some(Command::File(r.clone()));
                            }
                        }
                    }
                });
        }
        ui.add_space(16.);
        let hover = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let color = if hover {
            colors().accent
        } else {
            colors().border
        };
        let width = ui.available_width();
        let (r, _) =
            ui.allocate_exact_size(vec2(width, if empty { 112. } else { 46. }), Sense::hover());
        let p = ui.painter_at(r);
        p.rect(r, 6., colors().panel, (1., color), StrokeKind::Inside);
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            tr("Déposez un fichier ou un projet ici"),
            FontId::proportional(ui_size()),
            if hover {
                colors().accent
            } else {
                colors().muted
            },
        );
    }
    fn welcome_body(
        &mut self,
        ui: &mut Ui,
        action: &mut Option<Action>,
        command: &mut Option<Command>,
    ) {
        let w = ui.available_width();
        let (r, _) = ui.allocate_exact_size(vec2(w, 60.), Sense::hover());
        wordmark(ui.painter(), r.left_center(), 1.);
        ui.painter().text(
            r.left_center() + vec2(249., 4.),
            Align2::LEFT_CENTER,
            env!("CARGO_PKG_VERSION"),
            FontId::monospace(13.),
            colors().muted,
        );
        if self.tabs.len() > 1 || self.tabs[0].source_path().is_some() || self.tabs[0].doc.dirty() {
            let rect = Rect::from_center_size(r.right_center() - vec2(92., 0.), vec2(184., 32.));
            if ui
                .put(rect, Button::new(tr("Reprendre l’édition")))
                .clicked()
            {
                self.home.hide();
            }
        }
        ui.add_space(17.);
        ui.separator();
        ui.add_space(20.);
        let width = (w * 0.42).clamp(280., 365.);
        if w > 610. {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(vec2(width, 1.), Layout::top_down(Align::Min), |ui| {
                    self.quick(ui, action)
                });
                ui.add_space(24.);
                ui.vertical(|ui| self.recents(ui, command));
            });
        } else {
            self.quick(ui, action);
            ui.add_space(15.);
            self.recents(ui, command);
        }
        ui.add_space(21.);
        let (tip, a) = TIPS[self.home.tip];
        Frame::new()
            .inner_margin(16.)
            .corner_radius(6.)
            .fill(colors().panel)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.colored_label(colors().accent, tr("Astuce"));
                    ui.label(mono(self.keys.label(a), colors().muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(tr("Suivante")).clicked() {
                            self.home.tip = (self.home.tip + 1) % TIPS.len();
                        }
                    });
                });
                ui.add_space(3.);
                ui.label(tr(tip));
            });
        ui.add_space(10.);
        ui.horizontal_wrapped(|ui| {
            if self.home.settings.news && ui.link(tr("Nouveautés de cette version")).clicked() {
                *action = Some(Action::Help(Page::Releases));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.link(tr("Options de démarrage")).clicked() {
                    *action = Some(Action::Help(Page::Options));
                }
            });
        });
    }
    pub fn welcome(
        &mut self,
        ui: &mut Ui,
        action: &mut Option<Action>,
        command: &mut Option<Command>,
    ) {
        CentralPanel::default()
            .frame(Frame::new().fill(colors().background))
            .show(ui, |ui| {
                if !self.message.is_empty() {
                    Frame::new()
                        .fill(colors().surface)
                        .inner_margin(9.)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal_wrapped(|ui| {
                                if ui.small_button("×").clicked() {
                                    self.message.clear();
                                }
                                ui.colored_label(colors().warning, &self.message);
                            });
                        });
                }
                if self.projects.busy() || self.import.is_some() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(tr("Ouverture…"));
                    });
                }
                if self.home.empty {
                    return;
                }
                let space = ui.available_size();
                let top = ((space.y - 675.) * 0.36).clamp(16., 105.);
                ScrollArea::vertical().id_salt("welcome").show(ui, |ui| {
                    ui.add_space(top);
                    let width = (space.x - 62.).clamp(160., 955.);
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(width, 1.),
                            Layout::top_down(Align::Min),
                            |ui| self.welcome_body(ui, action, command),
                        );
                    });
                    ui.add_space(20.);
                });
            });
    }
}
