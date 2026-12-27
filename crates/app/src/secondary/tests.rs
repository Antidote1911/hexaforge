use super::*;

fn frame(ctx: &Context, events: Vec<Event>, mut paint: impl FnMut(&Context)) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(940., 620.))),
        events,
        ..Default::default()
    };
    ctx.run_ui(input, |ui| paint(ui.ctx()))
        .textures_delta
        .clear();
}

fn desktop(close: bool) -> Context {
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    Context::set_immediate_viewport_renderer(move |ctx, viewport| {
        let id = viewport.ids.this;
        let mut input = RawInput {
            viewport_id: id,
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                viewport.builder.inner_size.unwrap(),
            )),
            ..Default::default()
        };
        let info = input.viewports.entry(id).or_default();
        info.parent = Some(viewport.ids.parent);
        if close {
            info.events.push(ViewportEvent::Close);
        }
        ctx.run_ui(input, viewport.viewport_ui_cb)
            .textures_delta
            .clear();
    });
    ctx
}

fn pointer(pos: Pos2, pressed: bool) -> Vec<Event> {
    vec![
        Event::PointerMoved(pos),
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    ]
}

#[test]
fn automatic_size_leaves_room_for_the_compositor_on_small_outputs() {
    let ctx = desktop(false);
    let id = Id::unique("oversized-tool");
    let mut input = RawInput::default();
    input
        .viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .monitor_size = Some(vec2(960., 627.));
    ctx.run_ui(input, |ui| {
        let ctx = ui.ctx();
        if matches!(surface(ctx, id), Surface::New) {
            measured(
                ctx,
                id,
                Rect::from_min_size(Pos2::ZERO, vec2(810., 980.)),
                ui.layer_id(),
            );
        }
        let Surface::Desktop(placement) = surface(ctx, id) else {
            panic!("desktop placement expected")
        };
        assert_eq!(placement.size, vec2(810., 543.));
    })
    .textures_delta
    .clear();
}

#[test]
fn dragging_only_the_title_outside_moves_the_tool_and_keeps_its_embedded_geometry_separate() {
    let ctx = desktop(false);
    let id = Id::unique("floating");
    let draw = |events| {
        let mut rect = None;
        let mut child = false;
        frame(&ctx, events, |ctx| {
            rect = tool(
                ctx,
                id,
                "Journal",
                &mut true,
                true,
                |w| w.default_pos(pos2(80., 92.)).default_size(vec2(440., 270.)),
                |ui| {
                    child = ui.ctx().viewport_id() != ViewportId::ROOT;
                    ui.label("Une entrée");
                },
            );
        });
        (rect, child)
    };
    draw(vec![]);
    let rect = draw(vec![]).0.unwrap();
    let outside = pos2(1100., 189.);
    draw(pointer(rect.center(), true));
    draw(pointer(outside, false));
    assert!(!draw(vec![]).1);
    let title = rect.center_top() + vec2(0., 15.);
    draw(pointer(title, true));
    draw(vec![Event::PointerMoved(outside)]);
    draw(pointer(outside, false));
    assert_eq!(draw(vec![]), (None, true));
}

#[test]
fn close_is_local_to_the_tool_and_disabled_content_stays_disabled() {
    let ctx = desktop(true);
    let id = Id::unique("disabled");
    let mut open = true;
    frame(&ctx, vec![], |ctx| {
        detach(ctx, id.with("secondary"), ctx.content_rect())
    });
    frame(&ctx, vec![], |ctx| {
        tool(
            ctx,
            id,
            "Sortie",
            &mut open,
            false,
            |w| w,
            |ui| {
                assert!(!ui.is_enabled());
                assert_ne!(ui.ctx().viewport_id(), ViewportId::ROOT);
            },
        );
    });
    assert!(!open);
    assert!(!is_detached(&ctx, id));
}

#[test]
fn detached_modal_reports_cancel_and_uses_the_same_draft() {
    let ctx = desktop(true);
    let id = Id::unique("edit");
    let mut draft = String::from("valeur");
    frame(&ctx, vec![], |ctx| {
        detach(ctx, id.with(("secondary", "Modifier")), ctx.content_rect())
    });
    frame(&ctx, vec![], |ctx| {
        let response = modal(ctx, id, "Modifier", |ui| {
            assert_ne!(ui.ctx().viewport_id(), ViewportId::ROOT);
            ui.text_edit_singleline(&mut draft);
            draft.clone()
        });
        assert!(response.should_close());
        assert_eq!(response.inner, "valeur");
    });
}

