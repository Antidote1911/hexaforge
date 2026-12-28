use super::*;
use crate::interface::tr;
use hexaforge_core::statistics::histogram::Kind;

#[derive(Default)]
pub(super) struct Draft {
    settings: Settings,
    block: u64,
    max_blocks: u64,
}

pub(super) fn type_name(kind: Kind) -> &'static str {
    match kind {
        Kind::U8 => "UInt8",
        Kind::I8 => "Int8",
        Kind::U16 => "UInt16",
        Kind::I16 => "Int16",
        Kind::U32 => "UInt32",
        Kind::I32 => "Int32",
        Kind::U64 => "UInt64",
        Kind::I64 => "Int64",
        Kind::F32 => "Float32",
        Kind::F64 => "Float64",
    }
}

impl Draft {
    fn kinds(&mut self, ui: &mut Ui, big: bool) {
        use Kind::*;
        let cfg = &mut self.settings;
        Grid::new("analysis-kinds")
            .num_columns(5)
            .spacing([6., 3.])
            .show(ui, |ui| {
                let kinds: &[(&str, &[Kind])] = &[
                    (tr("Non signé"), &[U8, U16, U32, U64]),
                    (tr("Signé"), &[I8, I16, I32, I64]),
                    (tr("Flottant"), &[F32, F64]),
                ];
                for &(label, group) in kinds {
                    ui.label(label);
                    for _ in group.len()..4 {
                        ui.label("");
                    }
                    for &kind in group {
                        let button =
                            Button::selectable(cfg.kind == kind, (kind.width() * 8).to_string());
                        if ui
                            .add_sized([43., 23.], button)
                            .on_hover_text(type_name(kind))
                            .clicked()
                            && cfg.kind != kind
                        {
                            let order = if cfg.kind.width() == 1 { big } else { cfg.big };
                            *cfg = Settings::new(kind, kind.width() > 1 && order);
                        }
                    }
                    ui.end_row();
                }
            });
        ui.add_enabled_ui(cfg.kind.width() > 1, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr("Ordre"));
                ui.selectable_value(&mut cfg.big, false, "Little endian");
                ui.selectable_value(&mut cfg.big, true, "Big endian");
            });
        });
    }

    fn edit(&mut self, ui: &mut Ui, big: bool) {
        ui.set_width(340.);
        ui.horizontal(|ui| {
            ui.strong(tr("Histogramme"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button(tr("Par octet")).clicked() {
                    self.settings = Settings::default();
                }
            });
        });
        self.kinds(ui, big);
        let cfg = &mut self.settings;
        Grid::new("analysis-settings")
            .num_columns(2)
            .spacing([12., 5.])
            .show(ui, |ui| {
                ui.label(tr("Classes"));
                ui.add(DragValue::new(&mut cfg.bins).range(1..=4096));
                ui.end_row();
                for (label, text) in [("Minimum", &mut cfg.low), ("Maximum", &mut cfg.high)] {
                    ui.label(label);
                    let edit = TextEdit::singleline(text)
                        .desired_width(218.)
                        .char_limit(64)
                        .font(TextStyle::Monospace);
                    ui.add(edit);
                    ui.end_row();
                }
            });
        ui.label(small(tr(
            "Bornes incluses. Alignement au début de chaque région.",
        )));
        ui.separator();
        ui.strong(tr("Entropie par bloc"));
        ui.horizontal(|ui| {
            ui.label(tr("Taille"));
            ui.add(
                DragValue::new(&mut self.block)
                    .range(0..=u64::MAX)
                    .suffix(tr(" o")),
            );
            if ui.button(tr("Auto")).clicked() {
                self.block = 0;
            }
        });
        ui.horizontal(|ui| {
            ui.label("Maximum");
            ui.add(
                DragValue::new(&mut self.max_blocks)
                    .range(1..=262144)
                    .suffix(tr(" blocs")),
            );
        });
        ui.label(small(tr(
            "Taille automatique à zéro, ajustée au maximum de blocs.",
        )));
    }
}

impl Analysis {
    pub(super) fn options(&mut self, ui: &mut Ui, big: bool) -> bool {
        let button = ui
            .button(tr("Réglages…"))
            .on_hover_text(tr("Histogramme et blocs d’entropie"));
        if button.clicked() {
            self.draft = Draft {
                settings: self.settings.clone(),
                block: self.block,
                max_blocks: self.max_blocks,
            };
        }
        let mut apply = false;
        Popup::menu(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(340.);
                let height = (ui.ctx().content_rect().height() - 150.).max(130.);
                ScrollArea::vertical().max_height(height).show(ui, |ui| {
                    self.draft.edit(ui, big);
                });
                let cfg = &self.draft.settings;
                let valid = cfg.validate();
                if let Err(e) = &valid {
                    ui.colored_label(colors().warning, e.to_string());
                }
                ui.separator();
                let button = Button::new(tr("Recalculer sur la même plage"));
                if ui.add_enabled(valid.is_ok(), button).clicked() {
                    if (*cfg == Settings::default()) != (self.settings == Settings::default()) {
                        self.table = Table::default();
                    }
                    self.settings = cfg.clone();
                    self.block = self.draft.block;
                    self.max_blocks = self.draft.max_blocks;
                    apply = true;
                    ui.close();
                }
            });
        apply
    }
}
