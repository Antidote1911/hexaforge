use super::*;
use crate::interface::tr;
use crate::timeline::TabId;
use chrono::{DateTime, FixedOffset, Local, Utc};
use hexaforge_editor::text::Encoding;
use std::io;

const LABEL: &str = "Insérer une date, une heure ou une couleur";
const PATTERNS: [&str; 7] = [
    "%Y-%m-%d",
    "%d/%m/%Y",
    "%H:%M",
    "%H:%M:%S",
    "%Y-%m-%d %H:%M:%S",
    "%+",
    "%s",
];

#[derive(Clone)]
pub(super) struct Options {
    color: bool,
    utc: bool,
    pattern: String,
    color_format: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            color: false,
            utc: false,
            pattern: PATTERNS[4].into(),
            color_format: 0,
        }
    }
}

pub(crate) struct Form {
    options: Options,
    time: DateTime<FixedOffset>,
    picker: colors::Picker,
    target: Target,
}

#[derive(PartialEq, Eq)]
struct Target {
    tab: TabId,
    revision: u64,
    pos: u64,
    anchor: Option<u64>,
    encoding: Encoding,
}

impl Target {
    fn new(tab: &Tab) -> Self {
        Self {
            tab: tab.id,
            revision: tab.doc.revision(),
            pos: tab.cursor.pos,
            anchor: tab.cursor.anchor,
            encoding: tab.text.encoding,
        }
    }
}

pub(crate) fn available(tab: &Tab) -> bool {
    tab.text.visible
        && tab.save.is_none()
        && !tab.columns.active()
        && tab.doc.capabilities().can_insert()
}

impl Tools {
    pub(crate) fn insertion(&self, tab: &Tab) -> io::Result<Form> {
        if !available(tab) {
            return Err(io::Error::other(tr(
                "Choisissez une vue texte modifiable en mode linéaire.",
            )));
        }
        Ok(Form {
            options: self.insertion.clone(),
            time: Local::now().fixed_offset(),
            picker: self.color.state.clone(),
            target: Target::new(tab),
        })
    }

    pub(crate) fn remember_insertion(&mut self, form: &Form) {
        self.insertion.clone_from(&form.options);
        if form.options.color {
            self.color.state.clone_from(&form.picker);
        }
    }
}

fn format_time(time: DateTime<FixedOffset>, pattern: &str) -> io::Result<String> {
    let mut value = String::new();
    if pattern.is_empty() || time.format(pattern).write_to(&mut value).is_err() || value.is_empty()
    {
        return Err(io::Error::other(tr("Format de date ou d’heure invalide.")));
    }
    Ok(value)
}

impl Form {
    fn instant(&self) -> DateTime<FixedOffset> {
        if self.options.utc {
            self.time.with_timezone(&Utc).fixed_offset()
        } else {
            self.time
        }
    }

    fn preview(&self, tab: &Tab) -> io::Result<String> {
        if !available(tab) || self.target != Target::new(tab) {
            return Err(io::Error::other(tr(
                "Le document ou sa sélection a changé.",
            )));
        }
        let value = if self.options.color {
            if !self.picker.valid() {
                return Err(io::Error::other(tr(
                    "Corrigez la couleur avant l’insertion.",
                )));
            }
            self.picker.outputs()[self.options.color_format]
                .1
                .clone()
                .ok_or_else(|| io::Error::other(tr("Aucun nom exact")))?
        } else {
            format_time(self.instant(), &self.options.pattern)?
        };
        tab.text.encoding.bytes(&value)?;
        Ok(value)
    }

    pub(crate) fn apply(&self, tab: &mut Tab) -> io::Result<()> {
        let value = self.preview(tab)?;
        let insert = tab.cursor.insert;
        tab.cursor.insert = true;
        let result = tab.write_text(&value, LABEL);
        tab.cursor.insert = insert;
        result
    }

