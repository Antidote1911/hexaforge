use super::Response;
use super::*;
use crate::{interface::tr, locations, theme::*};
use eframe::egui::*;

fn path_field(ui: &mut Ui, path: &mut String, save: bool) -> bool {
    let mut enter = false;
    ui.horizontal(|ui| {
        let field = ui.add(
            TextEdit::singleline(path)
                .hint_text(if save { "station.hfpkg" } else { "station.bt" })
                .desired_width((ui.available_width() - 112.).max(120.)),
        );
        enter = field.lost_focus() && ui.input(|i| i.key_pressed(eframe::egui::Key::Enter));
        if ui.button(tr("Parcourir…")).clicked() {
            let selected = if save {
                locations::WritePackage
                    .dialog()
                    .add_filter("HexaForge", &["hfpkg"])
                    .set_file_name(
                        Path::new(path)
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy(),
                    )
                    .save_file()
            } else {
                locations::ResourceFile.dialog().pick_file()
            };
            if let Some(p) = selected {
                *path = p.display().to_string();
            }
        }
    });
    enter
}

fn field(ui: &mut Ui, name: &'static str, text: &mut String, hint: &'static str, rows: usize) {
    ui.label(tr(name));
    let edit = if rows == 1 {
        TextEdit::singleline(text)
    } else {
        TextEdit::multiline(text).desired_rows(rows)
    };
    ui.add(
        edit.desired_width(ui.available_width().clamp(170., 720.))
            .hint_text(tr(hint))
            .char_limit(if rows == 1 { 4096 } else { 16384 }),
    );
    ui.end_row();
}

impl Draft {
    fn fields(&mut self, ui: &mut Ui) {
        let i = &mut self.info;
        Grid::new("submission")
            .num_columns(2)
            .spacing([14., 6.])
            .show(ui, |ui| {
                ui.label(tr("Famille"));
                ComboBox::from_id_salt("family")
                    .selected_text(tr(self.key.kind.label()))
                    .show_ui(ui, |ui| {
                        for kind in inventory::KINDS {
                            ui.selectable_value(&mut self.key.kind, kind, tr(kind.label()));
                        }
                    });
                ui.end_row();
                field(
                    ui,
                    "Nom dans le paquet *",
                    &mut self.key.filename,
                    "station.bt",
                    1,
                );
                field(ui, "Auteur *", &mut i.authors, "Nom ou pseudonyme", 1);
                field(ui, "Version *", &mut i.version, "1.0", 1);
                field(ui, "Date *", &mut i.date, "AAAA-MM-JJ", 1);
                field(
                    ui,
                    "Objet *",
                    &mut i.description,
                    "Décrivez le rôle de cette ressource",
                    1,
                );
                field(ui, "Catégorie *", &mut i.category, tr("Mesures"), 1);
                field(
                    ui,
                    "Masques de fichiers",
                    &mut i.masks,
                    "*.hfm, *.station",
                    1,
                );
                field(ui, "Signature", &mut i.signature, "48 46 ?? 01", 1);
                field(
                    ui,
                    "Historique *",
                    &mut i.changes,
                    "Modifications apportées dans cette version",
                    2,
                );
                field(ui, "Modifié par", &mut i.change_by, "Nom ou pseudonyme", 1);
                field(
                    ui,
                    "Prérequis",
                    &mut i.requires,
                    "Versions et dépendances",
                    1,
                );
                field(
                    ui,
                    "Autorisations",
                    &mut self.permissions,
                    "Une par ligne",
                    2,
                );
            });
    }

    fn content(&self, ui: &mut Ui) {
        let width = 16;
        ui.label(mono(
            format!(
                "{} · {} {}",
                self.key.filename,
                self.data.len(),
                tr("octets")
            ),
            colors().value,
        ));
        if self.data.len() <= 65536
            && let Ok(text) = std::str::from_utf8(&self.data)
            && !text.contains('\0')
        {
            ScrollArea::both()
                .id_salt("attachment-text")
                .show(ui, |ui| {
                    ui.add(
                        Label::new(RichText::new(text).monospace())
                            .extend()
                            .selectable(true),
                    );
                });
        } else {
            let height = ui.text_style_height(&TextStyle::Monospace);
            ScrollArea::both().id_salt("attachment-bytes").show_rows(
                ui,
                height,
                self.data.len().div_ceil(width),
                |ui, range| {
                    for row in range {
                        let off = row * width;
                        let bytes = &self.data[off..(off + width).min(self.data.len())];
                        let ascii: String = bytes
                            .iter()
                            .map(|&b| {
                                if b.is_ascii_graphic() {
                                    char::from(b)
                                } else {
                                    '.'
                                }
                            })
                            .collect();
                        ui.monospace(format!("{off:08X}   {bytes:02X?}   {ascii}"));
                    }
                },
            );
        }
    }
}

