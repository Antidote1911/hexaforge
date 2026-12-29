use super::view::{Click, tint};
use super::*;
use crate::{Action, theme::*, widgets};
use eframe::egui::*;
use std::borrow::Cow;

fn preview(data: &[u8], limit: usize) -> String {
    if data.is_empty() {
        return "∅".into();
    }
    let mut text = crate::tab::hex_string(&data[..limit.min(data.len())]);
    if data.len() > limit {
        text.push_str(" …");
    }
    text
}
fn status(place: Place) -> (&'static str, Color32) {
    match place.state {
        State::Applied => (tr("Déjà modifié"), colors().accent),
        State::Original if place.weak() => (tr("À vérifier"), colors().warning),
        State::Original => (tr("Conforme à A"), colors().value),
        State::Conflict => (tr("Valeur différente"), readable(255, 136, 149)),
    }
}
fn summary(places: &[Place]) -> (&'static str, Color32) {
    if relocate::ambiguous(places) {
        (tr("Ambigu"), colors().warning)
    } else {
        places
            .first()
            .map_or((tr("Non localisé"), colors().muted), |p| status(*p))
    }
}
pub(super) fn arrows(ui: &mut Ui, enabled: bool, tips: [&str; 2]) -> Option<bool> {
    let mut back = None;
    for (label, tip, value) in [("◀", tips[0], true), ("▶", tips[1], false)] {
        if ui
            .add_enabled(enabled, Button::new(label))
            .on_hover_text(tip)
            .clicked()
        {
            back = Some(value);
        }
    }
    back
}
pub(super) fn line(ui: &mut Ui, selected: bool, text: String, color: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::click());
    let p = ui.painter_at(rect);
    if selected || response.hovered() {
        p.rect_filled(
            rect,
            3.,
            if selected {
                colors().selection
            } else {
                colors().surface
            },
        );
    }
    p.text(
        rect.left_center() + vec2(9., 0.),
        Align2::LEFT_CENTER,
        text,
        FontId::monospace(13.),
        color,
    );
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

