use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job, range_edit, theme::*};
use eframe::egui::*;
use hexaforge_core::scratch::Cache;
use hexaforge_editor::operations::{
    Kind,
    Op::{self, *},
    Plan, Settings,
};
use std::{io, ops::Range};

const OPS: &[(Op, &str)] = &[
    (Assign, "Affecter"),
    (Add, "Additionner"),
    (Subtract, "Soustraire"),
    (Multiply, "Multiplier"),
    (Divide, "Diviser"),
    (Negate, "Changer le signe"),
    (Remainder, "Reste de la division"),
    (Minimum, "Imposer un minimum"),
    (Maximum, "Imposer un maximum"),
    (Swap, "Inverser les octets"),
    (And, "ET"),
    (Or, "OU"),
    (Xor, "XOR"),
    (Not, "Complément"),
    (Left, "Décaler à gauche"),
    (Right, "Décaler à droite"),
    (RotateLeft, "Rotation à gauche"),
    (RotateRight, "Rotation à droite"),
    (BlockLeft, "Bloc · Décaler à gauche"),
    (BlockRight, "Bloc · Décaler à droite"),
    (BlockRotateLeft, "Bloc · Rotation à gauche"),
    (BlockRotateRight, "Bloc · Rotation à droite"),
];

pub struct Form {
    selected: bool,
    range: Option<Range<u64>>,
    values: Settings,
    cache: Cache,
    budget: range_edit::Settings,
}
impl Form {
    pub fn new(t: &Tab, cache: Cache, budget: range_edit::Settings) -> Self {
        let range = t.cursor.selection(t.doc.len());
        Self {
            selected: range.is_some(),
            range,
            values: Settings {
                big: t.big,
                ..Default::default()
            },
            cache,
            budget,
        }
    }
    fn scope(&self, t: &Tab) -> Range<u64> {
        if self.selected
            && let Some(r) = &self.range
        {
            return r.clone();
        }
        0..t.doc.len()
    }
    fn plan(&self, t: &Tab) -> io::Result<(Range<u64>, Plan)> {
        if t.save.is_some() {
            return Err(io::Error::other(tr("Opération en cours")));
        }
        let r = self.scope(t);
        let len = r.end - r.start;
        t.doc.capabilities().check_edit(len, len)?;
        let plan = self.values.plan(r.clone())?;
        Ok((r, plan))
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        let (r, plan) = self.plan(t)?;
        let cache = self.cache.clone();
        let budget = self.budget.clone();
        budget.validate()?;
        let source = t.doc.snapshot().clone();
        let bytes = r.end - r.start;
        t.save = Some(Job::blocking(
            tr("Opération sur les octets"),
            move |progress| {
                let block =
                    cache.generate(bytes, budget.limit(), budget.directory.as_deref(), |out| {
                        plan.write(&source, out, progress)
                    })?;
                Ok(Completion::Edit {
                    edit: range_edit::Edit::overwrite(r, "Opération numérique"),
                    block,
                })
            },
        ));
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui, t: &Tab) -> bool {
        ui.set_width((ui.ctx().content_rect().width() - 70.).clamp(480., 752.));
        ui.heading(tr("Opérations numériques"));
        ui.horizontal_wrapped(|ui| {
            ui.label(small(tr("Appliquer à")));
            ui.add_enabled_ui(self.range.is_some(), |ui| {
                ui.selectable_value(&mut self.selected, true, tr("Sélection"));
            });
            ui.selectable_value(&mut self.selected, false, tr("Document entier"));
            let r = self.scope(t);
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
        let s = &mut self.values;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Opération"));
            let label = OPS.iter().find(|(op, _)| *op == s.op).unwrap().1;
            ComboBox::from_id_salt("op")
                .width(208.)
                .selected_text(tr(label))
                .show_ui(ui, |ui| {
                    for &(op, title) in OPS {
                        if matches!(op, Swap | Left | BlockLeft) {
                            ui.separator();
                        }
                        ui.selectable_value(&mut s.op, op, tr(title));
                    }
                });
            if !s.op.block() {
                ui.separator();
                ui.label(small("Type"));
                let can_float = s.op.arithmetic() || s.op == Swap;
                if !can_float && s.kind == Kind::Float {
                    s.kind = Kind::Unsigned;
                }
                ui.selectable_value(&mut s.kind, Kind::Unsigned, tr("Non signé"));
                ui.selectable_value(&mut s.kind, Kind::Signed, tr("Signé"));
                ui.add_enabled_ui(can_float, |ui| {
                    ui.selectable_value(&mut s.kind, Kind::Float, tr("Flottant"));
                });
            }
        });
        if s.op.block() {
            ui.label(small(tr(
                "Un seul bloc, bit de poids fort en premier. Les décalages introduisent des zéros.",
            )));
        } else {
            ui.horizontal_wrapped(|ui| {
                if s.kind == Kind::Float && s.width == 1 {
                    s.width = 4;
                }
                ui.label(small(tr("Largeur")));
                for width in [1, 2, 4, 8] {
                    if width != 1 || s.kind != Kind::Float {
                        ui.selectable_value(&mut s.width, width, format!("{} bits", width * 8));
                    }
                }
                ui.separator();
                ui.add_enabled_ui(s.width > 1 && s.op != Swap, |ui| {
                    ui.selectable_value(&mut s.big, false, "Little endian");
                    ui.selectable_value(&mut s.big, true, "Big endian");
                });
            });
        }
        let float = s.kind == Kind::Float && !s.op.block();
        if s.op.takes_operand() {
            ui.horizontal_wrapped(|ui| {
                ui.label(if s.op.shift() {
                    tr("Nombre de bits")
                } else {
                    tr("Opérande")
                });
                ui.add(
                    TextEdit::singleline(&mut s.operand)
                        .char_limit(96)
                        .font(TextStyle::Monospace)
                        .desired_width(168.),
                );
                if !float {
                    for (n, title) in [(16, "Hex"), (10, tr("Déc")), (8, "Oct"), (2, "Bin")] {
                        ui.selectable_value(&mut s.radix, n, title);
                    }
                }
            });
        }
        if !s.op.block() {
            ui.horizontal_wrapped(|ui| {
                if s.op.takes_operand() {
                    ui.label(tr("Incrément"));
                    ui.add(
                        TextEdit::singleline(&mut s.step)
                            .char_limit(96)
                            .font(TextStyle::Monospace)
                            .desired_width(104.),
                    )
                    .on_hover_text(tr(
                        "Ajout à l’opérande après chaque valeur, dans la base choisie",
                    ));
                }
                ui.label(tr("Saut"));
                ui.add(DragValue::new(&mut s.skip).suffix(tr(" octets")))
                    .on_hover_text(tr("Octets à laisser intacts après chaque valeur"));
                if s.width > 1 {
                    ui.checkbox(&mut s.keep_tail, tr("Conserver le groupe incomplet"));
                }
            });
            if !float && s.op != Swap {
                ui.horizontal_wrapped(|ui| {
                    ui.label(small(tr("Dépassement")));
                    ui.selectable_value(&mut s.wrap, false, tr("Refuser"));
                    ui.selectable_value(&mut s.wrap, true, tr("Reboucler"))
                        .on_hover_text(tr("Conserver uniquement les bits de la largeur choisie"));
                    if s.op == Right && s.kind == Kind::Signed {
                        ui.label(small(tr("Le signe est conservé.")));
                    }
                });
            }
        }
        ui.add_space(4.);
        ui.separator();
        let result = self.plan(t).and_then(|(r, p)| {
            let (before, after) = p.preview(t.doc.snapshot())?;
            Ok((r, p, before, after))
        });
        let (r, p, before, after) = match result {
            Ok(v) => v,
            Err(e) => {
                ui.colored_label(colors().warning, e.to_string());
                return false;
            }
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Aperçu").strong().color(colors().accent));
            ui.label(small(say!(
                "{} premiers octets   ·   {} groupe(s)" => "First {} bytes   ·   groups: {}",
                before.len(),
                p.count()
            )));
            if p.tail() > 0 {
                ui.label(small(say!(
                    "{} octet(s) conservé(s) en fin de plage" => "{} B kept at end of range",
                    p.tail()
                )));
            }
        });
        let height = (ui.ctx().content_rect().height() - 350.).clamp(68., 220.);
        ScrollArea::both()
            .auto_shrink([false, true])
            .max_height(height)
            .show(ui, |ui| {
                ui.set_min_width(640.);
                let mut left = text::LayoutJob::default();
                let style = |color| TextFormat {
                    font_id: FontId::monospace(14.),
                    color,
                    ..Default::default()
                };
                left.append(tr("Adresse           "), 0., style(colors().muted));
                left.append(
                    tr("Avant                        "),
                    0.,
                    style(colors().muted),
                );
                left.append(tr("Après"), 0., style(colors().muted));
                ui.label(left);
                for (i, (a, b)) in before.chunks(8).zip(after.chunks(8)).enumerate() {
                    let mut row = text::LayoutJob::default();
                    let addr = t.base.display(r.start + (i * 8) as u64);
                    row.append(&format!("0x{addr:08X}"), 0., style(colors().accent));
                    let pad = 18usize.saturating_sub(format!("0x{addr:08X}").len());
                    row.append(&" ".repeat(pad), 0., style(colors().muted));
                    row.append(
                        &format!("{:<29}", crate::tab::hex_string(a)),
                        0.,
                        style(colors().muted),
                    );
                    for (x, y) in a.iter().zip(b) {
                        row.append(
                            &format!("{y:02X} "),
                            0.,
                            style(if x == y {
                                colors().muted
                            } else {
                                colors().value
                            }),
                        );
                    }
                    ui.label(row);
                }
            });
        ui.label(small(tr(
            "Le calcul complet précède l’édition. Toute erreur laisse le document intact.",
        )));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    use std::time::{Duration, Instant};
    fn complete(t: &mut Tab) -> io::Result<()> {
        let start = Instant::now();
        loop {
            if let Some(result) = Job::poll(&mut t.save) {
                let Completion::Edit { edit, block } = result? else {
                    panic!()
                };
                return edit.commit(t, block);
            }
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
    }
    #[test]
    fn late_error_leaves_history_intact_then_one_undo_restores_selection() -> io::Result<()> {
        let mut bytes = vec![0; 1 << 20];
        bytes[700_000] = 255;
        let mut t = Tab {
            doc: Document::from_bytes(bytes.clone(), Access::Resizable),
            ..Default::default()
        };
        t.cursor.select(1..900_000);
        let mut form = Form::new(&t, Cache::default(), Default::default());
        form.apply(&mut t)?;
        assert!(complete(&mut t).is_err());
        assert_eq!(t.doc.history_index(), 0);
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, bytes);
        form.values.wrap = true;
        form.apply(&mut t)?;
        complete(&mut t)?;
        assert_eq!(t.cursor.selection(t.doc.len()), Some(1..900_000));
        assert_eq!(t.doc.snapshot().slice(699_999..700_002)?, [1, 0, 1]);
        assert_eq!(t.doc.snapshot().slice(899_999..900_001)?, [1, 0]);
        t.history(false);
        assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, bytes);
        Ok(())
    }
}
