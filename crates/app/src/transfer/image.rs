use super::*;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::records::{Export as Plan, ExportOptions, ImportOptions, Variant};
use std::path::Path;

#[derive(Default, Serialize, Deserialize, Clone, Copy)]
#[serde(default)]
pub struct Settings {
    pub automatic: bool,
    pub import: ImportOptions,
}
impl Settings {
    pub fn applies(self, path: &Path) -> bool {
        self.automatic
            && path.extension().and_then(|v| v.to_str()).is_some_and(|s| {
                matches!(
                    s.to_ascii_lowercase().as_str(),
                    "hex" | "ihx" | "ihex" | "srec" | "s19" | "s28" | "s37" | "mot"
                )
            })
    }
    pub fn show(&mut self, ui: &mut Ui) {
        ui.label(RichText::new(tr("Intel HEX et Motorola S-Record")).strong());
        ui.checkbox(
            &mut self.automatic,
            tr("Importer automatiquement selon l’extension"),
        );
        ui.label(small(tr(
            "Extensions .hex, .ihex, .ihx, .srec, .s19, .s28, .s37 et .mot",
        )));
        ui.separator();
        ui.label(tr("Unité des adresses à l’import"));
        for (name, words) in [
            ("Intel HEX", &mut self.import.intel_words),
            ("Motorola", &mut self.import.motorola_words),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([100., 24.], Label::new(name));
                units(ui, words);
            });
        }
        ui.label(small(tr("En mode mots, chaque adresse du fichier est multipliée par deux. Les longueurs restent exprimées en octets.")));
        ui.separator();
        ui.checkbox(
            &mut self.import.rebase,
            tr("Utiliser la première adresse comme base de l’onglet"),
        );
        ui.label(small(tr("Retire l’espace vide avant le premier enregistrement. L’adresse affichée de chaque octet est conservée.")));
        gaps(ui, &mut self.import.fill);
        ui.label(small(tr("Les adresses sans données restent absentes si le remplissage est désactivé. Les préférences s’appliquent aux prochains imports.")));
    }
}
fn units(ui: &mut Ui, words: &mut bool) {
    ui.selectable_value(words, false, tr("Octets"));
    ui.selectable_value(words, true, tr("Mots de 16 bits"));
}
fn gaps(ui: &mut Ui, fill: &mut Option<u8>) {
    ui.horizontal(|ui| {
        let mut enabled = fill.is_some();
        if ui
            .checkbox(&mut enabled, tr("Remplir les trous avec"))
            .changed()
        {
            *fill = enabled.then_some(0xff);
        }
        if let Some(value) = fill {
            ui.add(
                DragValue::new(value)
                    .hexadecimal(2, false, true)
                    .prefix("0x")
                    .range(0..=255),
            );
        }
    });
}

