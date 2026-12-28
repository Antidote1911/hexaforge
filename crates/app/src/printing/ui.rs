use super::*;
use crate::interface::tr;

impl Tool {
    pub(super) fn content(&mut self, ui: &mut Ui, source: &Source) {
        let compact = ui.available_width() < 720.;
        let height = ui.available_height().max(235.);
        if compact {
            ScrollArea::vertical()
                .id_salt("print-small")
                .show(ui, |ui| {
                    self.controls(ui, source);
                    ui.separator();
                    ui.allocate_ui(vec2(ui.available_width(), height.max(460.)), |ui| {
                        self.page_ui(ui, source)
                    });
                });
        } else {
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(354., height),
                    Layout::top_down(Align::Min),
                    |ui| {
                        ui.set_max_width(354.);
                        ScrollArea::vertical()
                            .id_salt("print-options")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.controls(ui, source));
                    },
                );
                ui.separator();
                ui.vertical(|ui| self.page_ui(ui, source));
            });
        }
    }
    fn controls(&mut self, ui: &mut Ui, source: &Source) {
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.headers, false, tr("Mise en page"));
                ui.selectable_value(&mut self.headers, true, tr("En-tête et pied"));
            });
            ui.separator();
            if self.headers {
                self.fields(ui);
            } else {
                self.geometry(ui, source);
            }
            ui.separator();
            if let Ok(layout) = self.settings.layout(source) {
                self.range(ui, layout.pages);
                match self.batch.sheets(layout.pages) {
                    Err(e) => {
                        ui.colored_label(colors().warning, e.to_string());
                    }
                    Ok(count) => {
                        ui.separator();
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .button(tr("Créer un PDF…"))
                                .on_hover_text(tr(
                                    "Enregistrer dans un nouveau fichier, sans écrasement.",
                                ))
                                .clicked()
                                && let Some(mut path) = locations::Pdf
                                    .dialog()
                                    .set_file_name(format!("{}.pdf", source.name))
                                    .add_filter("PDF", &["pdf"])
                                    .save_file()
                            {
                                if path.extension().is_none() {
                                    path.set_extension("pdf");
                                }
                                self.submit(source, Target::File(path));
                            }
                            ui.label(small(format!("{count} {}", tr("pages avec copies"))));
                        });
                        #[cfg(target_os = "linux")]
                        self.printer_controls(ui, source);
                    }
                }
            }
        });
        if let Some(job) = &self.job {
            ui.horizontal_wrapped(|ui| widgets::progress(ui, tr("Préparation…"), job));
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if !self.message.is_empty() {
            ui.colored_label(colors().value, &self.message);
        }
    }
    #[cfg(target_os = "linux")]
    fn printer_controls(&mut self, ui: &mut Ui, source: &Source) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Lister les imprimantes"))
                .on_hover_text(tr("Interroger le service CUPS à la demande."))
                .clicked()
            {
                self.printers.clear();
                self.message.clear();
                self.error.clear();
                self.job = Some(Job::named(tr("Imprimantes"), |_| {
                    cups::printers().map(Outcome::Destinations)
                }));
            }
            if !self.printers.is_empty() {
                ComboBox::from_id_salt("printer")
                    .selected_text(&self.printers[self.printer])
                    .show_ui(ui, |ui| {
                        for (i, p) in self.printers.iter().enumerate() {
                            ui.selectable_value(&mut self.printer, i, p);
                        }
                    });
                if ui.button(tr("Imprimer")).clicked() {
                    self.submit(
                        source,
                        Target::Printer(self.printers[self.printer].clone(), self.settings.paper),
                    );
                }
            }
        });
    }
    fn range(&mut self, ui: &mut Ui, pages: u64) {
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut self.subset, tr("Pages")).changed() && self.subset {
                self.batch.first = self.number.clamp(1, pages);
                self.batch.last = self.batch.first;
            }
            let b = &mut self.batch;
            if !self.subset {
                b.first = 1;
                b.last = pages;
            }
            ui.add_enabled_ui(self.subset, |ui| {
                ui.add(DragValue::new(&mut b.first).range(1..=pages));
                ui.label(tr("à"));
                ui.add(DragValue::new(&mut b.last).range(1..=pages));
            });
            ui.label(small(format!("/ {pages}")));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Copies"));
            ui.add(DragValue::new(&mut self.batch.copies).range(1..=99));
            ui.checkbox(&mut self.batch.collate, tr("Assembler"))
                .on_hover_text(tr("Imprimer chaque exemplaire en entier avant le suivant."));
        });
    }
    fn geometry(&mut self, ui: &mut Ui, source: &Source) {
        let s = &mut self.settings;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut s.selection, false, tr("Document"));
            ui.add_enabled_ui(source.selection.is_some(), |ui| {
                ui.selectable_value(&mut s.selection, true, tr("Sélection"));
            });
            if let Some(r) = &source.selection {
                ui.label(small(format!("{} {}", r.end - r.start, tr("octets"))));
            }
        });
        ui.horizontal_wrapped(|ui| {
            ComboBox::from_id_salt("paper-format")
                .width(76.)
                .selected_text(s.paper.label())
                .show_ui(ui, |ui| {
                    for p in [Paper::A4, Paper::A3, Paper::Letter, Paper::Legal] {
                        ui.selectable_value(&mut s.paper, p, p.label());
                    }
                });
            ui.selectable_value(&mut s.landscape, false, tr("Portrait"));
            ui.selectable_value(&mut s.landscape, true, tr("Paysage"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Courier");
            ui.add(DragValue::new(&mut s.size).range(5..=24).suffix(" pt"));
            ui.checkbox(&mut s.bold, tr("Gras"));
            ui.checkbox(&mut s.italic, tr("Italique"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Octets par ligne"));
            ui.add(DragValue::new(&mut s.columns).range(1..=64));
            for n in [8, 16, 24, 32] {
                ui.selectable_value(&mut s.columns, n, n.to_string());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Marges"));
            ui.selectable_value(&mut self.inches, false, "mm");
            ui.selectable_value(&mut self.inches, true, tr("Pouces"));
        });
        let unit = if self.inches { 25.4 } else { 1. };
        Grid::new("print-margins")
            .num_columns(4)
            .spacing([8., 4.])
            .show(ui, |ui| {
                for (i, (value, label)) in s
                    .margins
                    .iter_mut()
                    .zip([tr("Gauche"), tr("Droite"), tr("Haut"), tr("Bas")])
                    .enumerate()
                {
                    let mut n = *value / unit;
                    ui.label(tr(label));
                    if ui
                        .add(
                            DragValue::new(&mut n)
                                .speed(0.25 / unit)
                                .range(0.0..=420. / unit)
                                .max_decimals(3),
                        )
                        .changed()
                    {
                        *value = n * unit;
                    }
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
        if ui.small_button(tr("Mise en page par défaut")).clicked() {
            *s = Settings::default();
            self.inches = false;
        }
    }

    fn fields(&mut self, ui: &mut Ui) {
        let s = &mut self.settings;
        for (text, label) in [
            (&mut s.header, tr("En-tête")),
            (&mut s.footer, tr("Pied de page")),
        ] {
            ui.label(tr(label));
            ui.add(
                TextEdit::singleline(text)
                    .char_limit(512)
                    .desired_width(f32::INFINITY),
            );
        }
        ui.label(small(tr(
            "Laissez une ligne vide pour la supprimer. Champs disponibles",
        )));
        ui.horizontal_wrapped(|ui| {
            for field in [
                "{file}",
                "{path}",
                "{page}",
                "{pages}",
                "{date}",
                "{time}",
                "{address}",
            ] {
                if ui
                    .small_button(field)
                    .on_hover_text(tr("Copier ce champ"))
                    .clicked()
                {
                    ui.ctx().copy_text(field.into());
                }
            }
        });
        if ui.button(tr("Chemin et pagination")).clicked() {
            s.header = "{path}".into();
            s.footer = "Page {page} / {pages}    ·    {date}  {time}".into();
        }
    }

    fn page_ui(&mut self, ui: &mut Ui, source: &Source) {
        let layout = match self.settings.layout(source) {
            Ok(l) => l,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return;
            }
        };
        self.number = self.number.clamp(1, layout.pages);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(self.number > 1, Button::new("◀"))
                .on_hover_text(tr("Page précédente"))
                .clicked()
            {
                self.number -= 1;
            }
            ui.label(tr("Page"));
            ui.add(DragValue::new(&mut self.number).range(1..=layout.pages));
            ui.label(format!("/ {}", layout.pages));
            if ui
                .add_enabled(self.number < layout.pages, Button::new("▶"))
                .on_hover_text(tr("Page suivante"))
                .clicked()
            {
                self.number += 1;
            }
            ui.separator();
            ui.selectable_value(
                &mut self.zoom,
                0,
                crate::interface::say!("Ajuster" => "Fit page"),
            );
            for z in [100, 150, 200] {
                ui.selectable_value(&mut self.zoom, z, format!("{z} %"));
            }
        });
        if !self
            .preview
            .as_ref()
            .is_some_and(|(s, n, _)| s == &self.settings && *n == self.number)
        {
            self.preview = Some((
                self.settings.clone(),
                self.number,
                layout.page(source, &self.settings, self.number),
            ));
        }
        match &self.preview.as_ref().unwrap().2 {
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
            }
            Ok(page) => {
                ui.label(small(format!(
                    "0x{:X} – 0x{:X}    ·    {} {}    ·    {} {}",
                    source.base.display(page.range.start),
                    source.base.display(page.range.end - 1),
                    page.range.end - page.range.start,
                    tr("octets"),
                    layout.rows,
                    tr("lignes par page")
                )));
                draw(ui, &layout, &self.settings, page, self.zoom);
            }
        }
    }
}

fn draw(ui: &mut Ui, layout: &Sheet, s: &Settings, page: &Page, zoom: u16) {
    let area = ui.available_size().max(vec2(160., 140.));
    let scale = if zoom == 0 {
        ((area.x - 12.) / layout.width).min((area.y - 12.) / layout.height)
    } else {
        f32::from(zoom) / 100.
    };
    let sheet = vec2(layout.width, layout.height) * scale;
    ScrollArea::both()
        .id_salt("print-page")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let (outer, _) = ui.allocate_exact_size(
                (sheet + vec2(8., 8.)).max(area - vec2(2., 2.)),
                Sense::hover(),
            );
            let rect = Rect::from_center_size(outer.center(), sheet);
            let painter = ui.painter_at(rect);
            painter.rect_filled(rect, 1., Color32::WHITE);
            let size = f32::from(s.size) * scale;
            let font = FontId::monospace(size);
            for (y, line) in &page.lines {
                let at = rect.min + vec2(layout.left * scale, y * scale - size);
                let mut format = TextFormat::simple(font.clone(), Color32::BLACK);
                format.italics = s.italic;
                let galley =
                    painter.layout_job(text::LayoutJob::single_section(line.clone(), format));
                if s.bold {
                    painter.galley(at + vec2(0.04 * size, 0.), galley.clone(), Color32::BLACK);
                }
                painter.galley(at, galley, Color32::BLACK);
            }
        });
}