impl Relocation {
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        tabs: &mut [Tab],
        active: &mut usize,
        action: &mut Option<Action>,
        message: &mut String,
    ) {
        ui.set_min_height(ui.available_height());
        if !self.header(ui, tabs) {
            self.close();
            return;
        }
        let Some(trio) = self.trio(tabs) else {
            if self.sources.is_some() || self.three.started() {
                self.reset();
            }
            ui.add_space(6.);
            ui.label(match self.mode {
                Mode::Port => tr("Choisissez trois onglets différents. A est l’original, B sa version modifiée et C le fichier à adapter."),
                Mode::Three => tr("Choisissez trois onglets différents à comparer aux mêmes adresses."),
            });
            if ui.button(tr("Essayer avec un exemple")).clicked() {
                *action = Some(Action::RelocationSample);
            }
            return;
        };
        if self.mode == Mode::Three {
            if let Some(result) = self.three.panel(ui, tabs, trio, active) {
                *message = result.unwrap_or_else(|e| e.to_string());
            }
            return;
        }
        self.refresh(tabs, trio);
        if self.search.is_some() || self.pending.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        let Some(refs) = self.refs.clone() else {
            ui.horizontal(|ui| match &self.search {
                Some(search) => widgets::progress(ui, tr("Comparaison de A et B"), &search.job),
                None => {
                    ui.colored_label(colors().muted, &self.notice);
                    if self.paused && ui.button(tr("Relancer")).clicked() {
                        self.pending = Some(Instant::now());
                        self.paused = false;
                    }
                }
            });
            return;
        };
        if refs.changes.is_empty() {
            ui.add_space(6.);
            ui.colored_label(
                colors().value,
                tr("A et B sont identiques. Aucun changement à reporter dans C."),
            );
            return;
        }
        self.navigation(ui, &refs);
        self.details(ui, tabs, trio, &refs);
        if let Err(e) = self.decision(ui, tabs, trio, active, message) {
            *message = e.to_string();
        }
        ui.separator();
        match self.view {
            View::Bytes => match self.bytes_view(ui, tabs, trio, *active) {
                Some(Click::Tab(i)) => *active = i,
                Some(Click::Change(i)) => self.choose_change(i),
                Some(Click::Manual(pos)) => {
                    if let Err(e) = self.set_manual(pos) {
                        *message = e.to_string();
                    }
                }
                None => {}
            },
            View::Changes => self.change_list(ui, tabs[trio[0]].base, tabs[trio[2]].base, &refs),
            View::Places => self.place_list(ui, tabs[trio[2]].base),
        }
        if self.follow {
            ui.ctx().request_repaint();
        }
    }

    /// Renvoie `false` pour fermer le panneau.
    fn header(&mut self, ui: &mut Ui, tabs: &[Tab]) -> bool {
        let indices = self.indices(tabs);
        let before = (self.sides, self.radius);
        let mut open = true;
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Mode::Port, tr("Report vers C")),
                (Mode::Three, tr("Comparaison à trois")),
            ] {
                ui.selectable_value(&mut self.mode, mode, label);
            }
            ui.separator();
            let roles = [tr("Original"), tr("Modifié"), tr("Cible")];
            for (slot, role) in roles.into_iter().enumerate() {
                let name = match self.mode {
                    Mode::Port => format!("{} · {role}", LETTERS[slot]),
                    Mode::Three => LETTERS[slot].to_owned(),
                };
                ui.label(RichText::new(name).color(tint(slot)).strong());
                let title = indices[slot].map_or_else(|| "—".into(), |i| tabs[i].title());
                ComboBox::from_id_salt(("relocation-side", slot))
                    .width(140.)
                    .truncate()
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        for (i, t) in tabs.iter().enumerate() {
                            ui.selectable_value(
                                &mut self.sides[slot],
                                Some(t.id),
                                format!("{}   ·   {}", i + 1, t.title()),
                            );
                        }
                    });
            }
            if ui
                .button("A ⇄ B")
                .on_hover_text(tr("Permuter les deux références"))
                .clicked()
            {
                self.sides.swap(0, 1);
            }
            ui.separator();
            match self.mode {
                Mode::Port => {
                    ui.label(small(tr("Contexte ±")));
                    ui.add(
                        DragValue::new(&mut self.radius)
                            .range(4..=128)
                            .suffix(tr(" octets")),
                    )
                    .on_hover_text(tr("Nombre d’octets voisins examinés de chaque côté"));
                }
                Mode::Three => self.three.settings(ui),
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                open = !ui
                    .button("×")
                    .on_hover_text(tr("Fermer le panneau"))
                    .clicked();
            });
        });
        if self.sides != before.0 {
            self.reset();
        } else if self.radius != before.1 && self.sources.is_some() {
            // Laisser le réglage glisser avant de relancer la recherche.
            self.forget_places();
            self.places = vec![None; self.changes().len()];
            self.paused = false;
            self.pending = Some(Instant::now() + DELAY);
        }
        open
    }

    fn navigation(&mut self, ui: &mut Ui, refs: &References) {
        ui.horizontal_wrapped(|ui| {
            let n = refs.changes.len();
            ui.label(tr("Changement"));
            ui.label(mono(
                format!(
                    "{} / {n}{}",
                    self.index + 1,
                    if refs.truncated { "+" } else { "" }
                ),
                colors().text,
            ))
            .on_hover_text(if refs.truncated {
                say!("Liste limitée aux {n} premiers changements" => "List limited to the first {n} changes")
            } else {
                say!("{n} changements de A vers B" => "{n} changes from A to B")
            });
            if let Some(back) = arrows(
                ui,
                n > 1,
                [tr("Changement précédent"), tr("Changement suivant")],
            ) {
                self.next_change(back);
            }
            ui.separator();
            for (view, label) in [
                (View::Bytes, tr("Octets")),
                (View::Changes, tr("Changements")),
                (View::Places, tr("Positions dans C")),
            ] {
                if ui.selectable_value(&mut self.view, view, label).changed() {
                    self.scroll = true;
                }
            }
            if self.search.is_some() || self.pending.is_some() {
                ui.separator();
                ui.spinner();
                ui.label(small(format!(
                    "{} {} / {n}",
                    tr("Analyse de C"),
                    self.located
                )));
                if ui.button(tr("Arrêter")).clicked() {
                    self.stop();
                }
            } else {
                if self.paused && ui.button(tr("Relancer")).clicked() {
                    self.paused = false;
                    self.pending = Some(Instant::now());
                }
                ui.label(small(self.notice.as_str()));
            }
        });
    }

    fn details(&self, ui: &mut Ui, tabs: &[Tab], trio: [usize; 3], refs: &References) {
        let Some(change) = self.change() else {
            return;
        };
        let spans = self.spans();
        let names = [tr("Avant"), tr("Après"), tr("Actuel")];
        ui.columns(3, |cols| {
            for (slot, ui) in cols.iter_mut().enumerate() {
                let limit = ((ui.available_width() - 20.) / 25.).clamp(2., 24.) as usize;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{}   {}", LETTERS[slot], names[slot]))
                            .color(tint(slot)),
                    );
                    if let Some(span) = &spans[slot] {
                        ui.label(small(format!(
                            "0x{:X}   ·   {}{}",
                            tabs[trio[slot]].base.display(span.start),
                            span.end - span.start,
                            tr(" octets")
                        )));
                    }
                });
                let bytes = match (slot, &spans[slot]) {
                    (0, _) => Cow::Borrowed(refs.before(change)),
                    (1, _) => Cow::Borrowed(refs.after(change)),
                    (_, Some(span)) => {
                        let end = span.end.min(span.start + 129);
                        let bytes = tabs[trio[2]].doc.snapshot().slice(span.start..end);
                        Cow::Owned(bytes.unwrap_or_default())
                    }
                    _ => {
                        ui.label(mono("—", colors().muted));
                        continue;
                    }
                };
                let label =
                    ui.add(Label::new(mono(preview(&bytes, limit), colors().text)).truncate());
                if bytes.len() > limit {
                    label.on_hover_text(mono(preview(&bytes, 128), colors().text));
                }
            }
        });
    }

    fn decision(
        &mut self,
        ui: &mut Ui,
        tabs: &mut [Tab],
        trio: [usize; 3],
        active: &mut usize,
        message: &mut String,
    ) -> io::Result<()> {
        let mut apply = false;
        let mut manual = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Position"));
            let n = self.hits().len();
            let place = self.place();
            if self.manual.is_some() {
                ui.label(mono(tr("manuelle"), colors().warning));
            } else if place.is_some() {
                ui.label(mono(format!("{} / {n}", self.choice + 1), colors().text));
            }
            if let Some(back) = arrows(
                ui,
                n > 1 || (n > 0 && self.manual.is_some()),
                [tr("Position précédente"), tr("Position suivante")],
            ) {
                self.next_place(back);
            }
            if ui
                .add_enabled(self.target.is_some(), Button::new(tr("Au curseur de C")))
                .on_hover_text(tr(
                    "Essayer l’adresse du curseur dans l’onglet C. Vous pouvez aussi cliquer dans le volet C.",
                ))
                .clicked()
            {
                let tab = &tabs[trio[2]];
                manual = Some(
                    tab.cursor
                        .selection(tab.doc.len())
                        .map_or(tab.cursor.pos, |r| r.start),
                );
            }
            ui.separator();
            let Some(place) = place else {
                let waiting = self.places.get(self.index).is_none_or(Option::is_none);
                ui.colored_label(
                    colors().muted,
                    if !waiting {
                        tr("Aucun emplacement convaincant. Changez le contexte ou choisissez une adresse dans C.")
                    } else if self.paused {
                        tr("Position inconnue")
                    } else {
                        tr("Recherche des emplacements dans C…")
                    },
                );
                return;
            };
            let (label, color) = if self.manual.is_some() {
                status(place)
            } else if place.state != State::Applied && relocate::ambiguous(self.hits()) {
                (tr("Ambigu"), colors().warning)
            } else {
                status(place)
            };
            ui.colored_label(color, label);
            ui.label(small(say!(
                "Score {} %   ·   contexte {}/{}" => "Score {}%   ·   context {}/{}",
                place.score,
                place.matching,
                place.context
            )))
            .on_hover_text(tr(
                "Le score mesure la ressemblance des octets. Il ne garantit pas que la modification aura le même effet.",
            ));
            ui.separator();
            let check = self.check(tabs, trio);
            if self.confirm && check.is_ok() {
                if let Some(doubt) = self.doubt() {
                    ui.colored_label(colors().warning, doubt);
                }
                apply = ui.button(tr("Appliquer quand même")).clicked();
                if ui.button(tr("Annuler")).clicked() {
                    self.confirm = false;
                }
                return;
            }
            let button = Button::new(RichText::new(tr("Appliquer à C")).color(colors().text))
                .fill(colors().selection);
            let response = ui.add_enabled(check.is_ok(), button);
            if let Err(e) = check {
                response.on_disabled_hover_text(e.to_string());
            } else if response
                .on_hover_text(tr("Remplacer les octets de C en une opération annulable"))
                .clicked()
            {
                self.confirm = self.doubt().is_some();
                apply = !self.confirm;
            }
        });
        if let Some(pos) = manual {
            self.set_manual(pos)?;
        }
        if apply {
            self.confirm = false;
            let pos = self.apply(tabs, trio)?;
            *active = trio[2];
            *message = say!(
                "Changement reporté dans C à 0x{:X}" => "Change applied to C at 0x{:X}",
                tabs[trio[2]].base.display(pos)
            );
            ui.ctx().request_repaint();
        }
        Ok(())
    }

    fn list(
        &mut self,
        ui: &mut Ui,
        count: usize,
        current: usize,
        mut text: impl FnMut(&Self, usize) -> (String, Color32),
    ) -> Option<usize> {
        let mut scroll = ScrollArea::vertical()
            .id_salt(("relocation-rows", self.view == View::Changes))
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll) {
            scroll = scroll.vertical_scroll_offset(
                current.saturating_sub(1) as f32 * (24. + ui.spacing().item_spacing.y),
            );
        }
        let mut clicked = None;
        scroll.show_rows(ui, 24., count, |ui, range| {
            for i in range {
                let (label, color) = text(self, i);
                if line(ui, i == current, label, color) {
                    clicked = Some(i);
                }
            }
        });
        clicked
    }
    fn change_list(
        &mut self,
        ui: &mut Ui,
        base_a: crate::addressing::Base,
        base_c: crate::addressing::Base,
        refs: &References,
    ) {
        let clicked = self.list(ui, refs.changes.len(), self.index, |this, i| {
            let change = &refs.changes[i];
            let (target, color) = match &this.places[i] {
                None => (tr("En attente").to_owned(), colors().muted),
                Some(places) => {
                    let (label, color) = summary(places);
                    let text = places.first().map_or_else(
                        || label.to_owned(),
                        |p| {
                            format!(
                                "0x{:08X}   {:>3} %   {label}",
                                base_c.display(p.pos),
                                p.score
                            )
                        },
                    );
                    (text, color)
                }
            };
            (
                format!(
                    "A 0x{:08X}   {:<13} → {:<13}   C {target}",
                    base_a.display(change.before.start),
                    preview(refs.before(change), 4),
                    preview(refs.after(change), 4),
                ),
                color,
            )
        });
        if let Some(i) = clicked {
            self.choose_change(i);
            self.scroll = false;
        }
    }
    fn place_list(&mut self, ui: &mut Ui, base: crate::addressing::Base) {
        let current = if self.manual.is_some() {
            usize::MAX
        } else {
            self.choice
        };
        self.scroll &= current != usize::MAX;
        let clicked = self.list(ui, self.hits().len(), current, |this, i| {
            let p = this.hits()[i];
            let (label, color) = status(p);
            (
                format!(
                    "C 0x{:08X}   {:>3} %   {:>3}/{:<3}   {label}",
                    base.display(p.pos),
                    p.score,
                    p.matching,
                    p.context
                ),
                color,
            )
        });
        if let Some(i) = clicked {
            self.choose_place(i);
            self.scroll = false;
        }
    }
}
