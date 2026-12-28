use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, range_edit, theme::*, widgets};
use eframe::egui::*;
use hexaforge_core::{Snapshot, scratch::Cache};
use hexaforge_editor::{
    inspector::Kind,
    sort::{Binary, Delimited, KeyType, Lines, Mode, Plan, Settings},
    text::Encoding,
};
use std::{
    io,
    ops::Range,
    sync::Arc,
    time::{Duration, Instant},
};

const SEPARATORS: &[(&str, &str)] = &[
    ("Virgule", ","),
    ("Point-virgule", ";"),
    ("Tabulation", "\t"),
    ("Barre verticale", "|"),
    ("Espace", " "),
    ("Personnalisé", ""),
];
const TYPES: &[(&str, KeyType)] = &[
    ("UInt8", KeyType::Numeric(Kind::Uint(1))),
    ("Int8", KeyType::Numeric(Kind::Int(1))),
    ("UInt16", KeyType::Numeric(Kind::Uint(2))),
    ("Int16", KeyType::Numeric(Kind::Int(2))),
    ("UInt32", KeyType::Numeric(Kind::Uint(4))),
    ("Int32", KeyType::Numeric(Kind::Int(4))),
    ("UInt64", KeyType::Numeric(Kind::Uint(8))),
    ("Int64", KeyType::Numeric(Kind::Int(8))),
    ("Float16", KeyType::Numeric(Kind::Float(2))),
    ("Float32", KeyType::Numeric(Kind::Float(4))),
    ("Float64", KeyType::Numeric(Kind::Float(8))),
    (
        "Chaîne fixe",
        KeyType::String {
            wide: false,
            terminated: false,
            units: 1,
        },
    ),
    (
        "Chaîne terminée par zéro",
        KeyType::String {
            wide: false,
            terminated: true,
            units: 1,
        },
    ),
    (
        "Chaîne 16 bits fixe",
        KeyType::String {
            wide: true,
            terminated: false,
            units: 1,
        },
    ),
    (
        "Chaîne 16 bits terminée par zéro",
        KeyType::String {
            wide: true,
            terminated: true,
            units: 1,
        },
    ),
];
pub struct Form {
    source: Snapshot,
    selection: Option<Range<u64>>,
    selected: bool,
    mode: usize,
    descending: bool,
    binary: Binary,
    key: usize,
    units: usize,
    lines: Lines,
    separator: usize,
    custom: String,
    quotes: bool,
    field: usize,
    cache: Cache,
    budget: range_edit::Settings,
    last: Option<(Settings, Range<u64>)>,
    pending: Option<Instant>,
    job: Option<Job<Plan>>,
    plan: Option<Arc<Plan>>,
    error: String,
}