pub(super) struct Form {
    pub(super) settings: ExportOptions,
    pub(super) error: String,
    selection: Option<Range<u64>>,
    selected: bool,
    first: String,
    cached: Option<(ExportOptions, bool, String, io::Result<Plan>)>,
}
impl Form {
    pub fn new(t: &Tab, settings: ExportOptions) -> Self {
        let selection = t.cursor.selection(t.doc.len());
        let mut form = Self {
            settings,
            selected: selection.is_some(),
            selection,
            first: String::new(),
            cached: None,
            error: String::new(),
        };
        form.reset_address(t);
        form
    }
    fn range(&self, t: &Tab) -> Range<u64> {
        if self.selected
            && let Some(r) = &self.selection
        {
            r.clone()
        } else {
            0..t.doc.len()
        }
    }
    fn reset_address(&mut self, t: &Tab) {
        let range = self.range(t);
        let start = if let Some(map) = &t.mapping {
            let i = map.regions.partition_point(|r| r.end <= range.start);
            map.regions
                .get(i)
                .map_or(range.start, |r| range.start.max(r.start))
        } else {
            range.start
        };
        self.first = format!("0x{:X}", t.base.display(start));
    }
    fn build(&self, t: &Tab) -> io::Result<Plan> {
        Plan::new(
            t.doc.snapshot().subrange(self.range(t))?,
            hexaforge_editor::number(&self.first)?,
            self.settings,
        )
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.heading(tr("Exporter une image mémoire"));
        ui.horizontal(|ui| {
            ComboBox::from_id_salt("records-format")
                .width(275.)
                .selected_text(self.settings.variant.name())
                .show_ui(ui, |ui| {
                    for variant in Variant::ALL {
                        ui.selectable_value(&mut self.settings.variant, variant, variant.name());
                    }
                });
            ui.separator();
            let old = self.selected;
            ui.selectable_value(&mut self.selected, false, tr("Document"));
            ui.add_enabled_ui(self.selection.is_some(), |ui| {
                ui.selectable_value(&mut self.selected, true, tr("Sélection"));
            });
            if self.selected != old {
                self.reset_address(t);
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(tr("Première adresse en octets"));
            ui.add(
                TextEdit::singleline(&mut self.first)
                    .font(TextStyle::Monospace)
                    .desired_width(140.)
                    .char_limit(32),
            );
            if ui.button(tr("Adresse affichée")).clicked() {
                self.reset_address(t);
            }
        });
        ui.horizontal(|ui| {
            ui.label(tr("Adressage"));
            units(ui, &mut self.settings.words);
            ui.separator();
            ui.add(
                DragValue::new(&mut self.settings.width)
                    .range(1..=self.settings.variant.max_width())
                    .suffix(tr(" o / ligne")),
            );
            ui.checkbox(&mut self.settings.crlf, "CRLF");
        });
        gaps(ui, &mut self.settings.fill);
        if self.settings.words {
            ui.label(small(tr("Les adresses écrites valent la moitié des adresses en octets. Largeur et adresse de départ paires requises.")));
        }
        ui.separator();
        if self
            .cached
            .as_ref()
            .is_none_or(|(settings, selected, first, _)| {
                (*settings, *selected, first) != (self.settings, self.selected, &self.first)
            })
        {
            self.cached = Some((
                self.settings,
                self.selected,
                self.first.clone(),
                self.build(t),
            ));
            self.error.clear();
        }
        let preview = self
            .cached
            .as_ref()
            .unwrap()
            .3
            .as_ref()
            .map_err(|e| e.to_string())
            .and_then(|plan| {
                let text = plan.preview(7).map_err(|e| e.to_string())?;
                Ok((plan.size(), plan.region_count(), text))
            });
        let enabled = preview.is_ok() && t.save.is_none();
        match preview {
            Ok((size, n, text)) => {
                ui.horizontal(|ui| {
                    ui.strong("Aperçu");
                    ui.label(mono(format!("{size} o"), colors().value));
                    ui.label(small(say!("{n} région(s) source" => "Source regions: {n}")));
                });
                Frame::new()
                    .fill(colors().background)
                    .inner_margin(10.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ScrollArea::both().max_height(225.).show(ui, |ui| {
                            ui.add(Label::new(mono(text, colors().text)).extend());
                        });
                    });
            }
            Err(e) => {
                ui.colored_label(colors().warning, e);
            }
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button(tr("Annuler")).clicked() {
                ui.close();
            }
            ui.add_enabled(
                enabled,
                Button::new(tr("Exporter…")).fill(colors().selection),
            )
            .clicked()
        })
        .inner
    }
}

impl App {
    pub(super) fn export_image(&mut self, f: &Form) -> io::Result<bool> {
        let t = &self.tabs[self.active];
        let variant = f.settings.variant;
        let ext = variant.extension();
        let Some(path) = crate::locations::ExportImage
            .dialog()
            .add_filter(variant.name(), &[ext])
            .set_file_name(format!("image.{ext}"))
            .save_file()
        else {
            return Ok(false);
        };
        let plan = f.build(t)?;
        self.write_export(path, move |out, progress| plan.write(out, progress))?;
        self.transfer.prefs.records = f.settings;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extension_detection_requires_opt_in() {
        let mut options = Settings::default();
        assert!(!options.applies(Path::new("data.hex")));
        options.automatic = true;
        for ext in ["hex", "ihx", "ihex", "srec", "S19", "s28", "s37", "mot"] {
            assert!(options.applies(Path::new(&format!("data.{ext}"))));
        }
        assert!(!options.applies(Path::new("data.hex.bin")));
    }
}
