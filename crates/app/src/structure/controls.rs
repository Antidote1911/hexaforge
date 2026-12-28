use super::*;
use crate::interface::say;
use crate::interface::tr;
use eframe::egui::{
    ecolor::Hsva,
    widgets::color_picker::{self, Alpha},
};
use hexaforge_models::{Change, Control};
use std::io;

pub(super) fn commit(
    doc: &mut Document,
    revision: u64,
    saving: bool,
    field: &Field,
    change: Change,
) -> io::Result<bool> {
    if doc.revision() != revision {
        return Err(io::Error::other(tr(
            "Résultats périmés, relancez le modèle",
        )));
    }
    if saving || !doc.capabilities().overwrite || field.read_only {
        return Err(io::Error::other(tr("Édition du champ désactivée")));
    }
    let old = doc.snapshot().slice(field.range.clone())?;
    let data = field.encode_change(change, &old)?;
    if data == old {
        return Ok(false);
    }
    doc.replace(field.range.clone(), data, tr("Modifier un champ du modèle"))?;
    Ok(true)
}

fn flags(
    ui: &mut Ui,
    original: u64,
    names: &std::collections::BTreeMap<i128, String>,
    button: &Response,
) -> Option<Change> {
    let id = button.id.with("drapeaux");
    if button.clicked() {
        ui.data_mut(|d| d.insert_temp(id, original));
    }
    let mut change = None;
    Popup::menu(button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(239.);
            let mut value = ui.data_mut(|d| d.get_temp::<u64>(id)).unwrap_or(original);
            ui.label(mono(
                say!("Drapeaux   0x{value:X}" => "Flags   0x{value:X}"),
                colors().value,
            ));
            ui.separator();
            ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                for (&mask, name) in names {
                    let mask = mask as u64;
                    let mut enabled = if mask == 0 {
                        value == 0
                    } else {
                        value & mask == mask
                    };
                    if ui
                        .add_enabled(
                            mask != 0,
                            Checkbox::new(&mut enabled, format!("{name}  ·  0x{mask:X}")),
                        )
                        .changed()
                    {
                        if enabled {
                            value |= mask;
                        } else {
                            value &= !mask;
                        }
                    }
                }
            });
            ui.separator();
            let other = names
                .keys()
                .fold(value, |rest, &mask| rest & !(mask as u64));
            if other != 0 {
                ui.label(small(
                    say!("Bits conservés   0x{other:X}" => "Bits kept   0x{other:X}"),
                ));
            }
            ui.data_mut(|d| d.insert_temp(id, value));
            if apply(ui, value != original) {
                change = Some(Change::Flags(value));
            }
        });
    change
}

fn apply(ui: &mut Ui, changed: bool) -> bool {
    ui.horizontal(|ui| {
        let ok = ui
            .add_enabled(changed, Button::new(tr("Appliquer")))
            .clicked();
        if ui.button(tr("Annuler")).clicked() || ok {
            ui.close();
        }
        ok
    })
    .inner
}

fn picker(ui: &mut Ui, original: [u8; 4], alpha: bool, button: &Response) -> Option<Change> {
    let id = button.id.with("couleur");
    let start = Hsva::from_srgba_unmultiplied(original);
    if button.clicked() {
        ui.data_mut(|d| d.insert_temp(id, start));
    }
    let mut change = None;
    Popup::menu(button)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut hsva = ui.data_mut(|d| d.get_temp::<Hsva>(id)).unwrap_or(start);
            color_picker::color_picker_hsva_2d(
                ui,
                &mut hsva,
                if alpha {
                    Alpha::OnlyBlend
                } else {
                    Alpha::Opaque
                },
            );
            ui.data_mut(|d| d.insert_temp(id, hsva));
            let rgba = hsva.to_srgba_unmultiplied();
            if apply(ui, rgba != original) {
                change = Some(Change::Color(rgba));
            }
        });
    change
}

