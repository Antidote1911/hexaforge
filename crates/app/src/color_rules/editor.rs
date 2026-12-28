use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, profiles::Profiles, theme::*};
use eframe::egui::*;

const PRESETS: [(&str, &str, [u8; 3]); 5] = [
    ("Zéros", "value == 0", [113, 142, 177]),
    ("Contrôles", "value < 0x20 || value == 0x7F", [236, 158, 92]),
    ("Non-ASCII", "value >= 0x80", [195, 150, 251]),
    (
        "Alphanumériques",
        "(value >= 0x30 && value <= 0x39) || (value >= 0x41 && value <= 0x5A) || (value >= 0x61 && value <= 0x7A)",
        [98, 212, 184],
    ),
    (
        "Fins de ligne",
        "value == 0x0A || value == 0x0D",
        [255, 147, 176],
    ),
];

pub(super) struct Form {
    set: Set,
    origin: Origin,
    error: String,
}

impl Clause {
    fn edit(&mut self, ui: &mut Ui, can_remove: bool) -> bool {
        let mut remove = false;
        let width = (ui.available_width() - 282.).clamp(124., 500.);
        ui.horizontal_wrapped(|ui| {
            ui.color_edit_button_srgb(&mut self.color);
            ComboBox::from_id_salt("type")
                .width(120.)
                .selected_text(self.format.label())
                .show_ui(ui, |ui| {
                    for choice in [
                        Format::Condition,
                        Format::Bytes,
                        Format::Word,
                        Format::Range,
                        Format::Text,
                        Format::Regex,
                    ] {
                        if ui
                            .selectable_value(&mut self.format, choice, choice.label())
                            .changed()
                        {
                            self.text = choice.example().into();
                        }
                    }
                });
            ui.add(
                TextEdit::singleline(&mut self.text)
                    .font(TextStyle::Monospace)
                    .desired_width(width)
                    .hint_text(self.format.example())
                    .char_limit(1024),
            )
            .on_hover_text(self.format.example());
            match self.format {
                Format::Word => {
                    let label = if self.big { "BE" } else { "LE" };
                    ui.toggle_value(&mut self.big, label)
                        .on_hover_text(tr("Ordre des octets"));
                }
                Format::Text | Format::Regex => {
                    ui.toggle_value(&mut self.ignore_case, "a=A")
                        .on_hover_text(tr("Ignorer la casse ASCII"));
                }
                _ => {}
            }
            if can_remove {
                remove = ui
                    .small_button("×")
                    .on_hover_text(tr("Supprimer le motif"))
                    .clicked();
            }
        });
        remove
    }
}
impl Set {
    fn add(&mut self, name: &str, text: &str, color: [u8; 3]) {
        self.0.push(Rule {
            name: name.to_owned(),
            enabled: true,
            clauses: vec![Clause::new(text, color)],
        });
    }
    pub fn edit(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    self.0.len() < MAX_RULES,
                    Button::new(tr("Ajouter une règle")),
                )
                .clicked()
            {
                self.add(
                    &say!("Règle {}" => "Rule {}", self.0.len() + 1),
                    Format::Condition.example(),
                    [110, 202, 253],
                );
            }
            ui.add_enabled_ui(self.0.len() < MAX_RULES, |ui| {
                ui.menu_button(tr("Préréglages"), |ui| {
                    for (name, test, color) in PRESETS {
                        if ui.button(tr(name)).on_hover_text(test).clicked() {
                            self.add(tr(name), test, color);
                            ui.close();
                        }
                    }
                });
            });
            ui.label(small(tr(
                "La première condition vérifiée donne sa couleur à l’octet.",
            )));
        });
        ui.collapsing(tr("Syntaxe des expressions"),|ui|{
            ui.label(tr("value est l’octet de 0 à 255. offset est sa position physique à partir de zéro."));
            ui.label(mono("value >= 0x80 && (offset & 1) == 0",colors().accent));
            ui.label(small(tr("Comparaisons, &&, ||, !, +, −, *, /, %, &, |, ^, ~, << et >>. Un calcul invalide ignore l’octet.")));
        });
        let mut delete = None;
        let mut swap = None;
        let n = self.0.len();
        for (i, rule) in self.0.iter_mut().enumerate() {
            ui.separator();
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut rule.enabled, "")
                        .on_hover_text(tr("Activer la règle"));
                    ui.add(
                        TextEdit::singleline(&mut rule.name)
                            .desired_width(192.)
                            .char_limit(120)
                            .hint_text(tr("Nom de la règle")),
                    );
                    if ui.small_button(tr("+ Motif")).clicked() {
                        rule.clauses
                            .push(Clause::new("value == 0xFF", [250, 174, 88]));
                    }
                    if ui
                        .add_enabled(i > 0, Button::new(tr("Haut")).small())
                        .clicked()
                    {
                        swap = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(i + 1 < n, Button::new(tr("Bas")).small())
                        .clicked()
                    {
                        swap = Some((i, i + 1));
                    }
                    if ui.small_button(tr("Retirer")).clicked() {
                        delete = Some(i);
                    }
                });
                let mut del = None;
                let many = rule.clauses.len() > 1;
                for (j, c) in rule.clauses.iter_mut().enumerate() {
                    if ui.push_id(("clause", j), |ui| c.edit(ui, many)).inner {
                        del = Some(j);
                    }
                }
                if let Some(j) = del {
                    rule.clauses.remove(j);
                }
            });
        }
        if let Some(i) = delete {
            self.0.remove(i);
        } else if let Some((a, b)) = swap {
            self.0.swap(a, b);
        }
    }
}
impl State {
    pub fn edit(&mut self) {
        self.draft = Some(Form {
            set: self.active.clone(),
            origin: if self.origin == Origin::Profile {
                Origin::Session
            } else {
                self.origin
            },
            error: String::new(),
        });
    }
}
pub fn show(ctx: &Context, enabled: bool, t: &mut Tab, profiles: &mut Profiles) {
    let Some(mut form) = t.colors.draft.take() else {
        return;
    };
    let mut open = true;
    let mut apply = false;
    let has_file = t.source_path().is_some();
    let mut cancel = false;
    crate::secondary::tool(
        ctx,
        Id::unique(("color-rules", t.id)),
        "Règles de couleur",
        &mut open,
        enabled,
        |window| {
            window
                .default_pos(ctx.content_rect().center() - vec2(357., 185.))
                .default_width(714.)
                .min_width(460.)
        },
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(small(tr("APPLIQUER À")));
                ui.selectable_value(&mut form.origin, Origin::Session, tr("Cet onglet"));
                ui.add_enabled_ui(has_file, |ui| {
                    ui.selectable_value(&mut form.origin, Origin::File, tr("Ce fichier"));
                });
                ui.selectable_value(&mut form.origin, Origin::Profile, tr("Hériter du profil"));
            });
            match form.origin {
                Origin::File => {
                    ui.label(small(tr("Les motifs et le chemin de ce fichier seront conservés dans les préférences.")));
                }
                Origin::Profile => {
                    ui.label(small(tr(
                        "Rétablir les règles du profil et retirer les réglages propres au fichier.",
                    )));
                }
                Origin::Session => {
                    ui.label(small(tr("Les motifs de cet onglet sont temporaires. Les réglages enregistrés restent disponibles à la réouverture.")));
                }
            }
            ui.separator();
            ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 272.).max(156.))
                .show(ui, |ui| {
                    if form.origin == Origin::Profile {
                        for r in &t.colors.inherited.0 {
                            ui.label(&r.name);
                        }
                        ui.label(tr(
                            "Modifier les règles héritées dans les profils de documents.",
                        ));
                    } else {
                        form.set.edit(ui);
                    }
                });
            ui.separator();
            for warning in t.colors.applied.scans.diagnostics() {
                ui.colored_label(colors().warning, warning);
            }
            if !form.error.is_empty() {
                ui.colored_label(colors().warning, &form.error);
            }
            ui.horizontal(|ui| {
                apply = ui
                    .add(Button::new(tr("Appliquer")).fill(colors().selection))
                    .clicked();
                cancel = ui.button(tr("Annuler")).clicked();
                if t.colors.busy() {
                    ui.spinner();
                    ui.label(small(tr("Analyse en cours")));
                }
            });
        },
    );
    if apply {
        let result = (|| -> io::Result<()> {
            if form.origin == Origin::Profile {
                form.set = t.colors.inherited.clone();
            }
            let program = form.set.compile()?;
            if has_file && form.origin != Origin::Session {
                profiles.file_colors(t, (form.origin == Origin::File).then(|| form.set.clone()))?;
            }
            t.colors.active = form.set.clone();
            t.colors.applied = program;
            t.colors.origin = form.origin;
            Ok(())
        })();
        match result {
            Ok(()) => {
                ctx.request_repaint();
                return;
            }
            Err(e) => form.error = e.to_string(),
        }
    }
    if open && !cancel {
        t.colors.draft = Some(form);
    }
}