    pub(crate) fn show(&mut self, ui: &mut Ui, tab: &Tab) -> bool {
        ui.set_min_width(464.);
        ui.heading(tr(LABEL));
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.options.color, false, tr("Date et heure"));
            ui.selectable_value(&mut self.options.color, true, tr("Couleur"));
        });
        ui.separator();
        if self.options.color {
            self.picker.picker(ui, tab);
            ui.horizontal_wrapped(|ui| {
                for (i, (label, _)) in self.picker.outputs().into_iter().enumerate() {
                    ui.selectable_value(&mut self.options.color_format, i, tr(label));
                }
            });
        } else {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.options.utc, false, tr("Heure locale"));
                ui.selectable_value(&mut self.options.utc, true, "UTC");
                if ui.button(tr("Actualiser")).clicked() {
                    self.time = Local::now().fixed_offset();
                }
            });
            let instant = self.instant();
            ui.horizontal_wrapped(|ui| {
                for pattern in PATTERNS {
                    let example = instant.format(pattern).to_string();
                    if ui
                        .selectable_label(
                            pattern == self.options.pattern,
                            mono(example, colors().text),
                        )
                        .on_hover_text(pattern)
                        .clicked()
                    {
                        self.options.pattern = pattern.into();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr("Format"));
                ui.add(
                    TextEdit::singleline(&mut self.options.pattern)
                        .font(TextStyle::Monospace)
                        .char_limit(128)
                        .desired_width(338.),
                );
            });
            ui.label(small(tr(
                "La date et l’heure restent fixes jusqu’à Actualiser.",
            )));
        }
        ui.separator();
        let selection = tab.cursor.selection(tab.doc.len()).is_some();
        ui.label(small(tr(if selection {
            "Remplacer la sélection par"
        } else {
            "Insérer au curseur"
        })));
        match self.preview(tab) {
            Ok(text) => {
                ui.add(
                    Label::new(mono(text, colors().accent))
                        .wrap()
                        .selectable(true),
                );
                true
            }
            Err(error) => {
                warning(ui, &error.to_string());
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};

    fn document() -> io::Result<Tab> {
        let mut data = Encoding::Utf16Le.bom().to_vec();
        data.extend(Encoding::Utf16Le.bytes("AéB")?);
        let mut t = Tab {
            doc: Document::from_bytes(data, Access::Resizable),
            ..Default::default()
        };
        t.toggle_text()?;
        Ok(t)
    }

    #[test]
    fn preview_is_frozen_and_replacement_preserves_encoding_and_undo() -> io::Result<()> {
        let mut t = document()?;
        t.cursor.select(4..6);
        let original = t.doc.snapshot().slice(0..t.doc.len())?;
        let mut form = Tools::default().insertion(&t)?;
        form.time = DateTime::parse_from_rfc3339("2026-12-27T00:15:30+01:00").unwrap();
        assert_eq!(form.preview(&t)?, "2026-12-27 00:15:30");
        form.options.utc = true;
        form.options.pattern = "%d/%m/%Y %H:%M %:z".into();
        assert_eq!(form.preview(&t)?, "26/12/2026 23:15 +00:00");
        form.apply(&mut t)?;
        assert_eq!(
            t.doc.snapshot().slice(2..t.doc.len())?,
            Encoding::Utf16Le.bytes("A26/12/2026 23:15 +00:00B")?
        );
        assert!(t.doc.undo().is_some());
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, original);
        Ok(())
    }

    #[test]
    fn insertion_never_overwrites_or_uses_a_stale_target() -> io::Result<()> {
        let mut t = document()?;
        t.cursor.go(4, false, t.doc.len());
        t.cursor.insert = false;
        let mut tools = Tools::default();
        let mut form = tools.insertion(&t)?;
        form.options.pattern = "%Q".into();
        assert!(form.apply(&mut t).is_err());
        assert!(!t.doc.dirty());
        form.options.color = true;
        form.options.color_format = 3;
        assert_eq!(form.preview(&t)?, "cornflowerblue");
        let mut other = document()?;
        assert!(form.apply(&mut other).is_err());
        form.apply(&mut t)?;
        tools.remember_insertion(&form);
        assert!(!t.cursor.insert);
        assert_eq!(
            t.doc.snapshot().slice(2..t.doc.len())?,
            Encoding::Utf16Le.bytes("AcornflowerblueéB")?
        );
        assert!(form.apply(&mut t).is_err());
        assert!(tools.insertion(&t)?.options.color);
        t.doc.set_locked(true);
        assert!(tools.insertion(&t).is_err());
        Ok(())
    }
}
