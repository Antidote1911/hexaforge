use super::*;
use crate::{Action, App};
use std::io;

#[test]
fn old_preferences_keep_the_original_layout_and_reject_invalid_timing() {
    let defaults: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(defaults, Settings::default());
    assert_eq!(defaults.spacing, [4, 4]);
    assert!(!defaults.auto_hide && !defaults.ime && !defaults.bottom);
    let custom = Settings {
        spacing: [0, 24],
        height: 3,
        insert: Style {
            shape: Shape::Bold,
            animation: Animation::Blink,
            period_ms: 500,
        },
        overwrite: Style {
            shape: Shape::Underline,
            animation: Animation::Fade,
            period_ms: 1500,
        },
        bottom: true,
        auto_hide: true,
        ..defaults
    };
    let restored: Settings = serde_json::from_slice(&serde_json::to_vec(&custom).unwrap()).unwrap();
    assert_eq!(restored, custom);
    assert!(restored.validate().is_ok());
    for bad in [
        r#"{"spacing":[25,2]}"#,
        r#"{"height":5}"#,
        r#"{"delay":0}"#,
        r#"{"insert":{"period_ms":0}}"#,
        r#"{"overwrite":{"period_ms":3001}}"#,
    ] {
        assert!(
            serde_json::from_str::<Settings>(bad)
                .unwrap()
                .validate()
                .is_err()
        );
    }
}

#[test]
fn steady_blink_and_fade_only_schedule_the_needed_frames() {
    let mut style = Style::default();
    assert_eq!(style.phase(2.6), (1., None));
    style.animation = Animation::Blink;
    assert_eq!(style.phase(0.25), (1., Some(Duration::from_millis(250))));
    assert_eq!(style.phase(0.5), (0., Some(Duration::from_millis(500))));
    assert_eq!(style.phase(1.).0, 1.);
    style.animation = Animation::Fade;
    for (time, opacity) in [(0., 1.), (0.25, 0.5), (0.5, 0.), (0.75, 0.5), (1., 1.)] {
        let (actual, next) = style.phase(time);
        assert!((actual - opacity).abs() < 0.001 && next.is_some());
    }
}

#[test]
fn insert_overwrite_and_unfocused_views_draw_distinct_carets() {
    let ctx = Context::default();
    let mut tab = Tab::default();
    let mut blink = Blink::default();
    let mut settings = Settings::default();
    settings.insert.shape = Shape::Underline;
    ctx.run_ui(Default::default(), |ui| {
        let mut surface = |t: &Tab, s, active| Surface::new(ui, s, &mut blink, t, active, true);
        assert_eq!(surface(&tab, settings, true).pen.shape, Shape::Block);
        tab.text.visible = true;
        assert_eq!(surface(&tab, settings, true).pen.shape, Shape::Line);
        tab.cursor.insert = true;
        assert_eq!(surface(&tab, settings, true).pen.shape, Shape::Underline);
        assert_eq!(surface(&tab, settings, false).pen.shape, Shape::Outline);
        settings.show_inactive = false;
        let parked = surface(&tab, settings, false);
        assert!(!parked.shows_position());
        assert_eq!(parked.pen.opacity, 0.);
        ui.disable();
        assert!(!Surface::new(ui, settings, &mut blink, &tab, true, true).focused);
    })
    .textures_delta
    .clear();
}

fn frame(app: &mut App, ctx: &Context, time: f64, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        events,
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| app.show(ui));
    output.textures_delta.clear();
    output
}

#[test]
fn bar_delay_waits_for_focus_and_keeps_matches_after_hiding() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let settings = Settings {
        auto_hide: true,
        delay: 2,
        bottom: true,
        ..Default::default()
    };
    app.appearance.set_editor(&ctx, settings)?;
    app.tabs[0].doc.replace(0..0, vec![65; 100], "Test")?;
    app.tabs[0].search.query = "41".into();
    app.action(Action::Find, &ctx)?;
    frame(&mut app, &ctx, 0., vec![]);
    frame(&mut app, &ctx, 10., vec![]);
    assert!(ctx.egui_wants_keyboard_input());
    assert!(app.search_timer.visible(settings, app.search, false));
    ctx.memory_mut(|m| m.stop_text_input());
    app.tabs[0].start_search()?;
    let limit = std::time::Instant::now() + Duration::from_secs(5);
    while app.tabs[0].search.job.is_some() {
        assert!(std::time::Instant::now() < limit);
        std::thread::sleep(Duration::from_millis(1));
        app.tabs[0].poll()?;
    }
    frame(&mut app, &ctx, 11., vec![]);
    frame(&mut app, &ctx, 12.9, vec![]);
    assert!(app.search_timer.visible(settings, app.search, false));
    frame(&mut app, &ctx, 13.1, vec![]);
    assert!(!app.search_timer.visible(settings, app.search, false));
    assert!(app.search);
    assert_eq!(app.tabs[0].search.hits.len(), 100);
    app.action(Action::Replace, &ctx)?;
    frame(&mut app, &ctx, 14., vec![]);
    assert!(app.search_timer.visible(settings, app.search, false));
    assert!(ctx.egui_wants_keyboard_input());
    assert_eq!(app.tabs[0].search.query, "41");
    Ok(())
}