#[test]
fn closing_the_owner_or_losing_native_support_clears_the_detachment() {
    let ctx = desktop(false);
    let key = Id::unique("draft");
    frame(&ctx, vec![], |ctx| detach(ctx, key, ctx.content_rect()));
    frame(&ctx, vec![], |_| {});
    frame(&ctx, vec![], |ctx| {
        assert!(matches!(current(ctx, key), Surface::New));
        detach(ctx, key, ctx.content_rect());
    });
    ctx.set_embed_viewports(true);
    frame(&ctx, vec![], |ctx| {
        assert!(matches!(current(ctx, key), Surface::New))
    });
}

#[test]
fn the_window_menu_can_send_a_docked_panel_to_the_desktop_and_back() {
    let ctx = desktop(false);
    let id = Id::unique("dock-menu");
    let other = Id::unique("second-panel");
    frame(&ctx, vec![], |ctx| {
        set_detached(ctx, id, Some(ctx.content_rect()));
        assert!(is_detached(ctx, id));
        assert!(!is_detached(ctx, other));
        let rect = tool(
            ctx,
            id,
            "Inspecteur",
            &mut true,
            true,
            |w| w,
            |ui| {
                assert_ne!(ui.ctx().viewport_id(), ViewportId::ROOT);
                ui.label("Une valeur");
            },
        );
        assert!(rect.is_none());
    });
    frame(&ctx, vec![], |ctx| {
        set_detached(ctx, id, None);
        assert!(!is_detached(ctx, id));
    });
}

#[test]
fn decoded_selection_opens_on_the_desktop_and_respects_reattachment_until_closed() {
    let ctx = desktop(false);
    let id = Id::unique("decoded-selection");
    let mut decoded = crate::decoded::Decoded::default();
    let mut tab = crate::Tab::default();
    tab.doc
        .replace(0..0, b"abcdef".to_vec(), "Exemple")
        .unwrap();
    tab.cursor.select(1..4);
    decoded.toggle(&tab);
    configure(&ctx, true, false);
    let show = |decoded: &mut crate::decoded::Decoded| {
        frame(&ctx, vec![], |ctx| decoded.show(ctx, &tab, true));
    };
    show(&mut decoded);
    assert!(is_detached(&ctx, id));
    set_detached(&ctx, id, None);
    show(&mut decoded);
    show(&mut decoded);
    assert!(!is_detached(&ctx, id));
    decoded.toggle(&tab);
    show(&mut decoded);
    decoded.toggle(&tab);
    show(&mut decoded);
    assert!(is_detached(&ctx, id));
}

#[test]
fn automatic_dialog_preserves_initial_keyboard_focus_and_draft() {
    let ctx = desktop(false);
    configure(&ctx, false, true);
    let mut draft = String::from("ici");
    let mut first = true;
    let mut focused = false;
    for _ in 0..2 {
        frame(&ctx, vec![], |ctx| {
            let response = modal(ctx, Id::unique("initial-focus"), "Palette", |ui| {
                let input = ui.text_edit_singleline(&mut draft);
                if std::mem::take(&mut first) {
                    input.request_focus();
                }
                if ui.ctx().viewport_id() != ViewportId::ROOT {
                    focused = ui.memory(|m| m.has_focus(input.id));
                }
            });
            assert!(!response.should_close());
        });
    }
    assert!(focused);
    assert_eq!(draft, "ici");
}

#[test]
fn tools_can_open_embedded_even_if_dialogs_are_native() {
    let ctx = desktop(false);
    configure(&ctx, false, true);
    frame(&ctx, vec![], |ctx| {
        tool(
            ctx,
            Id::unique("tool"),
            "Outil",
            &mut true,
            true,
            |w| w,
            |ui| {
                assert_eq!(ui.ctx().viewport_id(), ViewportId::ROOT);
                ui.label("Une entrée");
            },
        );
        assert!(!is_detached(ctx, Id::unique("tool")));
    });
}

#[test]
fn the_calculator_reserves_room_for_results_before_any_typing() {
    let ctx = desktop(false);
    let mut palette = crate::palette::Palette::default();
    let mut desk = crate::palette::Calculator::default();
    desk.toggle();
    let tab = crate::Tab::default();
    configure(&ctx, true, false);
    frame(&ctx, vec![], |ctx| palette.desk(&mut desk, ctx, &tab, true));
    let Surface::Desktop(placement) = surface(&ctx, Id::unique("calculator").with("secondary"))
    else {
        panic!("native calculator expected");
    };
    assert!(placement.size.y >= 470.);
    assert!(placement.size.x >= 684.);
}
