use super::*;
use crate::{
    interface::tr,
    theme::{mono, slider, small},
};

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
                ui.label(mono(tr("ADRESSE"), c.muted));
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
fn caption(ui: &mut Ui, title: &str) {
    ui.allocate_ui_with_layout(vec2(62., 24.), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(62.);
        ui.label(small(tr(title)));
    });
}
// Each button shows its own theme.
fn choice(ui: &mut Ui, name: &str, palette: Swatches, value: &mut Swatches) -> Response {
    let c = Colors::from(palette);
    let chosen = *value == palette;
    let (fill, stroke) = if chosen {
        (c.selection, Stroke::new(2., c.accent))
    } else {
        (c.background, Stroke::new(1., c.border))
    };
    let color = if chosen { c.selected() } else { c.text };
    let response = ui.add(
        Button::new(RichText::new(name).color(color))
            .fill(fill)
            .stroke(stroke),
    );
    if response.clicked() {
        *value = palette;
    }
    response
}
pub(crate) fn swatches(ui: &mut Ui, value: &mut Swatches) {
    for (light, title) in [(false, tr("SOMBRES")), (true, tr("CLAIRS"))] {
        ui.horizontal_wrapped(|ui| {
            caption(ui, tr(title));
            for (name, palette) in THEMES {
                let c = Colors::from(palette);
                if c.light() != light {
                    continue;
                }
                choice(ui, tr(name), palette, value);
            }
        });
    }
    let external = files::list(ui.ctx());
    if !external.is_empty() {
        ui.horizontal_wrapped(|ui| {
            caption(ui, tr("FICHIERS"));
            for (i, theme) in external.iter().enumerate() {
                match &theme.theme {
                    Ok(palette) => {
                        ui.push_id(i, |ui| choice(ui, &theme.name, *palette, value))
                            .inner
                            .on_hover_text(theme.path.display().to_string());
                    }
                    Err(e) => {
                        ui.add_enabled(false, Button::new(&theme.name))
                            .on_disabled_hover_text(format!("{} · {e}", theme.path.display()));
                    }
                }
            }
        });
    }
    if !THEMES
        .iter()
        .map(|t| t.1)
        .chain(external.iter().filter_map(|t| t.theme.clone().ok()))
        .any(|palette| palette == *value)
    {
        ui.label(small(tr("Personnalisé")));
    }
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
                        ui.label(tr(LABELS[i]));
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
        ui.checkbox(&mut theme.compact, tr("Commandes compactes"));
        ui.add_space(12.);
        ui.add(slider(
            Slider::new(&mut theme.corners, 0..=12).text(tr("Arrondi des angles")),
        ));
    });
    ui.add_space(5.);
    ui.horizontal_wrapped(|ui| -> io::Result<()> {
        if ui.button(tr("Importer…")).clicked()
            && let Some(path) = crate::locations::ThemeIn
                .dialog()
                .add_filter(tr("Thème HexaForge"), &["json"])
                .pick_file()
        {
            *theme = files::read(&path, theme)?.1;
        }
        if ui.button(tr("Exporter…")).clicked()
            && let Some(path) = crate::locations::ThemeOut
                .dialog()
                .add_filter(tr("Thème HexaForge"), &["json"])
                .set_file_name("theme.json")
                .save_file()
        {
            let name = path.file_stem().unwrap_or_default().to_string_lossy();
            let bytes = files::write(&name, theme)?;
            config::write_atomic(&path, |f| io::Write::write_all(f, &bytes))?;
            files::refresh();
        }
        ui.label(small(tr("Couleurs, style et tailles de police.")));
        Ok(())
    })
    .inner?;
    ui.horizontal_wrapped(|ui| -> io::Result<()> {
        let key = Id::unique("theme-name");
        let mut name = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_default();
        ui.add(
            TextEdit::singleline(&mut name)
                .char_limit(48)
                .desired_width(150.)
                .hint_text(tr("Nom du thème")),
        );
        let add = ui
            .add_enabled(
                !name.trim().is_empty(),
                Button::new(tr("Ajouter à mes thèmes")),
            )
            .on_hover_text(tr("Enregistrer ces couleurs dans un nouveau fichier"))
            .clicked();
        let saved = if add {
            files::add(&files::folder()?, &name, theme).map(|_| {
                name.clear();
                files::refresh();
            })
        } else {
            Ok(())
        };
        ui.data_mut(|d| d.insert_temp(key, name));
        let dir = files::folder()?;
        if ui
            .button(tr("Ouvrir le dossier des thèmes"))
            .on_hover_text(dir.display().to_string())
            .clicked()
        {
            fs::create_dir_all(&dir)?;
            std::thread::spawn(move || crate::documents::open_with_system(dir.as_os_str()));
        }
        saved
    })
    .inner
}