#[test]
fn panel_placement_and_hover_delay_follow_the_selected_edge() {
    for bottom in [false, true] {
        let ctx = Context::default();
        let mut timer = BarTimer::default();
        let settings = Settings {
            auto_hide: true,
            bottom,
            delay: 1,
            ..Default::default()
        };
        let mut step = |time, events, busy| {
            let input = RawInput {
                events,
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(960., 600.))),
                ..Default::default()
            };
            let mut hidden = false;
            ctx.run_ui(input, |ui| {
                let bar = settings.bar("test").show(ui, |ui| {
                    ui.label("Test");
                });
                assert_eq!(bar.response.rect.center().y > 300., bottom);
                hidden = timer.update(&bar.response, settings, busy);
            })
            .textures_delta
            .clear();
            hidden
        };
        assert!(!step(0., vec![], false));
        let y = if bottom { 590. } else { 10. };
        assert!(!step(2., vec![Event::PointerMoved(pos2(40., y))], false));
        assert!(!step(4., vec![Event::PointerGone], true));
        assert!(!step(5., vec![], false));
        assert!(step(6.1, vec![], false));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn ime_composes_without_touching_bytes_and_commits_once_in_the_selected_encoding() -> io::Result<()>
{
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].toggle_text()?;
    app.tabs[0].text.encoding = hexaforge_editor::text::Encoding::Utf16Le;
    let commit = || Event::Ime(ImeEvent::Commit("é".into()));
    assert!(
        frame(&mut app, &ctx, 0., vec![commit()])
            .platform_output
            .ime
            .is_none()
    );
    app.appearance.set_editor(
        &ctx,
        Settings {
            ime: true,
            spacing: [0, 12],
            ..Default::default()
        },
    )?;
    let ime = frame(&mut app, &ctx, 1., vec![])
        .platform_output
        .ime
        .unwrap();
    assert_eq!(ime.cursor_rect.height(), 31.);
    let preedit = Event::Ime(ImeEvent::Preedit {
        text: "e".into(),
        active_range_chars: Some(0..1),
    });
    frame(&mut app, &ctx, 2., vec![preedit, Event::Text("e".into())]);
    assert!(app.composition.composing(&ctx));
    assert!(app.tabs[0].doc.is_empty() && !app.tabs[0].doc.dirty());
    frame(&mut app, &ctx, 3., vec![commit()]);
    assert!(!app.composition.composing(&ctx));
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..2)?, [0xe9, 0]);
    app.action(Action::Undo, &ctx)?;
    assert!(app.tabs[0].doc.is_empty() && !app.tabs[0].doc.dirty());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn ime_grid_rejects_numeric_locked_and_stale_view_input() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.appearance.set_editor(
        &ctx,
        Settings {
            ime: true,
            spacing: [11, 0],
            ..Default::default()
        },
    )?;
    let commit = || Event::Ime(ImeEvent::Commit("é".into()));
    assert!(
        frame(&mut app, &ctx, 0., vec![])
            .platform_output
            .ime
            .is_none()
    );
    app.tabs[0].grid.right = true;
    let ime = frame(&mut app, &ctx, 1., vec![])
        .platform_output
        .ime
        .unwrap();
    assert_eq!(ime.cursor_rect.height(), 30.);
    app.view_command(crate::views::Command::Below)?;
    frame(&mut app, &ctx, 2., vec![commit()]);
    assert!(app.tabs[0].doc.is_empty());
    frame(&mut app, &ctx, 3., vec![commit()]);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..2)?, "é".as_bytes());
    app.tabs[0].doc.set_locked(true);
    assert!(
        frame(&mut app, &ctx, 4., vec![commit()])
            .platform_output
            .ime
            .is_none()
    );
    assert_eq!(app.tabs[0].doc.len(), 2);
    Ok(())
}

#[test]
fn pinned_navigation_stays_open_and_reopening_restarts_the_delay() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let settings = Settings {
        auto_hide: true,
        delay: 1,
        ..Default::default()
    };
    app.appearance.set_editor(&ctx, settings)?;
    app.action(Action::Jump, &ctx)?;
    frame(&mut app, &ctx, 0., vec![]);
    ctx.memory_mut(|m| m.stop_text_input());
    app.tabs[0].nav.pinned = true;
    frame(&mut app, &ctx, 2., vec![]);
    frame(&mut app, &ctx, 4., vec![]);
    assert!(app.tabs[0].nav.visible);
    app.tabs[0].nav.pinned = false;
    frame(&mut app, &ctx, 5., vec![]);
    frame(&mut app, &ctx, 6.1, vec![]);
    assert!(!app.tabs[0].nav.visible);
    app.action(Action::Jump, &ctx)?;
    frame(&mut app, &ctx, 8., vec![]);
    assert!(app.tabs[0].nav.visible && ctx.egui_wants_keyboard_input());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn escape_cancels_the_composition_without_erasing_the_selection() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.appearance.set_editor(
        &ctx,
        Settings {
            ime: true,
            ..Default::default()
        },
    )?;
    app.tabs[0]
        .doc
        .replace(0..0, b"HexaForge".to_vec(), "Test")?;
    app.tabs[0].cursor.select(0..4);
    app.tabs[0].grid.right = true;
    frame(&mut app, &ctx, 0., vec![]);
    let preedit = Event::Ime(ImeEvent::Preedit {
        text: "é".into(),
        active_range_chars: None,
    });
    frame(&mut app, &ctx, 1., vec![preedit]);
    let escape = Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let out = frame(&mut app, &ctx, 2., vec![escape]);
    assert!(
        out.platform_output
            .ime
            .unwrap()
            .should_interrupt_composition
    );
    assert!(!app.composition.composing(&ctx));
    assert_eq!(app.tabs[0].cursor.selection(9), Some(0..4));
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..9)?, b"HexaForge");
    Ok(())
}
