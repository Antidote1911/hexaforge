use super::{
    Input, Language, Prepared, Profiles, Style,
    style::{Braces, Indent},
};
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, config, job::Job, theme::*, widgets};
use eframe::egui::*;
use std::{
    io,
    ops::Range,
    time::{Duration, Instant},
};

pub struct Form {
    profiles: Profiles,
    lang: Language,
    selection: Option<Range<u64>>,
    selected: bool,
    last: Option<(Language, Style, bool)>,
    due: Option<Instant>,
    job: Option<Job<Prepared>>,
    preview: Option<Prepared>,
    lines: Vec<String>,
    truncated: bool,
    error: String,
    notice: String,
}
impl Form {
    pub fn new(t: &Tab, profiles: &Profiles) -> io::Result<Self> {
        let selection = t.cursor.selection(t.doc.len());
        Input::new(t, selection.clone())?;
        let lang = Language::guess(
            t.text
                .current_syntax()
                .unwrap_or_else(|| t.detected_syntax()),
            &t.source_name(),
        )
        .or(profiles.last)
        .unwrap_or(Language::Json);
        Ok(Self {
            profiles: profiles.clone(),
            lang,
            selected: selection.is_some(),
            selection,
            last: None,
            due: None,
            job: None,
            preview: None,
            lines: Vec::new(),
            truncated: false,
            error: String::new(),
            notice: String::new(),
        })
    }
    pub fn applied(&self) -> Profiles {
        let mut profiles = self.profiles.clone();
        profiles.last = Some(self.lang);
        profiles
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        self.preview
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Aperçu indisponible")))?
            .apply(t)
    }
    fn update(&mut self, ui: &mut Ui, t: &Tab) {
        let style = self.profiles.get(self.lang);
        let key = (self.lang, style, self.selected);
        if self.last != Some(key) {
            self.last = Some(key);
            self.job = None;
            self.preview = None;
            self.lines.clear();
            self.truncated = false;
            self.error.clear();
            self.due = Some(Instant::now() + Duration::from_millis(150));
        }
        if self.due.is_some_and(|at| Instant::now() >= at) {
            self.due = None;
            let lang = self.lang;
            let selection = if self.selected {
                self.selection.clone()
            } else {
                None
            };
            match Input::new(t, selection) {
                Ok(input) => {
                    self.job = Some(Job::named(
                        say!("Aperçu · {}" => "Preview · {}", lang.name()),
                        move |progress| input.prepare(lang, style, progress),
                    ))
                }
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Err(e) => self.error = e.to_string(),
                Ok(prepared) => {
                    let normalized = prepared.formatted.replace("\r\n", "\n").replace('\r', "\n");
                    let mut lines = normalized.lines();
                    for line in lines.by_ref().take(2000) {
                        let mut chars = line.chars();
                        let mut label: String = chars.by_ref().take(512).collect();
                        if chars.next().is_some() {
                            self.truncated = true;
                            label.push('…');
                        }
                        self.lines
                            .push(label.replace('\t', &" ".repeat(style.width.into())));
                    }
                    self.truncated |= lines.next().is_some();
                    self.preview = Some(prepared);
                }
            }
        }
        if self.due.is_some() || self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
    fn options(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut style = self.profiles.get(lang);
        let code = lang.filename().is_some();
        ui.horizontal_wrapped(|ui| {
            ui.label("Indentation");
            ComboBox::from_id_salt("indent")
                .width(146.)
                .selected_text(match style.indent {
                    Indent::Spaces => tr("Espaces"),
                    Indent::Tabs => tr("Tabulations"),
                    Indent::ForceTabs => tr("Tabulations forcées"),
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut style.indent, Indent::Spaces, tr("Espaces"));
                    ui.selectable_value(&mut style.indent, Indent::Tabs, tr("Tabulations"));
                    if code {
                        ui.selectable_value(
                            &mut style.indent,
                            Indent::ForceTabs,
                            tr("Tabulations forcées"),
                        );
                    }
                });
            ui.add(
                DragValue::new(&mut style.width)
                    .range(1..=16)
                    .suffix(" col."),
            );
            ui.separator();
            if code {
                ui.label(tr("Accolades"));
                ComboBox::from_id_salt("braces")
                    .selected_text(style.braces.key())
                    .show_ui(ui, |ui| {
                        for b in Braces::ALL {
                            ui.selectable_value(&mut style.braces, b, b.key());
                        }
                    });
                ui.label(tr("Largeur"));
                ui.add(
                    DragValue::new(&mut style.columns)
                        .range(0..=500)
                        .suffix(" col."),
                )
                .on_hover_text(tr("Zéro pour désactiver la limite"));
            } else {
                ui.checkbox(
                    &mut style.compact,
                    if lang == Language::Json {
                        tr("JSON compact")
                    } else {
                        tr("Resserrer les balises de bloc")
                    },
                );
            }
        });
        if code {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut style.cases, tr("Indenter les case"));
                ui.checkbox(&mut style.pad, tr("Espace après if, for, while"));
                ui.checkbox(&mut style.short, tr("Fonctions courtes sur une ligne"));
            });
        } else {
            ui.label(small(match lang {
                Language::Json=>tr("Les nombres, les chaînes et l’ordre des clés restent inchangés."),
                Language::Html=>tr("Balises appariées requises. Le texte en ligne, les scripts et les blocs préformatés sont préservés."),
                _=>tr("Seuls les espaces entre éléments sont modifiés. Le contenu mixte et xml:space sont préservés."),
            }));
        }
        self.profiles.set(lang, style);
        ui.horizontal_wrapped(|ui| {
            if ui
                .button(tr("Importer…"))
                .on_hover_text(tr(
                    "Profils JSON ou options Artistic Style pour le langage courant",
                ))
                .clicked()
                && let Some(path) = crate::locations::StyleIn
                    .dialog()
                    .set_title(tr("Importer des profils de formatage"))
                    .pick_file()
            {
                self.notice = self
                    .profiles
                    .import(&path, lang)
                    .unwrap_or_else(|e| e.to_string());
            }
            if ui
                .button(tr("Exporter…"))
                .on_hover_text(tr("Tous les profils de formatage"))
                .clicked()
                && let Some(path) = crate::locations::StyleOut
                    .dialog()
                    .set_file_name("formatage.json")
                    .save_file()
            {
                self.notice = match config::save(&path, &self.profiles) {
                    Ok(()) => tr("Profils exportés").to_owned(),
                    Err(e) => e.to_string(),
                };
            }
            if ui
                .button(say!("Réinitialiser {}" => "Reset {}", lang.name()))
                .clicked()
            {
                self.profiles.set(lang, Style::initial(lang));
                self.notice.clear();
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(if code { "clang-format" } else { "HexaForge" }));
            });
        });
        if !self.notice.is_empty() {
            ui.add(Label::new(small(&self.notice)).truncate())
                .on_hover_text(&self.notice);
        }
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        let available = ui.ctx().content_rect().size();
        let detached = ui.ctx().viewport_id() != ViewportId::ROOT;
        let width = if detached {
            ui.available_width().max(380.)
        } else {
            (available.x - 72.).clamp(380., 722.)
        };
        ui.set_width(width);
        ui.horizontal_wrapped(|ui| {
            ui.heading(tr("Formater le texte"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(small(tr(t.text.encoding.name())));
                ui.separator();
                ui.add_enabled_ui(self.selection.is_some(), |ui| {
                    ui.selectable_value(&mut self.selected, true, tr("Sélection"));
                });
                ui.selectable_value(&mut self.selected, false, tr("Document"));
            });
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            for lang in Language::ALL {
                if ui
                    .selectable_value(&mut self.lang, lang, lang.name())
                    .changed()
                {
                    self.notice.clear();
                }
            }
        });
        ui.add_space(4.);
        self.options(ui);
        ui.separator();
        self.update(ui, t);
        let mut valid = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(small(if self.truncated {
                tr("APERÇU PARTIEL")
            } else {
                tr("APERÇU")
            }));
            if let Some(p) = &self.preview {
                ui.label(mono(
                    say!(
                        "{} → {} octets" => "{} → {} bytes",
                        p.input.range.end - p.input.range.start,
                        p.bytes.len()
                    ),
                    colors().accent,
                ));
                match p.validate(t) {
                    Ok(()) => valid = true,
                    Err(e) => {
                        ui.label(small(e.to_string()));
                    }
                }
            }
        });
        let height = if detached {
            (ui.available_height() - ui.spacing().interact_size.y - 44.).max(90.)
        } else {
            (available.y - 390.).clamp(90., 310.)
        };
        Frame::new()
            .fill(colors().background)
            .inner_margin(8.)
            .corner_radius(4.)
            .show(ui, |ui| {
                ui.set_min_size(vec2(ui.available_width(), height));
                if !self.error.is_empty() {
                    ui.add(
                        Label::new(RichText::new(&self.error).color(colors().warning)).truncate(),
                    )
                    .on_hover_text(&self.error);
                    if ui.button(tr("Relancer l’aperçu")).clicked() {
                        self.last = None;
                    }
                } else if let Some(job) = &self.job {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Formatage"), job));
                } else if self.preview.is_some() {
                    let row_height = ui.text_style_height(&TextStyle::Monospace);
                    ui.spacing_mut().interact_size.y = row_height;
                    let syntax = self.lang.syntax();
                    let mut lexer = crate::text_view::Lexer::default();
                    ScrollArea::both()
                        .id_salt("format-preview")
                        .max_height(height)
                        .show_rows(ui, row_height, self.lines.len(), |ui, range| {
                            for i in range.start.saturating_sub(32)..range.end {
                                let line = &self.lines[i];
                                let colors_by_char = lexer.preview(syntax, line);
                                if i < range.start {
                                    continue;
                                }
                                ui.horizontal(|ui| {
                                    ui.label(mono(format!("{:>4}   ", i + 1), colors().muted));
                                    let mut job = text::LayoutJob::default();
                                    let mut start = 0;
                                    let mut color = colors().text;
                                    for ((byte, _), &next) in
                                        line.char_indices().zip(colors_by_char)
                                    {
                                        if next != color {
                                            if byte > start {
                                                job.append(
                                                    &line[start..byte],
                                                    0.,
                                                    TextFormat::simple(
                                                        FontId::monospace(value_size()),
                                                        color,
                                                    ),
                                                );
                                            }
                                            start = byte;
                                            color = next;
                                        }
                                    }
                                    job.append(
                                        &line[start..],
                                        0.,
                                        TextFormat::simple(FontId::monospace(value_size()), color),
                                    );
                                    ui.add(Label::new(job).extend());
                                });
                            }
                        });
                } else {
                    ui.spinner();
                }
            });
        valid
    }
}