impl Form {
    pub fn new(t: &Tab, cache: Cache, budget: range_edit::Settings) -> io::Result<Self> {
        let source = t.doc.snapshot().clone();
        let selection = t.cursor.selection(source.len());
        let name = t.source_name().to_ascii_lowercase();
        let mode = if name.ends_with(".csv") || name.ends_with(".tsv") {
            2
        } else if t.text.visible || name.ends_with(".txt") {
            1
        } else {
            0
        };
        let encoding = if t.text.visible {
            t.text.encoding
        } else {
            Encoding::detect(&source.slice(0..source.len().min(4))?).unwrap_or_default()
        };
        Ok(Self {
            source,
            selected: selection.is_some(),
            selection,
            mode,
            descending: false,
            binary: Binary {
                size: 4,
                offset: 0,
                big: t.big,
                key: TYPES[4].1,
            },
            key: 4,
            units: 4,
            lines: Lines {
                encoding,
                ..Default::default()
            },
            separator: if name.ends_with(".tsv") { 2 } else { 0 },
            custom: String::new(),
            quotes: true,
            field: 1,
            cache,
            budget,
            last: None,
            pending: None,
            job: None,
            plan: None,
            error: String::new(),
        })
    }
    fn scope(&self) -> Range<u64> {
        if self.selected
            && let Some(s) = &self.selection
        {
            return s.clone();
        }
        0..self.source.len()
    }
    fn settings(&self) -> Settings {
        let mode = if self.mode == 0 {
            let mut binary = self.binary;
            binary.key = TYPES[self.key].1;
            if let KeyType::String { units, .. } = &mut binary.key {
                *units = self.units
            }
            Mode::Records(binary)
        } else {
            let mut lines = self.lines.clone();
            if self.mode == 2 {
                let separator = SEPARATORS[self.separator].1;
                lines.csv = Some(Delimited {
                    separator: if separator.is_empty() {
                        self.custom.clone()
                    } else {
                        separator.into()
                    },
                    quotes: self.quotes,
                    field: self.field,
                });
            }
            Mode::Text(lines)
        };
        Settings {
            mode,
            descending: self.descending,
        }
    }
    fn update(&mut self, ui: &mut Ui) {
        let key = (self.settings(), self.scope());
        if self.last.as_ref() != Some(&key) {
            self.last = Some(key.clone());
            self.plan = None;
            self.job = None;
            self.error.clear();
            self.pending = Some(Instant::now() + Duration::from_millis(110));
        }
        if self.pending.is_some_and(|at| Instant::now() >= at) {
            self.pending = None;
            let source = self.source.clone();
            let (settings, scope) = key;
            self.job = Some(Job::named(tr("Aperçu du tri"), move |progress| {
                Plan::prepare(source, scope, settings, progress)
            }));
        }
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(plan) => self.plan = Some(Arc::new(plan)),
                Err(e) => self.error = e.to_string(),
            }
        }
        if self.job.is_some() || self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
    }
    fn check(&self, t: &Tab) -> io::Result<&Arc<Plan>> {
        if t.save.is_some() || !self.source.same_root(t.doc.snapshot()) {
            return Err(io::Error::other(tr("La source est occupée ou a changé")));
        }
        let plan = self
            .plan
            .as_ref()
            .filter(|_| self.last.as_ref() == Some(&(self.settings(), self.scope())))
            .ok_or_else(|| io::Error::other(tr("Aperçu indisponible")))?;
        t.doc
            .capabilities()
            .check_edit(plan.before(), plan.size())?;
        if !plan.changed() {
            return Err(io::Error::other(tr("Aucune modification nécessaire")));
        }
        Ok(plan)
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        let plan = Arc::clone(self.check(t)?);
        let budget = self.budget.clone();
        let cache = self.cache.clone();
        budget.validate()?;
        t.save = Some(Job::blocking(tr("Tri"), move |progress| {
            plan.stage(
                &cache,
                budget.limit(),
                budget.directory.as_deref(),
                progress,
            )
            .map(Completion::Sorted)
        }));
        Ok(())
    }
    fn records(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Taille d’un enregistrement"));
            ui.add(
                DragValue::new(&mut self.binary.size)
                    .range(1..=u64::MAX)
                    .suffix(tr(" o")),
            );
            ui.separator();
            ui.label(tr("Décalage de la clé"));
            ui.add(
                DragValue::new(&mut self.binary.offset)
                    .range(0..=u64::MAX)
                    .suffix(tr(" o")),
            );
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Type de clé"));
            ComboBox::from_id_salt("sort-key").width(242.).show_index(
                ui,
                &mut self.key,
                TYPES.len(),
                |i| tr(TYPES[i].0),
            );
            let key = TYPES[self.key].1;
            if matches!(
                key,
                KeyType::String {
                    terminated: false,
                    ..
                }
            ) {
                ui.label(tr("Longueur"));
                ui.add(
                    DragValue::new(&mut self.units)
                        .range(1..=4194304)
                        .suffix(tr(" unités")),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            let endianness = !matches!(
                TYPES[self.key].1,
                KeyType::String { wide: false, .. }
                    | KeyType::Numeric(Kind::Int(1) | Kind::Uint(1))
            );
            ui.add_enabled_ui(endianness, |ui| {
                ui.selectable_value(&mut self.binary.big, false, "Little endian");
                ui.selectable_value(&mut self.binary.big, true, "Big endian");
            });
            ui.separator();
            ui.label(small(tr(
                "Le premier octet de la clé est à l’offset 0 par défaut.",
            )));
        });
    }
    fn text(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Encodage"));
            crate::encodings::select(ui, "sort-encoding", 138., &mut self.lines.encoding);
            ui.separator();
            ui.label(tr("Colonne de départ"));
            ui.add(DragValue::new(&mut self.lines.column).range(1..=4194304));
            ui.checkbox(&mut self.lines.header, tr("Garder l’en-tête"));
        });
        if self.mode == 2 {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Séparateur"));
                ComboBox::from_id_salt("sort-sep").width(130.).show_index(
                    ui,
                    &mut self.separator,
                    SEPARATORS.len(),
                    |i| tr(SEPARATORS[i].0),
                );
                if SEPARATORS[self.separator].1.is_empty() {
                    ui.add(
                        TextEdit::singleline(&mut self.custom)
                            .char_limit(64)
                            .desired_width(80.),
                    );
                }
                ui.label(tr("Champ"));
                ui.add(DragValue::new(&mut self.field).range(1..=4194304));
                ui.checkbox(&mut self.quotes, tr("Champs entre guillemets"));
            });
        }
        ui.horizontal_wrapped(|ui|{
            ui.checkbox(&mut self.lines.numeric,tr("Tri numérique")).on_hover_text(tr("Compare le nombre initial. Les clés sans nombre précèdent les nombres en ordre croissant."));
            ui.add_enabled(!self.lines.numeric,Checkbox::new(&mut self.lines.match_case,tr("Respecter la casse")));
            ui.checkbox(&mut self.lines.trim,tr("Ignorer les espaces de tête"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut self.lines.dedup, tr("Retirer les doublons"))
                .on_hover_text(tr("Conserve la première ligne de chaque clé de tri."));
            ui.checkbox(&mut self.lines.skip_empty, tr("Retirer les lignes vides"));
        });
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 70.).clamp(460., 694.));
        ui.heading(tr("Trier"));
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.mode, 0, tr("Enregistrements binaires"));
            ui.selectable_value(&mut self.mode, 1, tr("Lignes de texte"));
            ui.selectable_value(&mut self.mode, 2, "CSV");
            ui.separator();
            ui.selectable_value(&mut self.descending, false, tr("Croissant"));
            ui.selectable_value(&mut self.descending, true, tr("Décroissant"));
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(self.selection.is_some(), |ui| {
                ui.selectable_value(&mut self.selected, true, tr("Sélection"));
            });
            ui.selectable_value(&mut self.selected, false, tr("Document entier"));
            let r = self.scope();
            ui.label(mono(
                say!(
                    "0x{:08X}   ·   {} octets" => "0x{:08X}   ·   {} bytes",
                    t.base.display(r.start),
                    r.end - r.start
                ),
                colors().muted,
            ));
        });
        ui.separator();
        if self.mode == 0 {
            self.records(ui)
        } else {
            self.text(ui)
        }
        ui.separator();
        self.update(ui);
        ui.label(small(tr("APERÇU DU TRI    ·    ADRESSE D’ORIGINE ET CLÉ")));
        let mut valid = false;
        ui.allocate_ui_with_layout(
            vec2(ui.available_width(), 132.),
            Layout::top_down(Align::Min),
            |ui| {
                if let Some(job) = &self.job {
                    ui.horizontal(|ui| widgets::progress(ui, tr("Lecture des clés"), job));
                } else if !self.error.is_empty() {
                    ui.colored_label(colors().warning, &self.error);
                    if ui.button(tr("Relancer l’aperçu")).clicked() {
                        self.last = None;
                    }
                } else if let Some(p) = &self.plan {
                    for (i, (at, key)) in p.preview.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(mono(
                                format!("{:>2}    0x{:08X}   ", i + 1, t.base.display(*at)),
                                colors().accent,
                            ));
                            ui.add(
                                Label::new(mono(
                                    if key.is_empty() { "∅" } else { key },
                                    colors().text,
                                ))
                                .truncate(),
                            );
                        });
                    }
                    let stats = say!(
                        "{} éléments   ·   {} supprimés   ·   {} octets en sortie" => "{} items   ·   {} removed   ·   {} bytes output",
                        p.total,
                        p.removed,
                        p.size()
                    );
                    ui.colored_label(
                        if p.removed > 0 {
                            colors().warning
                        } else {
                            colors().value
                        },
                        stats,
                    );
                    match self.check(t) {
                        Err(e) => {
                            ui.label(small(e.to_string()));
                        }
                        Ok(_) => valid = true,
                    }
                } else {
                    ui.spinner();
                }
            },
        );
        valid
    }
}
