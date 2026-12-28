use super::*;
use crate::interface::say;
use crate::interface::tr;

pub(super) struct Bar<'a> {
    pub tasks: &'a mut job::Activity,
    pub keys: &'a shortcuts::Keys,
    pub clipboard: &'a mut clipboard::SystemClipboard,
    pub layout: &'a mut grid::LayoutOptions,
    pub message: &'a mut String,
    pub files: &'a mut preferences::Files,
    pub journal_available: bool,
}

fn field(
    ui: &mut Ui,
    label: impl Into<String>,
    color: Color32,
    hint: impl Into<String>,
) -> Response {
    ui.add(Button::new(mono(label, color)).frame(false))
        .on_hover_text(hint.into())
}
impl Bar<'_> {
    fn copy(&mut self, ui: &Ui, text: String) {
        if let Err(e) = self.clipboard.set_text(ui.ctx(), text) {
            *self.message = e.to_string();
        }
    }
    fn count(&mut self, ui: &mut Ui, label: String, n: u64, color: Color32) {
        let response = field(
            ui,
            label,
            color,
            say!(
                "{n} octets · 0x{n:X}\nCopier la taille décimale · clic droit pour les autres formats" => "{n} bytes · 0x{n:X}\nCopy the decimal size · right-click for other formats"
            ),
        );
        if response.clicked() {
            self.copy(ui, n.to_string());
        }
        response.context_menu(|ui| {
            for value in [n.to_string(), format!("0x{n:X}"), format!("0b{n:b}")] {
                if ui
                    .button(say!("Copier {value}" => "Copy {value}"))
                    .clicked()
                {
                    self.copy(ui, value);
                    ui.close();
                }
            }
        });
    }

    pub fn show(&mut self, ui: &mut Ui, t: &mut Tab, action: &mut Option<Action>) {
        ui.spacing_mut().button_padding = vec2(4., 2.);
        ui.spacing_mut().item_spacing.x = 4.;
        ui.horizontal_wrapped(|ui| {
            let len = t.doc.len();
            let caps = t.doc.capabilities();
            if !caps.editable() {
                if ui
                    .add_enabled(
                        t.doc.can_lock() && t.save.is_none(),
                        Button::new(RichText::new(tr("Lecture seule")).color(colors().warning))
                            .frame(false),
                    )
                    .on_hover_text(self.keys.hint(Lock))
                    .clicked()
                {
                    *action = Some(Lock);
                }
            } else if field(
                ui,
                if t.cursor.insert { "INS" } else { tr("ÉCR") },
                colors().accent,
                self.keys.hint(Insert),
            )
            .clicked()
                && caps.can_insert()
            {
                *action = Some(Insert);
            }
            t.insertions
                .show(ui, self.layout.warn_insert && !t.text.visible);
            if t.text.visible {
                t.text_status(ui, action);
                if let Some((line, column)) = t.text_position()
                    && field(
                        ui,
                        format!("Ln {line}  Col {column}"),
                        colors().accent,
                        self.keys.hint(Jump),
                    )
                    .clicked()
                {
                    t.nav.open_line();
                }
            } else {
                let button = field(
                    ui,
                    t.grid.format.label().to_uppercase(),
                    colors().muted,
                    tr("Configurer la grille"),
                );
                Popup::menu(&button)
                    .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| self.layout.menu(ui));
                if let Some(sheet) = &t.charset
                    && field(
                        ui,
                        &sheet.indicator,
                        colors().value,
                        say!("Table de caractères · {}" => "Character table · {}", sheet.name),
                    )
                    .clicked()
                {
                    *action = Some(CharacterSets);
                }
            }
            ui.separator();
            let address = t.base.display(t.cursor.pos);
            let offset = field(
                ui,
                format!("0x{address:08X}"),
                colors().text,
                say!(
                    "Aller à… · {}\nOffset du fichier 0x{:X} · clic droit pour copier" => "Go to… · {}\nFile offset 0x{:X} · right-click to copy",
                    self.keys.label(Jump),
                    t.cursor.pos
                ),
            );
            if offset.clicked() {
                *action = Some(Jump);
            }
            offset.context_menu(|ui| {
                for (name, value) in [(tr("l’adresse"), address), (tr("l’offset"), t.cursor.pos)] {
                    if ui.button(say!("Copier {name}  0x{value:X}" => "Copy {name}  0x{value:X}")).clicked() {
                        self.copy(ui, format!("0x{value:X}"));
                        ui.close();
                    }
                }
            });
            let base = field(
                ui,
                format!("Base 0x{:X}", t.base.0),
                colors().muted,
                self.keys.hint(SetBase),
            );
            if base.clicked() {
                *action = Some(SetBase);
            }
            if t.base.0 != 0 {
                base.context_menu(|ui| {
                    if ui.button(tr("Rétablir les offsets du fichier")).clicked() {
                        t.base = Default::default();
                        ui.close();
                    }
                });
            }
            if t.cursor.pos < len
                && let Ok(v) = t.doc.snapshot().slice(t.cursor.pos..t.cursor.pos + 1)
            {
                let value = v[0];
                if field(
                    ui,
                    format!("0x{value:02X}"),
                    colors().value,
                    say!("{value} · {value:08b}\nCopier cet octet en hexadécimal" => "{value} · {value:08b}\nCopy this byte as hexadecimal"),
                )
                .clicked()
                {
                    self.copy(ui, format!("{value:02X}"));
                }
            }
            if let Some(r) = t.cursor.selection(len) {
                ui.separator();
                let n = r.end - r.start;
                self.count(
                    ui,
                    say!(
                        "0x{:X} → 0x{:X} inclus · {n} o" => "0x{:X} → 0x{:X} inclusive · {n} B",
                        t.base.display(r.start),
                        t.base.display(r.end - 1)
                    ),
                    n,
                    colors().accent,
                );
            }
            ui.separator();
            if let Some(map) = &t.mapping {
                self.count(
                    ui,
                    say!(
                        "Espace 0x{:X} – 0x{:X} · {} o" => "Gap 0x{:X} – 0x{:X} · {} B",
                        t.base.0,
                        t.base.display(len - 1),
                        map.byte_count
                    ),
                    map.byte_count,
                    colors().text,
                );
            } else {
                self.count(ui, format!("{len} {}", tr("o")), len, colors().text);
            }
            ui.separator();
            if field(
                ui,
                if t.big { "BE" } else { "LE" },
                colors().muted,
                tr("Inverser l’ordre des octets pour l’interprétation des données"),
            )
            .clicked()
            {
                t.big = !t.big;
            }
            self.clipboard.status(ui, self.message);
            if !t.doc.is_empty() && t.language.is_none() {
                t.detection.status(ui);
            }
            for (i, pin) in t.doc.pins().into_iter().enumerate() {
                if let Some(at) = pin
                    && field(
                        ui,
                        format!(
                            "{} 0x{:X}",
                            if i == 0 { "A" } else { "B" },
                            t.base.display(at)
                        ),
                        if i == 0 {
                            colors().value
                        } else {
                            colors().warning
                        },
                        tr("Aller au repère"),
                    )
                    .clicked()
                {
                    t.cursor.go(at, false, len);
                    t.reason = Some("Repère");
                }
            }
            if t.doc.dirty()
                && ui
                    .add(
                        Button::new(RichText::new(tr("Modifié")).color(colors().warning))
                            .frame(false),
                    )
                    .on_hover_text(self.keys.hint(History))
                    .clicked()
            {
                *action = Some(History);
            }
            if t.protection_status(
                ui,
                self.journal_available
                    .then(|| self.files.options().recovery),
            ) {
                self.files.edit_recovery();
            }
            ui.separator();
            self.tasks.status(ui);
        });
    }
}
