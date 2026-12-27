use super::*;

fn button(
    ui: &mut Ui,
    tab: &Tab,
    keys: &Keys,
    action: &mut Option<Action>,
    a: Action,
    label: &str,
    hint: &str,
) {
    let tip = format!("{}\n{}", keys.hint(a), hint);
    if ui
        .add_enabled(toolbar::available(a, tab), Button::new(label))
        .on_hover_text(&tip)
        .on_disabled_hover_text(tip)
        .clicked()
    {
        *action = Some(a);
    }
}

impl Guide {
    pub fn mode(&mut self, ui: &mut Ui) {
        ui.checkbox(&mut self.progress.simple, tr("Mode simplifié"))
            .on_hover_text(tr("Afficher les commandes essentielles avec leur nom. Les menus et vos réglages restent accessibles."));
    }
    pub fn toolbar(&mut self, ui: &mut Ui, tab: &Tab, keys: &Keys, action: &mut Option<Action>) {
        use Action::*;
        Panel::top("simple-toolbar")
            .frame(strip(colors().panel))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let mut tool = |a, label: &'static str, hint| {
                        button(
                            ui,
                            tab,
                            keys,
                            action,
                            a,
                            crate::interface::command(label),
                            hint,
                        )
                    };
                    tool(
                        New,
                        "Nouveau",
                        tr("Créez un document vide dans un nouvel onglet."),
                    );
                    tool(
                        Open,
                        "Ouvrir",
                        tr("Ouvrez un fichier sans modifier les autres onglets."),
                    );
                    tool(Save, "Enregistrer", tr("Enregistrez le document actif."));
                    tool(
                        Undo,
                        "Annuler",
                        tr("Annulez la dernière modification du document actif."),
                    );
                    tool(
                        Redo,
                        "Rétablir",
                        tr("Rétablissez la dernière modification annulée."),
                    );
                    tool(Find, "Rechercher", tr("Recherchez des octets ou du texte dans le document actif."));
                    tool(
                        TextView,
                        if tab.text.visible {
                            "Vue hexadécimale"
                        } else {
                            "Vue texte"
                        },
                        tr("Lisez les mêmes octets comme du texte. Le codage se règle dans la barre d’état."),
                    );
                    tool(DecodeSelection, "Sélection décodée", tr("Lisez la sélection dans un autre encodage, sans convertir le fichier."));
                    tool(
                        Palette,
                        "Palette de commandes",
                        tr("Retrouvez une commande par son nom."),
                    );
                    if ui
                        .link(tr("Barre complète"))
                        .on_hover_text(tr("Retrouver votre barre d’outils personnalisée."))
                        .clicked()
                    {
                        self.progress.simple = false;
                    }
                });
            });
    }
}

/// Free room around the lit part, and between it and the card.
const GAP: f32 = 12.;
/// Room for the arrow between the card and the lit part.
const ARROW: f32 = 48.;
const WIDTH: f32 = 380.;

/// Beside the lit part when there is room, otherwise inside it.
fn place(screen: Rect, spot: Option<Rect>, size: Vec2) -> Pos2 {
    let Some(r) = spot else {
        return screen.center() - size / 2.;
    };
    let fits = |min: Pos2| {
        screen
            .shrink(4.)
            .contains_rect(Rect::from_min_size(min, size))
    };
    let x = (r.center().x - size.x / 2.)
        .min(screen.right() - size.x - GAP)
        .max(screen.left() + GAP);
    let y = (r.top() + GAP)
        .min(screen.bottom() - size.y - GAP)
        .max(screen.top() + GAP);
    [
        pos2(x, r.bottom() + ARROW),
        pos2(r.right() + ARROW, y),
        pos2(r.left() - ARROW - size.x, y),
        pos2(x, r.top() - ARROW - size.y),
    ]
    .into_iter()
    .find(|&p| fits(p))
    .unwrap_or(pos2(
        // The left side of a grid, a text or a tool holds its content.
        (r.right() - size.x - GAP * 2.).max(screen.left() + GAP),
        (r.bottom() - size.y - GAP * 2.).max(screen.top() + GAP),
    ))
}

