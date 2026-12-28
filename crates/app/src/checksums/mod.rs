mod keys;
mod options;
mod picker;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, config, job::Job, theme::*, timeline::TabId, widgets::progress};
use eframe::egui::*;
use hexaforge_core::checksum::{PROFILES, Report, calculate_with};
use options::*;
use std::{collections::BTreeMap, io, ops::Range, time::Duration};

/// Command-line operations use fixed, unkeyed profiles and never load user settings.
pub(crate) fn fixed_algorithms() -> impl Iterator<Item = (usize, &'static str)> {
    (0..COUNT)
        .filter(|&i| i != CUSTOM && !extra_at(i).is_some_and(|e| e.hmac() || e.sip()))
        .map(|i| (i, label(i)))
}

pub(crate) fn fixed_algorithm(name: &str) -> io::Result<hexaforge_core::checksum::Algorithm> {
    fn canonical(s: &str) -> String {
        s.chars()
            .filter(|c| !matches!(c, '-' | '_' | ' ' | '/' | '[' | ']'))
            .flat_map(char::to_lowercase)
            .collect()
    }
    let key = canonical(name);
    let (index, _) = fixed_algorithms()
        .find(|(_, label)| canonical(label) == key)
        .ok_or_else(|| io::Error::other(tr("Calcul inconnu. Consultez --hash-list.")))?;
    let mut profile = Profile::default();
    profile.enabled.fill(false);
    profile.enabled[index] = true;
    Ok(profile.algorithms()?[0])
}

#[derive(PartialEq, Eq)]
struct DocumentState {
    id: TabId,
    revision: u64,
    base: u64,
    selection: Option<Range<u64>>,
    cursor: Option<u64>,
}
impl DocumentState {
    fn current(t: &Tab, p: &Profile) -> Option<Self> {
        (p.scope != Scope::Text).then(|| Self {
            id: t.id,
            revision: t.doc.revision(),
            base: t.base.0,
            selection: if p.scope == Scope::Selection {
                t.cursor.selection(t.doc.len())
            } else {
                None
            },
            cursor: if (p.scope == Scope::Region
                && (p.start.trim().starts_with(['+', '-']) || p.end.trim().starts_with(['+', '-'])))
                || p.exclude.contains(['+', '-'])
            {
                Some(t.cursor.pos)
            } else {
                None
            },
        })
    }
}

#[derive(Default)]
pub struct Checksums {
    pub visible: bool,
    profile: Profile,
    saved: BTreeMap<String, Profile>,
    name: String,
    text: String,
    advanced: bool,
    keys: keys::Keys,
    filter: String,
    decimal: bool,
    stamp: Option<DocumentState>,
    job: Option<Job<Report>>,
    result: Option<Report>,
    message: String,
}

