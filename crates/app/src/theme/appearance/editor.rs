use super::*;
use crate::theme::{mono, small};

const LABELS: [&str; 12] = [
    "Fond de la grille",
    "Panneaux",
    "Boutons et lignes",
    "Séparateurs",
    "Texte principal",
    "Texte secondaire",
    "Accent et curseur",
    "Sélection",
    "Modifications",
    "Valeurs et ASCII",
    "Ligne active",
    "Zéros et espaces",
];

fn preview(ui: &mut Ui, value: &Swatches) {
    let c = Colors::from(*value);
    Frame::new()
        .fill(c.background)
        .stroke((1., c.border))
        .corner_radius(5.)
        .inner_margin(10.)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(mono("ADRESSE", c.muted));
                ui.add_space(18.);
                ui.label(mono("00 01 02 03 04 05 06 07   08 09 0A 0B", c.muted));
                ui.add_space(6.);
                ui.label(mono("ASCII", c.muted));
            });
            ui.horizontal(|ui| {
                ui.label(mono("00000010", c.accent));
                ui.add_space(9.);
                ui.label(mono("48 65 78 61", c.text).background_color(c.selection));
                ui.label(mono("46 6F 72 67", c.text));
                ui.add_space(8.);
                ui.label(mono("65", c.warning));
                ui.label(mono("00 00 00", c.zero));
                ui.add_space(6.);
                ui.label(mono("HexaForge···", c.value));
            });
        });
}
pub(crate) fn swatches(ui: &mut Ui, value: &mut Swatches) {
    ui.horizontal_wrapped(|ui| {
        for (name, palette) in THEMES {
            if ui.selectable_label(*value == palette, name).clicked() {
                *value = palette;
            }
        }
        if !THEMES.iter().any(|t| t.1 == *value) {
            ui.label(small("Personnalisé"));
        }
    });
    ui.add_space(6.);
    preview(ui, value);
    ui.add_space(6.);
    Grid::new("swatches")
        .num_columns(4)
        .min_col_width(30.)
        .spacing(vec2(12., 7.))
        .show(ui, |ui| {
            for (i, rgb) in value.iter_mut().enumerate() {
                ui.color_edit_button_srgb(rgb)
                    .on_hover_text(format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2]));
                ui.allocate_ui_with_layout(
                    vec2(210., 22.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_min_width(210.);
                        ui.label(LABELS[i]);
                    },
                );
                if i % 2 == 1 {
                    ui.end_row();
                }
            }
        });
}

fn palette(ui: &mut Ui, theme: &mut ThemeFile) -> io::Result<()> {
    swatches(ui, &mut theme.palette);
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut theme.compact, "Commandes compactes");
        ui.add_space(12.);
        ui.add(Slider::new(&mut theme.corners, 0..=12).text("Arrondi des angles"));
    });
    ui.add_space(5.);
    ui.horizontal_wrapped(|ui| -> io::Result<()> {
        if ui.button("Importer…").clicked()
            && let Some(path) = crate::locations::ThemeIn
                .dialog()
                .add_filter("Thème HexaForge", &["json"])
                .pick_file()
        {
            let input = fs::File::open(path)?;
            if !input.metadata()?.is_file() || input.metadata()?.len() > 65536 {
                return Err(io::Error::other("Fichier de thème invalide"));
            }
            let value: ThemeFile = serde_json::from_reader(input.take(65537))?;
            value.validate()?;
            *theme = value;
        }
        if ui.button("Exporter…").clicked()
            && let Some(path) = crate::locations::ThemeOut
                .dialog()
                .add_filter("Thème HexaForge", &["json"])
                .set_file_name("theme.json")
                .save_file()
        {
            config::save(&path, theme)?;
        }
        ui.label(small("Couleurs, style et tailles de police."));
        Ok(())
    })
    .inner
}

