use super::*;

fn frame(app: &mut App, ctx: &Context) -> Option<Action> {
    let mut action = None;
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 700.))),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.show_tour(ui.ctx(), &mut action))
        .textures_delta
        .clear();
    action
}

/// Draw the whole window, as on screen, until the background work is done.
fn settle(app: &mut App, ctx: &Context) -> Option<Rect> {
    let start = std::time::Instant::now();
    let mut calm = 0;
    let mut lit = None;
    while calm < 8 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500., 900.))),
            time: Some(ctx.input(|i| i.time) + 0.02),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| {
            app.show(ui);
            lit = ctx
                .data(|d| d.get_temp::<Option<Rect>>(Id::unique("tour-lit")))
                .flatten();
        })
        .textures_delta
        .clear();
        let t = &app.tabs[app.active];
        let ready = match STEPS[app.learning.tour.as_ref().unwrap().step].show {
            // The card moves when the tree appears.
            Show::Tree => t.text.tree_ready(),
            Show::Search => !t.search.hits.is_empty(),
            Show::Model => t.structure.report().is_some(),
            Show::Script => app.scripts.succeeded() == Some(true),
            Show::Compare => app.comparison.report.is_some(),
            _ => true,
        };
        calm = if ready { calm + 1 } else { 0 };
        assert!(start.elapsed() < std::time::Duration::from_secs(20));
        std::thread::sleep(std::time::Duration::from_millis(4));
    }
    lit
}

#[test]
fn every_step_opens_what_it_explains_and_leaves_nothing_behind() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc.replace(0..0, vec![1, 2, 3], "Original")?;
    app.tabs[0].cursor.select(1..3);
    app.home.hide();
    app.inspector = false;
    app.history = true;
    // A tool already open must come back as it was.
    app.checksums.toggle(&app.tabs[0]);
    let panels = app.shared_panels();
    let layout = app.layout;
    let settings = app.last_settings;
    let user = app.tabs[0].id;
    app.start_tour(&ctx);
    assert!(!app.checksums.visible);
    for step in (0..STEPS.len()).chain([20, 3, 0]) {
        // Wandering off to another tab never strands the tour.
        app.active = 0;
        app.tour_step(step, &ctx);
        let Step {
            show, spot, title, ..
        } = STEPS[step];
        assert_eq!(app.tabs.len(), 1 + show.samples().len(), "{title}");
        assert_ne!(app.active, 0);
        let lit = settle(&mut app, &ctx);
        assert_eq!(app.message, "", "{title}");
        assert_eq!(lit.is_some(), spot.is_some(), "{title}: {spot:?}");
        assert_eq!(app.input_blocked(), show.dialog(), "{title}");
        assert_eq!(app.layout, layout);
    }
    assert!(app.end_tour());
    assert!(!app.end_tour());
    assert_eq!(app.shared_panels(), panels);
    assert!(app.checksums.visible && !app.input_blocked());
    assert_eq!(app.last_settings, settings);
    assert_eq!((app.tabs.len(), app.active), (1, 0));
    assert_eq!(app.tabs[0].id, user);
    assert_eq!(app.tabs[0].cursor.selection(3), Some(1..3));
    assert!(app.tabs[0].doc.dirty());
    Ok(())
}

#[test]
fn escape_also_leaves_a_dialog_opened_by_the_tour() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.start_tour(&ctx);
    let step = STEPS.iter().position(|s| s.show == Show::Settings).unwrap();
    app.tour_step(step, &ctx);
    settle(&mut app, &ctx);
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
    assert!(!app.learning.touring() && !app.input_blocked());
}

#[test]
fn starting_again_reuses_no_example_and_closing_it_ends_the_tour() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.start_tour(&ctx);
    app.start_tour(&ctx);
    assert_eq!(app.tabs.len(), 1);
    app.remove();
    frame(&mut app, &ctx);
    assert!(app.learning.tour.is_none());
}

#[test]
fn escape_ends_the_tour_and_preserves_a_selection() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc.replace(0..0, vec![42; 4], "Exemple")?;
    app.tabs[0].cursor.select(1..3);
    app.start_tour(&ctx);
    let input = RawInput {
        events: vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.input(ui.ctx()))
        .textures_delta
        .clear();
    assert!(app.learning.tour.is_none());
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tabs[0].cursor.selection(4), Some(1..3));
    Ok(())
}

#[test]
fn every_text_of_the_tour_is_translated() {
    let _english = crate::interface::Language::En.enter();
    // The tour names this button, so both must agree.
    let button = crate::interface::command("Extraire");
    let strings = STEPS.iter().find(|s| s.show == Show::Strings).unwrap();
    assert!(tr(strings.text).ends_with(&format!("click {button}.")));
    for step in STEPS {
        for text in [step.chapter, step.title, step.text, step.attempt] {
            assert!(text.is_empty() || tr(text) != text, "{text}");
        }
        for action in step.keys {
            assert!(!ui::name(*action).is_empty(), "{action:?}");
        }
    }
}

#[test]
fn the_profile_keeps_only_the_simple_mode_and_reads_older_files() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("progress.json");
    std::fs::write(&path, br#"{"simple":false,"discovered":["text","find"]}"#)?;
    let mut guide = Guide::default();
    guide.restore(path.clone())?;
    guide.progress.simple = true;
    guide.save()?;
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(json, serde_json::json!({"simple":true}));
    Ok(())
}

#[test]
fn next_answers_the_mouse_on_every_step() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.start_tour(&ctx);
    for step in 0..STEPS.len() - 1 {
        assert_eq!(app.learning.tour.as_ref().unwrap().step, step);
        settle(&mut app, &ctx);
        let card = ctx
            .memory(|m| m.area_rect(Id::unique(("tour-card", step))))
            .unwrap();
        let pos = card.right_bottom() - vec2(40., 26.);
        for pressed in [None, Some(true), Some(false)] {
            let mut events = vec![Event::PointerMoved(pos)];
            events.extend(pressed.map(|pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }));
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1500., 900.))),
                time: Some(ctx.input(|i| i.time) + 0.02),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
        }
    }
}