/// Ends of the arrow, from the card to the closest edge of the lit part.
/// None if the card had to be placed over it.
fn aim(card: Rect, spot: Rect) -> Option<[Pos2; 2]> {
    // Aim at the middle of the part, without leaving the side of the card.
    let x = spot.center().x.clamp(card.left() + 22., card.right() - 22.);
    let y = spot.center().y.clamp(card.top() + 22., card.bottom() - 22.);
    let tip_x = x.clamp(spot.left(), spot.right());
    let tip_y = y.clamp(spot.top(), spot.bottom());
    Some(if spot.bottom() < card.top() {
        [pos2(x, card.top()), pos2(tip_x, spot.bottom() + 4.)]
    } else if spot.top() > card.bottom() {
        [pos2(x, card.bottom()), pos2(tip_x, spot.top() - 4.)]
    } else if spot.right() < card.left() {
        [pos2(card.left(), y), pos2(spot.right() + 4., tip_y)]
    } else if spot.left() > card.right() {
        [pos2(card.right(), y), pos2(spot.left() - 4., tip_y)]
    } else {
        return None;
    })
}

fn arrow(ctx: &Context, card: Rect, spot: Rect) {
    let Some([from, tip]) = aim(card, spot) else {
        return;
    };
    let p = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("tour-light")));
    let color = colors().accent;
    let way = (tip - from).normalized();
    let base = tip - way * 15.;
    p.line_segment([from, base], Stroke::new(4., color));
    p.add(Shape::convex_polygon(
        vec![tip, base + way.rot90() * 9., base - way.rot90() * 9.],
        color,
        Stroke::NONE,
    ));
}

/// Dim everything except the lit part. Clicks still reach the window below.
fn light(ctx: &Context, spot: Option<Rect>) {
    let screen = ctx.content_rect();
    let p = ctx.layer_painter(LayerId::new(Order::Middle, Id::unique("tour-light")));
    let shade = Color32::from_black_alpha(if spot.is_some() { 125 } else { 150 });
    let Some(r) = spot else {
        p.rect_filled(screen, 0., shade);
        return;
    };
    for part in [
        Rect::from_min_max(screen.min, pos2(screen.right(), r.top())),
        Rect::from_min_max(pos2(screen.left(), r.bottom()), screen.max),
        Rect::from_min_max(pos2(screen.left(), r.top()), r.left_bottom()),
        Rect::from_min_max(r.right_top(), pos2(screen.right(), r.bottom())),
    ] {
        if part.is_positive() {
            p.rect_filled(part, 0., shade);
        }
    }
    p.rect_stroke(r, 5., Stroke::new(2., colors().accent), StrokeKind::Inside);
}

pub(super) fn name(action: Action) -> &'static str {
    toolbar::commands()
        .find(|(.., a)| *a == action)
        .map_or("", |(_, name, ..)| name)
}

/// Every step, grouped by chapter.
fn contents(ui: &mut Ui, index: usize) -> Option<usize> {
    let mut chosen = None;
    let high = (ui.ctx().content_rect().height() - 90.).clamp(120., 460.);
    ui.set_min_width(290.);
    ScrollArea::vertical().max_height(high).show(ui, |ui| {
        let mut chapter = "";
        for (i, step) in STEPS.iter().enumerate() {
            if step.chapter != chapter {
                chapter = step.chapter;
                ui.add_space(4.);
                ui.label(small(tr(chapter)));
            }
            let row = ui.selectable_label(i == index, tr(step.title));
            if row.clicked() {
                chosen = Some(i);
            }
        }
    });
    chosen
}