impl Checksums {
    /// A new window that keeps the saved profiles, for the guided tour.
    pub(crate) fn lend(&mut self) -> Self {
        Self {
            saved: std::mem::take(&mut self.saved),
            ..Default::default()
        }
    }
    pub(crate) fn reclaim(&mut self, other: &mut Self) {
        self.saved = std::mem::take(&mut other.saved);
    }
    pub fn load(&mut self) -> io::Result<()> {
        self.saved = config::load(&config::path("checksums.json")?)?;
        Ok(())
    }
    fn save(&mut self, remove: bool) -> io::Result<()> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(io::Error::other(tr("Donnez un nom au profil")));
        }
        let mut saved = self.saved.clone();
        if remove {
            saved.remove(name);
        } else {
            self.profile.algorithms()?;
            self.profile.seed_value()?;
            saved.insert(name.into(), self.profile.clone());
        }
        config::save(&config::path("checksums.json")?, &saved)?;
        self.saved = saved;
        self.message = if remove {
            tr("Profil supprimé")
        } else {
            tr("Profil enregistré")
        }
        .into();
        Ok(())
    }
    fn reset(&mut self) {
        self.job = None;
        self.result = None;
        self.message.clear();
    }
    fn clear(&mut self) {
        self.reset();
        self.keys = keys::Keys::default();
    }
    pub fn toggle(&mut self, t: &Tab) {
        self.clear();
        self.visible = !self.visible;
        if self.visible {
            let r = t.cursor.selection(t.doc.len());
            self.profile.scope = if r.is_some() {
                Scope::Selection
            } else {
                Scope::Document
            };
            let r = r.unwrap_or(0..t.doc.len());
            self.profile.start = format!("0x{:X}", t.base.display(r.start));
            self.profile.end = format!("0x{:X}", t.base.display(r.end.saturating_sub(1)));
        }
    }
    pub(crate) fn run(&mut self, t: &Tab) -> io::Result<()> {
        self.reset();
        let algorithms = self.profile.algorithms()?;
        let input = self.profile.input(t, &self.text)?;
        let keys = self.keys.read(&self.profile)?;
        self.stamp = DocumentState::current(t, &self.profile);
        self.job = Some(Job::named(
            say!("Empreintes · {}" => "Hashes · {}", t.title()),
            move |progress| {
                calculate_with(
                    &input.source,
                    input.range,
                    &input.excluded,
                    &algorithms,
                    keys.parameters(),
                    progress,
                )
            },
        ));
        Ok(())
    }
    fn profiles(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut selected = false;
            ui.menu_button(tr("Profils"), |ui| {
                if ui.button(tr("Réglages initiaux")).clicked() {
                    selected = true;
                    self.profile = Profile::default();
                    self.name.clear();
                    self.advanced = false;
                    ui.close();
                }
                if !self.saved.is_empty() {
                    ui.separator();
                }
                ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                    for (name, p) in &self.saved {
                        if ui.button(name).clicked() {
                            selected = true;
                            self.name = name.clone();
                            self.profile = p.clone();
                            self.advanced = p.enabled[CUSTOM] || p.fold;
                            ui.close();
                        }
                    }
                });
            });
            if selected {
                self.clear();
            }
            ui.add(
                TextEdit::singleline(&mut self.name)
                    .char_limit(64)
                    .hint_text(tr("Nom du profil"))
                    .desired_width(140.),
            );
            let exists = self.saved.contains_key(self.name.trim());
            if ui
                .add_enabled(
                    !self.name.trim().is_empty(),
                    Button::new(if exists {
                        tr("Actualiser")
                    } else {
                        tr("Mémoriser")
                    }),
                )
                .on_hover_text(tr("Le texte libre et les clés sont exclus du profil."))
                .clicked()
                && let Err(e) = self.save(false)
            {
                self.message = e.to_string();
            }
            if exists
                && ui.button(tr("Supprimer")).clicked()
                && let Err(e) = self.save(true)
            {
                self.message = e.to_string();
            }
            ui.separator();
            ui.toggle_value(&mut self.advanced, tr("Paramètres"));
            containers::menu::MenuButton::new(tr("Calculs"))
                .config(
                    containers::menu::MenuConfig::default()
                        .close_behavior(PopupCloseBehavior::CloseOnClickOutside),
                )
                .ui(ui, |ui| self.picker(ui));
            ui.label(small(
                say!("{} actifs" => "{} active", self.profile.indices().count()),
            ));
        });
    }
    fn source(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        let p = &mut self.profile;
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("SOURCE")));
            ui.selectable_value(&mut p.scope, Scope::Document, tr("Document"));
            ui.add_enabled_ui(t.cursor.selection(t.doc.len()).is_some(), |ui| {
                ui.selectable_value(&mut p.scope, Scope::Selection, tr("Sélection"));
            });
            ui.selectable_value(&mut p.scope, Scope::Region, tr("Région"));
            ui.selectable_value(&mut p.scope, Scope::Text, tr("Texte UTF-8"));
            if p.scope != Scope::Text {
                ui.separator();
                ui.add(Label::new(mono(t.source_name(), colors().accent)).truncate());
            }
        });
        let mut changed = false;
        if p.scope == Scope::Text {
            ScrollArea::vertical()
                .id_salt("input")
                .max_height(85.)
                .show(ui, |ui| {
                    changed = ui
                        .add(
                            TextEdit::multiline(&mut self.text)
                                .code_editor()
                                .desired_rows(2)
                                .desired_width(f32::INFINITY)
                                .hint_text(tr("Texte à identifier")),
                        )
                        .changed();
                });
        }
        ui.horizontal_wrapped(|ui| {
            if p.scope == Scope::Region {
                ui.label(small(tr("De")));
                field(ui, &mut p.start, 125.);
                ui.label(small(tr("à")));
                field(ui, &mut p.end, 125.);
            } else if p.scope == Scope::Selection
                && let Some(r) = t.cursor.selection(t.doc.len())
            {
                ui.label(mono(
                    format!(
                        "0x{:X} → 0x{:X}",
                        t.base.display(r.start),
                        t.base.display(r.end - 1)
                    ),
                    colors().accent,
                ));
            }
            ui.label(small(tr("Exclure")));
            ui.add(
                TextEdit::singleline(&mut p.exclude)
                    .desired_width((ui.available_size_before_wrap().x - 18.).max(156.))
                    .font(TextStyle::Monospace)
                    .hint_text("0x10..0x13, 64, @82"),
            )
            .on_hover_text(tr("Bornes inclusives, @ pour un offset physique."));
        });
        changed
    }
    fn settings(&mut self, ui: &mut Ui) {
        let p = &mut self.profile;
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("SOMMES")));
            for bits in [8, 16, 32, 64] {
                ui.selectable_value(&mut p.precision, bits, bits.to_string());
            }
            ui.label(small(tr("bits en sortie")));
            ui.checkbox(&mut p.fold, tr("Replier les retenues"));
            ui.label(small(tr("Initiale")));
            field(ui, &mut p.start_value, 115.);
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut p.enabled[CUSTOM], tr("CRC supplémentaire"));
            let c = &mut p.crc;
            ComboBox::from_id_salt("profile")
                .width(173.)
                .selected_text(c.name())
                .show_ui(ui, |ui| {
                    for &(name, params) in PROFILES {
                        if ui
                            .selectable_label(c.parse().ok() == Some(params), name)
                            .clicked()
                        {
                            *c = params.into();
                            p.enabled[CUSTOM] = true;
                        }
                    }
                });
            let mut changed = ui
                .add(DragValue::new(&mut c.width).range(1..=64).suffix(" bits"))
                .changed();
            changed |= ui
                .checkbox(&mut c.reflect_in, tr("Réfléchir l’entrée"))
                .changed();
            changed |= ui.checkbox(&mut c.reflect_out, tr("la sortie")).changed();
            p.enabled[CUSTOM] |= changed;
        });
        ui.horizontal_wrapped(|ui| {
            let c = &mut p.crc;
            for (name, value) in [
                (tr("Polynôme"), &mut c.polynomial),
                (tr("Initiale"), &mut c.initial),
                (tr("XOR final"), &mut c.xor),
            ] {
                ui.label(small(name));
                p.enabled[CUSTOM] |= field(ui, value, 148.);
            }
        });
    }
    fn rows(&self) -> Vec<(&'static str, String)> {
        self.profile
            .indices()
            .enumerate()
            .map(|(i, index)| {
                let value = self
                    .result
                    .as_ref()
                    .and_then(|r| r.values.get(i))
                    .map(|v| v.format(self.decimal))
                    .unwrap_or_default();
                (self.profile.name(index), value)
            })
            .collect()
    }
    fn content(&mut self, ui: &mut Ui, t: &Tab) -> Option<String> {
        let mut copy = None;
        let old = self.profile.clone();
        self.profiles(ui);
        ui.separator();
        let changed = self.source(ui, t);
        if self.advanced {
            self.settings(ui);
        }
        let key_changed = self.keys.show(ui, &mut self.profile);
        if old != self.profile
            || key_changed
            || changed
            || self.stamp != DocumentState::current(t, &self.profile)
                && (self.result.is_some() || self.job.is_some())
        {
            self.reset();
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            if let Some(job) = &self.job {
                progress(ui, "Lecture", job);
            } else {
                let ready = self.profile.enabled.contains(&true)
                    && (self.profile.scope == Scope::Text || !t.loading);
                if ui
                    .add_enabled(ready, Button::new(tr("Calculer")).fill(colors().selection))
                    .clicked()
                    && let Err(e) = self.run(t)
                {
                    self.message = e.to_string();
                }
            }
            if let Some(r) = &self.result {
                ui.label(mono(
                    say!("{} octets" => "{} bytes", r.bytes),
                    colors().value,
                ));
            }
            ui.separator();
            ui.selectable_value(&mut self.decimal, false, "Hex");
            ui.selectable_value(&mut self.decimal, true, tr("Déc"))
                .on_hover_text(tr("Valeurs numériques en décimal"));
            if ui
                .add_enabled(self.result.is_some(), Button::new(tr("Copier le tableau")))
                .clicked()
            {
                copy = Some(
                    self.rows()
                        .into_iter()
                        .map(|(name, v)| format!("{name}\t{v}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            if ui
                .button(tr("Effacer"))
                .on_hover_text(tr("Effacer les résultats et les clés"))
                .clicked()
            {
                self.clear();
            }
        });
        if !self.message.is_empty() {
            ui.colored_label(colors().warning, &self.message);
        }
        ui.add_space(3.);
        let rows = self.rows();
        if rows.is_empty() {
            ui.label(small(tr("Choisissez au moins un algorithme dans Calculs.")));
        }
        let width = (ui.available_width() - 252.).max(200.);
        Grid::new("results")
            .num_columns(3)
            .striped(true)
            .spacing(vec2(12., 5.))
            .show(ui, |ui| {
                ui.label(small(tr("ALGORITHME")));
                ui.label(small(tr("RÉSULTAT")));
                ui.end_row();
                for (name, value) in rows {
                    ui.add_sized([144., 22.], Label::new(name).halign(Align::Min).truncate())
                        .on_hover_text(name);
                    let label = if value.is_empty() {
                        "—"
                    } else {
                        value.as_str()
                    };
                    let response = ui
                        .allocate_ui_with_layout(
                            vec2(width, 21.),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.set_width(width);
                                ui.add(
                                    Label::new(mono(
                                        label,
                                        if value.is_empty() {
                                            colors().muted
                                        } else {
                                            colors().value
                                        },
                                    ))
                                    .wrap()
                                    .selectable(true),
                                )
                            },
                        )
                        .inner;
                    if !value.is_empty() {
                        response.context_menu(|ui| {
                            if ui.button(tr("Copier")).clicked() {
                                copy = Some(value.clone());
                                ui.close();
                            }
                        });
                    }
                    if ui
                        .add_enabled(!value.is_empty(), Button::new(tr("Copier")))
                        .clicked()
                    {
                        copy = Some(value);
                    }
                    ui.end_row();
                }
            });
        copy
    }
    pub fn show(&mut self, ctx: &Context, t: &Tab, enabled: bool) -> Option<String> {
        if !self.visible {
            return None;
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(r) => self.result = Some(r),
                Err(e) => self.message = e.to_string(),
            }
        }
        let mut open = true;
        let mut copy = None;
        let rect = ctx.content_rect();
        let size = vec2(
            830f32.min(rect.width() - 40.),
            598f32.min(rect.height() - 65.),
        );
        crate::secondary::tool(
            ctx,
            Id::unique("checksums"),
            "Sommes de contrôle et empreintes",
            &mut open,
            enabled,
            |window| {
                window
                    .min_width(460.)
                    .default_size(size)
                    .default_pos(rect.center() - size * 0.5)
                    .vscroll(true)
            },
            |ui| copy = self.content(ui, t),
        );
        if self.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(40));
        }
        if !open {
            self.clear();
            self.visible = false;
        }
        copy
    }
}

fn field(ui: &mut Ui, value: &mut String, width: f32) -> bool {
    ui.add(
        TextEdit::singleline(value)
            .font(TextStyle::Monospace)
            .desired_width(width),
    )
    .changed()
}