impl Form {
    fn poll(&mut self) {
        if let Some(result) = Job::poll(&mut self.reading) {
            match result {
                Ok(draft) => self.draft = Some(draft),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.preparing) {
            match result {
                Ok(package) => self.preview = Some(package),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.exporting) {
            match result {
                Ok(path) => self.exported = Some(path),
                Err(e) => self.error = e.to_string(),
            }
        }
    }

    pub(in crate::catalogue) fn show(&mut self, ui: &mut Ui) -> Response {
        self.poll();
        let mut response = Response::Stay;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.exporting.is_none(),
                    Button::new(tr("Retour au catalogue")),
                )
                .clicked()
            {
                response = Response::Close;
            }
            ui.separator();
            ui.strong(tr("Préparer un paquet de ressources"));
            if self.reading.is_some() || self.preparing.is_some() || self.exporting.is_some() {
                ui.spinner();
            }
        });
        ui.separator();
        if self.reading.is_some() || self.preparing.is_some() || self.exporting.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(55));
            return response;
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if let Some(path) = &self.exported {
            ui.label(tr(
                "Paquet enregistré sur cet ordinateur. Aucun envoi effectué.",
            ));
            ui.monospace(path.display().to_string());
            if ui.button(tr("Ouvrir le paquet")).clicked() {
                response = Response::Open(path.clone());
            }
        } else if let Some(preview) = &self.preview {
            ui.label(tr("Nouveau fichier .hfpkg"));
            path_field(ui, &mut self.output, true);
            let mut back = false;
            ui.horizontal_wrapped(|ui| {
                back = ui.button(tr("Modifier la fiche")).clicked();
                ui.checkbox(
                    &mut self.approved,
                    tr("J’ai vérifié la fiche et le fichier joint"),
                );
                if ui
                    .add_enabled(
                        self.approved && !self.output.trim().is_empty(),
                        Button::new(tr("Exporter le paquet")),
                    )
                    .clicked()
                {
                    let bytes = preview.bytes.clone();
                    let approved = self.approved;
                    let dest = PathBuf::from(self.output.trim());
                    self.error.clear();
                    self.exporting = Some(Job::blocking("Exporter le paquet", move |_| {
                        Package::export(&bytes, dest, approved)
                    }));
                }
            });
            ui.label(small(tr(
                "Export local uniquement. Vous choisissez ensuite où partager le paquet.",
            )));
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.attachment, false, "catalogue.json");
                ui.selectable_value(&mut self.attachment, true, tr("Fichier joint"));
                ui.label(small(format!("{} {}", preview.bytes.len(), tr("octets"))));
            });
            if self.attachment {
                if let Some(draft) = &self.draft {
                    draft.content(ui);
                }
            } else {
                ScrollArea::both()
                    .id_salt("submission-json")
                    .show(ui, |ui| {
                        ui.add(
                            Label::new(RichText::new(&preview.manifest).monospace())
                                .extend()
                                .selectable(true),
                        );
                    });
            }
            if back {
                self.approved = false;
                self.preview = None;
                self.error.clear();
            }
        } else if let Some(draft) = &mut self.draft {
            let mut change = false;
            ui.horizontal_wrapped(|ui| {
                change = ui.button(tr("Changer de fichier")).clicked();
                if ui.button(tr("Vérifier le paquet")).clicked() {
                    let draft = draft.clone();
                    if self.output.is_empty() {
                        self.output = Path::new(&draft.key.filename)
                            .file_stem()
                            .map(|s| format!("{}.hfpkg", s.to_string_lossy()))
                            .unwrap_or_default();
                    }
                    self.attachment = false;
                    self.error.clear();
                    self.preparing =
                        Some(Job::named("Vérifier le paquet", move |_| draft.package()));
                }
                ui.add(Label::new(small(&self.input)).truncate())
                    .on_hover_text(&self.input);
            });
            ui.label(small(tr("Vérifiez les indications reprises du fichier. Les champs marqués d’un astérisque sont obligatoires.")));
            ScrollArea::both()
                .id_salt("submission-form")
                .show(ui, |ui| draft.fields(ui));
            if change {
                self.draft = None;
                self.error.clear();
                self.output.clear();
            }
        } else {
            ui.label(tr("Choisissez le seul fichier à joindre au paquet."));
            let enter = path_field(ui, &mut self.input, false);
            if (ui.button(tr("Préparer la fiche")).clicked() || enter)
                && !self.input.trim().is_empty()
            {
                let path = PathBuf::from(self.input.trim());
                self.error.clear();
                self.reading = Some(Job::named("Préparer la fiche", move |_| {
                    Draft::read(&path)
                }));
            }
            ui.label(small(tr("HexaForge conserve une copie en mémoire. Les autres fichiers du dossier et les modifications non enregistrées sont exclus.")));
        }
        response
    }
}
