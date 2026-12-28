use super::*;
use crate::interface::tr;
use std::io;

impl Shape {
    fn label(self) -> &'static str {
        match self {
            Self::Auto => tr("Automatique"),
            Self::Thin => tr("Trait fin"),
            Self::Line => tr("Trait moyen"),
            Self::Bold => tr("Trait épais"),
            Self::Thick => tr("Trait très épais"),
            Self::Underline => tr("Souligné"),
            Self::Block => tr("Bloc"),
            Self::Outline => tr("Contour"),
        }
    }
}

impl Style {
    fn controls(&mut self, ui: &mut Ui, title: &str) {
        ui.label(title);
        ComboBox::from_id_salt(title)
            .width(132.)
            .selected_text(self.shape.label())
            .show_ui(ui, |ui| {
                for shape in [
                    Shape::Auto,
                    Shape::Thin,
                    Shape::Line,
                    Shape::Bold,
                    Shape::Thick,
                    Shape::Underline,
                    Shape::Block,
                    Shape::Outline,
                ] {
                    ui.selectable_value(&mut self.shape, shape, shape.label());
                }
            });
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            for (mode, label) in [
                (Animation::Steady, tr("Fixe")),
                (Animation::Blink, tr("Clignotant")),
                (Animation::Fade, tr("Fondu")),
            ] {
                ui.selectable_value(&mut self.animation, mode, label);
            }
        });
        ui.add_enabled(
            self.animation != Animation::Steady,
            DragValue::new(&mut self.period_ms)
                .speed(10.)
                .range(300..=3000)
                .suffix(" ms"),
        )
        .on_hover_text(tr("Durée d’un cycle complet"));
        ui.end_row();
    }
}

impl Settings {
    pub fn validate(self) -> io::Result<()> {
        if self.height > 4
            || self.spacing.iter().any(|s| *s > 24)
            || !(1..=600).contains(&self.delay)
            || [self.insert, self.overwrite]
                .iter()
                .any(|s| !(300..=3000).contains(&s.period_ms))
        {
            return Err(io::Error::other(tr("Réglages de l’éditeur hors limites")));
        }
        Ok(())
    }

    fn preview(self, ui: &mut Ui) {
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), 60.), Sense::hover());
        let p = ui.painter();
        p.rect_filled(area, 4., colors().background);
        for (i, (name, style)) in [
            (tr("Insertion"), self.insert),
            (tr("Écrasement"), self.overwrite),
            (tr("Inactif"), self.insert),
        ]
        .into_iter()
        .enumerate()
        {
            let center = area.left_center() + vec2((i as f32 + 0.5) * area.width() / 3., 0.);
            p.text(
                center - vec2(0., 15.),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(13.),
                colors().muted,
            );
            let pen = if i == 2 {
                Pen::inactive(self)
            } else {
                Pen::new(ui.ctx(), style, self, ui.ctx().time(), true)
            };
            for (n, byte) in ["48", "65", "78", "61"].iter().enumerate() {
                let cell = Rect::from_center_size(
                    center + vec2((n as f32 - 1.5) * 29., 9.),
                    vec2(26., 23.),
                );
                let invert = n == 1 && pen.paint(p, cell);
                p.text(
                    cell.center(),
                    Align2::CENTER_CENTER,
                    *byte,
                    FontId::monospace(15.),
                    if invert {
                        colors().background
                    } else {
                        colors().text
                    },
                );
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        ui.label(small(tr("CURSEURS")));
        self.preview(ui);
        ui.add_space(5.);
        Grid::new("cursor-modes")
            .spacing(vec2(10., 5.))
            .show(ui, |ui| {
                self.insert.controls(ui, tr("Insertion"));
                self.overwrite.controls(ui, tr("Écrasement"));
            });
        ui.label(small(tr(
            "Automatique suit le surlignage de la grille et utilise un trait en vue texte.",
        )));
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Extension verticale"));
            ui.add(DragValue::new(&mut self.height).range(0..=4).suffix(" pt"));
            ui.add_space(14.);
            ui.checkbox(
                &mut self.show_inactive,
                tr("Afficher le curseur des vues inactives"),
            );
        });
        ui.separator();
        ui.label(small(tr("INTERLIGNE")));
        ui.horizontal_wrapped(|ui| {
            for (n, label) in [tr("Grille"), tr("Texte")].iter().enumerate() {
                ui.label(*label);
                ui.add(slider(
                    Slider::new(&mut self.spacing[n], 0..=24).suffix(" pt"),
                ));
                ui.add_space(14.);
            }
        });
        ui.separator();
        ui.label(small(tr("RECHERCHER, REMPLACER ET ALLER À")));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.bottom, false, tr("En haut"));
            ui.selectable_value(&mut self.bottom, true, tr("En bas"));
            ui.add_space(12.);
            ui.checkbox(&mut self.auto_hide, tr("Masquer après"));
            ui.add_enabled(
                self.auto_hide,
                DragValue::new(&mut self.delay).range(1..=600).suffix(" s"),
            );
        });
        ui.label(small(tr(
            "Le délai commence une fois la barre quittée. Les résultats restent accessibles.",
        )));
        #[cfg(target_os = "linux")]
        {
            ui.separator();
            ui.checkbox(
                &mut self.ime,
                tr("Autoriser la méthode de saisie Linux (IME)"),
            )
            .on_hover_text(tr(
                "Composition en vue texte et dans les colonnes de caractères de la grille.",
            ));
        }
        ui.add_space(4.);
        if ui.button(tr("Rétablir ces réglages")).clicked() {
            *self = Self::default();
        }
    }
}