fn typography(ui: &mut Ui, settings: &mut Settings) -> io::Result<()> {
    ui.label(small(tr("Chaque zone conserve sa propre taille. Les valeurs, la grille et le texte utilisent des polices à chasse fixe.")));
    ui.add_space(8.);
    for (i, path) in settings.fonts.iter_mut().enumerate() {
        let (min, max) = LIMITS[i];
        ui.horizontal_wrapped(|ui| -> io::Result<()> {
            ui.add_sized([85., 24.], Label::new(tr(NAMES[i])).halign(Align::Min));
            ui.add(slider(
                Slider::new(&mut settings.theme.sizes[i], min..=max).suffix(" pt"),
            ));
            let label = path
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|p| p.to_str())
                .unwrap_or(tr("Intégrée"));
            ui.add_sized([135., 23.], Label::new(label).truncate())
                .on_hover_text(label);
            if ui.button(tr("Choisir…")).clicked()
                && let Some(file) = crate::locations::Font
                    .dialog()
                    .add_filter(tr("Police"), &["ttf", "otf"])
                    .pick_file()
            {
                read_font(&file, i > 0)?;
                *path = Some(file);
            }
            if ui
                .add_enabled(path.is_some(), Button::new(tr("Rétablir")))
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
            tr("Fichier   Édition   Recherche   Affichage"),
            "UInt32     0x1234ABCD    305441741",
            "0000FF10    48 65 78 61 46 6F 72 67",
            tr("struct Mesure { u32 valeur; };"),
        ][i];
        ui.add(Label::new(RichText::new(sample).font(font).color(colors().value)).truncate());
        ui.separator();
    }
    ui.label(small(tr("Choisissez un fichier TTF ou OTF local. Le changement de police prend effet à l’application des réglages.")));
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
                ui.heading(tr("Apparence"));
                ui.horizontal_wrapped(|ui| {
                    for (i, label) in [
                        tr("Thème et couleurs"),
                        tr("Polices"),
                        tr("Éditeur"),
                        tr("Fenêtre"),
                    ]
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
                    .max_height(
                        (rect.height()
                            - if ctx.viewport_id() == ViewportId::ROOT {
                                220.
                            } else {
                                140.
                            })
                        .max(102.),
                    )
                    .show(ui, |ui| {
                        let result = match self.page {
                            0 => palette(ui, &mut draft.theme),
                            1 => typography(ui, &mut draft),
                            2 => {
                                draft.editor.show(ui);
                                Ok(())
                            }
                            _ => {
                                ui.label(small(tr("ÉCHELLE DE L’INTERFACE")));
                                ui.horizontal_wrapped(|ui| {
                                    ui.add(slider(
                                        Slider::new(&mut draft.zoom, 75..=200)
                                            .step_by(5.)
                                            .suffix(" %"),
                                    ));
                                    for n in [100, 125, 150, 200] {
                                        ui.selectable_value(&mut draft.zoom, n, format!("{n} %"));
                                    }
                                });
                                ui.checkbox(
                                    &mut draft.zoom_bar,
                                    tr("Afficher la réglette d’échelle en bas à droite"),
                                );
                                ui.add_space(10.);
                                ui.label(small(tr("RENDU")));
                                ui.checkbox(
                                    &mut draft.antialias,
                                    tr("Lisser les contours des formes"),
                                );
                                ui.checkbox(
                                    &mut draft.pixel_grid,
                                    tr("Aligner le texte et les traits sur les pixels"),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(tr("Limite d’images par seconde"));
                                    ui.selectable_value(&mut draft.max_fps, 0, tr("Auto"));
                                    for fps in [30, 60, 90, 120, 144, 240] {
                                        ui.selectable_value(
                                            &mut draft.max_fps,
                                            fps,
                                            fps.to_string(),
                                        );
                                    }
                                });
                                ui.label(small(tr(
                                    "Un curseur animé continue à se rafraîchir au repos.",
                                )));
                                ui.add_space(10.);
                                ui.label(small(tr("BUREAU")));
                                ui.checkbox(&mut draft.fullscreen, tr("Plein écran"));
                                ui.checkbox(
                                    &mut draft.decorations,
                                    tr("Décorations natives de la fenêtre"),
                                );
                                ui.checkbox(
                                    &mut draft.on_top,
                                    tr("Garder la fenêtre au premier plan"),
                                );
                                #[cfg(target_os = "linux")]
                                ui.checkbox(
                                    &mut draft.desktop_menu,
                                    tr("Partager les menus avec le bureau (AppMenu sous X11)"),
                                );
                                ui.label(small(tr(
                                    "Le gestionnaire de fenêtres peut limiter ces options.",
                                )));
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
                    if ui.button(tr("Tout rétablir")).clicked() {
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