fn typography(ui: &mut Ui, settings: &mut Settings) -> io::Result<()> {
    ui.label(small("Chaque zone conserve sa propre taille. Les valeurs, la grille et le texte utilisent des polices à chasse fixe."));
    ui.add_space(8.);
    for (i, path) in settings.fonts.iter_mut().enumerate() {
        let (min, max) = LIMITS[i];
        ui.horizontal_wrapped(|ui| -> io::Result<()> {
            ui.add_sized([85., 24.], Label::new(NAMES[i]).halign(Align::Min));
            ui.add(Slider::new(&mut settings.theme.sizes[i], min..=max).suffix(" pt"));
            let label = path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|p| p.to_str())
                .unwrap_or("Intégrée");
            ui.add_sized([135., 23.], Label::new(label).truncate())
                .on_hover_text(label);
            if ui.button("Choisir…").clicked()
                && let Some(file) = crate::locations::Font
                    .dialog()
                    .add_filter("Police", &["ttf", "otf"])
                    .pick_file()
            {
                read_font(&file, i > 0)?;
                *path = Some(file);
            }
            if ui
                .add_enabled(path.is_some(), Button::new("Rétablir"))
                .clicked()
            {
                *path = None;
            }
            Ok(())
        })
        .inner?;
        let size = settings.theme.sizes[i] as f32;
        let font = if i == 0 {
            FontId::proportional(size)
        } else {
            FontId::monospace(size)
        };
        let sample = [
            "Fichier   Édition   Recherche   Affichage",
            "UInt32     0x1234ABCD    305441741",
            "0000FF10    48 65 78 61 46 6F 72 67",
            "struct Mesure { u32 valeur; };",
        ][i];
        ui.add(Label::new(RichText::new(sample).font(font).color(colors().value)).truncate());
        ui.separator();
    }
    ui.label(small("Choisissez un fichier TTF ou OTF local. Le changement de police prend effet à l’application des réglages."));
    Ok(())
}

impl Appearance {
    pub fn modal(&mut self, ctx: &Context) {
        let Some(mut draft) = self.draft.take() else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        let modified = draft != self.current;
        let modal =
            crate::settings::modal(ctx, crate::settings::Page::Appearance, modified, |ui| {
                let rect = ctx.content_rect();
                ui.set_width(crate::settings::width(ctx));
                ui.heading("Apparence");
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in ["Thème et couleurs", "Polices", "Éditeur", "Fenêtre"]
                        .iter()
                        .enumerate()
                    {
                        if ui.selectable_value(&mut self.page, i, *label).clicked() {
                            self.error.clear();
                        }
                    }
                });
                ui.separator();
                ScrollArea::new([self.page == 2, true])
                    .id_salt(self.page)
                    .auto_shrink([false, true])
                    .max_height((rect.height() - 220.).max(102.))
                    .show(ui, |ui| {
                        let result = match self.page {
                            0 => palette(ui, &mut draft.theme),
                            1 => typography(ui, &mut draft),
                            2 => {
                                draft.editor.show(ui);
                                Ok(())
                            }
                            _ => {
                                ui.label(small("ÉCHELLE DE L’INTERFACE"));
                                ui.horizontal_wrapped(|ui| {
                                    ui.add(
                                        Slider::new(&mut draft.zoom, 75..=200)
                                            .step_by(5.)
                                            .suffix(" %"),
                                    );
                                    for n in [100, 125, 150, 200] {
                                        ui.selectable_value(&mut draft.zoom, n, format!("{n} %"));
                                    }
                                });
                                ui.add_space(10.);
                                ui.label(small("RENDU"));
                                ui.checkbox(&mut draft.antialias, "Lisser les contours des formes");
                                ui.checkbox(
                                    &mut draft.pixel_grid,
                                    "Aligner le texte et les traits sur les pixels",
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Limite d’images par seconde");
                                    ui.selectable_value(&mut draft.max_fps, 0, "Auto");
                                    for fps in [30, 60, 90, 120, 144, 240] {
                                        ui.selectable_value(
                                            &mut draft.max_fps,
                                            fps,
                                            fps.to_string(),
                                        );
                                    }
                                });
                                ui.label(small(
                                    "Un curseur animé continue à se rafraîchir au repos.",
                                ));
                                ui.add_space(10.);
                                ui.label(small("BUREAU"));
                                ui.checkbox(&mut draft.fullscreen, "Plein écran");
                                ui.checkbox(
                                    &mut draft.decorations,
                                    "Décorations natives de la fenêtre",
                                );
                                ui.checkbox(&mut draft.on_top, "Garder la fenêtre au premier plan");
                                #[cfg(target_os = "linux")]
                                ui.checkbox(
                                    &mut draft.desktop_menu,
                                    "Partager les menus avec le bureau (AppMenu sous X11)",
                                );
                                ui.label(small(
                                    "Le gestionnaire de fenêtres peut limiter ces options.",
                                ));
                                Ok(())
                            }
                        };
                        if let Err(e) = result {
                            self.error = e.to_string();
                        }
                    });
                if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tout rétablir").clicked() {
                        draft = Settings::default();
                        self.error.clear();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        crate::settings::buttons(ui, modified, &mut save, &mut cancel);
                    });
                });
            });
        if cancel || modal.should_close() {
            return;
        }
        if save {
            match self.apply(ctx, draft.clone(), true) {
                Ok(()) => self.error.clear(),
                Err(e) => self.error = e.to_string(),
            }
        }
        self.draft = Some(draft);
    }
}