pub(super) fn card(ctx: &Context, index: usize, keys: &Keys) -> Option<Move> {
    let step = &STEPS[index];
    let spot = step.spot.and_then(|s| spotted(ctx, s));
    #[cfg(test)]
    ctx.data_mut(|d| d.insert_temp(Id::unique("tour-lit"), spot));
    light(ctx, spot);
    let screen = ctx.content_rect();
    let id = Id::unique(("tour-card", index));
    let size = ctx
        .data(|d| d.get_temp::<Vec2>(id))
        .unwrap_or(vec2(WIDTH, 210.));
    let last = index + 1 == STEPS.len();
    let mut next = None;
    let response = Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(place(screen, spot, size))
        .show(ctx, |ui| {
            Frame::popup(ui.style())
                .stroke(Stroke::new(1., colors().accent))
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width((WIDTH - 34.).min(screen.width() - 60.));
                    ui.horizontal(|ui| {
                        ui.label(small(tr(step.chapter)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(small(format!("{} / {}", index + 1, STEPS.len())));
                        });
                    });
                    ui.add_space(3.);
                    ui.label(
                        RichText::new(tr(step.title))
                            .strong()
                            .size(ui_size() + 4.)
                            .color(colors().text),
                    );
                    ui.add_space(5.);
                    ui.label(tr(step.text));
                    if !step.attempt.is_empty() {
                        ui.add_space(5.);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(tr("Essayez")).strong().color(colors().accent));
                            ui.label(tr(step.attempt));
                        });
                    }
                    if !step.keys.is_empty() {
                        ui.add_space(7.);
                        for action in step.keys {
                            let key = keys.label(*action);
                            if !key.is_empty() {
                                ui.horizontal(|ui| {
                                    ui.label(mono(key, colors().accent));
                                    ui.label(crate::interface::command(name(*action)));
                                });
                            }
                        }
                    }
                    ui.add_space(12.);
                    ui.horizontal(|ui| {
                        if !last {
                            ui.menu_button(tr("Sommaire"), |ui| {
                                if let Some(step) = contents(ui, index) {
                                    next = Some(Move::To(step));
                                    ui.close();
                                }
                            });
                        }
                        if !last
                            && ui
                                .link(tr("Quitter la visite"))
                                .on_hover_text(tr("Échap ferme aussi la visite."))
                                .clicked()
                        {
                            next = Some(Move::End);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let main = |text| Button::new(text).fill(colors().selection);
                            if last {
                                if ui.add(main(tr("Ouvrir un fichier…"))).clicked() {
                                    next = Some(Move::Open);
                                }
                                if ui.button(tr("Terminer")).clicked() {
                                    next = Some(Move::End);
                                }
                            } else {
                                let label = if index == 0 { "Commencer" } else { "Suivant" };
                                if ui.add(main(tr(label))).clicked() {
                                    next = Some(Move::To(index + 1));
                                }
                            }
                            if index > 0 && ui.button(tr("Précédent")).clicked() {
                                next = Some(Move::To(index - 1));
                            }
                        });
                    });
                });
        })
        .response;
    if let Some(spot) = spot {
        arrow(ctx, response.rect, spot);
    }
    if (response.rect.size() - size).length() > 0.5 {
        ctx.data_mut(|d| d.insert_temp(id, response.rect.size()));
        ctx.request_repaint();
    }
    next
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_card_stays_on_screen_and_beside_the_lit_part() {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1100., 700.));
        let size = vec2(WIDTH, 230.);
        for (spot, beside) in [
            (Rect::from_min_size(Pos2::ZERO, vec2(1100., 34.)), true),
            (Rect::from_min_size(pos2(800., 90.), vec2(300., 560.)), true),
            (Rect::from_min_size(pos2(0., 90.), vec2(560., 560.)), true),
            (Rect::from_min_size(pos2(110., 66.), vec2(90., 24.)), true),
            (Rect::from_min_size(pos2(0., 90.), vec2(1100., 560.)), false),
        ] {
            let card = Rect::from_min_size(place(screen, Some(spot), size), size);
            assert!(screen.contains_rect(card), "{spot:?} {card:?}");
            assert_eq!(!card.intersects(spot), beside, "{spot:?} {card:?}");
            let arrow = aim(card, spot);
            assert_eq!(arrow.is_some(), beside);
            if let Some([from, tip]) = arrow {
                assert!(spot.distance_to_pos(tip) <= 4.1 && (tip - from).length() > 20.);
            }
        }
    }
}