fn control(ui: &mut Ui, f: &Field, control: &Control) -> Option<Change> {
    match control {
        Control::Check(value) => {
            let mut checked = *value;
            ui.checkbox(&mut checked, if *value { tr("Oui") } else { tr("Non") })
                .changed()
                .then_some(Change::Check(checked))
        }
        Control::Color { rgba, .. } => {
            let [r, g, b, a] = *rgba;
            let response = ui
                .add(
                    Button::new(mono(
                        &f.value,
                        if Color32::from_rgb(r, g, b).intensity() > 0.5 {
                            Color32::BLACK
                        } else {
                            Color32::WHITE
                        },
                    ))
                    .fill(Color32::from_rgb(r, g, b)),
                )
                .on_hover_text(format!("R {r}   V {g}   B {b}   A {a}"));
            picker(ui, *rgba, f.range.end - f.range.start == 4, &response)
        }
        Control::Flags { value, names } => {
            let response = ui
                .add(Button::new(format!("▾  {}", f.value)).truncate())
                .on_hover_text(format!("{}   ·   0x{value:X}", f.value));
            flags(ui, *value, names, &response)
        }
    }
}

pub(super) fn row<'a>(
    ui: &mut Ui,
    f: &'a Field,
    display: &str,
    control_type: &Control,
    state: &mut ResponseState<'a, '_>,
    selected: bool,
    reveal: bool,
) -> Response {
    let id = state.control_id.with(&f.path);
    let mut draw = |ui: &mut Ui| {
        let gap = if f.children.is_empty() || state.view.flat() {
            0.
        } else {
            ui.spacing().indent
        };
        let width = ((ui.available_width() + gap) * 0.43 - gap).max(38.);
        let (rect, name) = ui.allocate_exact_size(vec2(width, 24.), Sense::click());
        let painter = ui.painter_at(rect);
        if name.hovered() || selected {
            painter.rect_filled(
                rect,
                3.,
                if selected {
                    colors().selection
                } else {
                    colors().surface
                },
            );
        }
        painter.text(
            rect.left_center() + vec2(4., 0.),
            Align2::LEFT_CENTER,
            display,
            FontId::proportional(14.),
            if selected {
                colors().accent
            } else {
                colors().text
            },
        );
        let action = ui.add_enabled_ui(state.can_edit && !f.read_only, |ui| {
            ui.push_id(id, |ui| control(ui, f, control_type)).inner
        });
        if let Some(change) = action.inner {
            state.change = Some((f, change));
        }
        name
    };
    if f.children.is_empty() || state.view.flat() {
        ui.horizontal(&mut draw).inner
    } else {
        let mut collapse =
            collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        if let Some(open) = state.expand.or(reveal.then_some(true)) {
            collapse.set_open(open);
        }
        let header = collapse.show_header(ui, draw);
        header.body(|ui| children(ui, f, state)).1.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    use hexaforge_models::language::{Language, Request, evaluate};

    #[test]
    fn one_model_edit_is_undoable_and_rejects_stale_locked_and_saving_documents() {
        let mut doc = Document::from_bytes(vec![0xA5, 1, 2], Access::Resizable);
        let report = evaluate(
            "ubyte bits : 2; ubyte oui : 1;",
            doc.snapshot(),
            Request::new(Language::Template, 0..3),
            &mut |_, _| true,
        )
        .unwrap();
        let field = &report.root.children[1];
        let rev = doc.revision();
        assert!(commit(&mut doc, rev, true, field, Change::Check(false)).is_err());
        doc.set_locked(true);
        assert!(commit(&mut doc, rev, false, field, Change::Check(false)).is_err());
        doc.set_locked(false);
        assert!(!commit(&mut doc, rev, false, field, Change::Check(true)).unwrap());
        assert_eq!(doc.revision(), rev);
        assert!(commit(&mut doc, rev, false, field, Change::Check(false)).unwrap());
        assert_eq!(doc.snapshot().slice(0..3).unwrap(), [0xA1, 1, 2]);
        assert!(commit(&mut doc, rev, false, field, Change::Check(true)).is_err());
        doc.undo().unwrap();
        assert_eq!(doc.snapshot().slice(0..3).unwrap(), [0xA5, 1, 2]);
    }
}
