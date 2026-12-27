use super::*;

fn observe(app: &mut App, ctx: &Context) -> Step {
    ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760., 550.))),
            ..Default::default()
        },
        |ui| app.learning_panel(ui, &mut None),
    )
    .textures_delta
    .clear();
    app.learning.tour.as_ref().unwrap().step
}

#[test]
fn text_tour_uses_a_separate_read_only_tab_and_real_actions() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc.replace(0..0, vec![1, 2, 3], "Original")?;
    app.tabs[0].cursor.select(1..3);
    app.start_tour(Topic::Text, false);
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active, 1);
    let sample = &app.tabs[1];
    assert_eq!(sample.title(), "capteurs.cpp");
    assert_eq!(sample.text.current_syntax(), Some(Syntax::Cpp));
    assert!(sample.source_path().is_none());
    assert!(!sample.doc.capabilities().editable());
    let length = sample.doc.len();
    assert_eq!(observe(&mut app, &ctx), Step::Text);
    app.action(Action::TextView, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Select);
    app.action(Action::All, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Hex);
    app.active = 0;
    assert_eq!(observe(&mut app, &ctx), Step::Hex);
    app.active = 1;
    app.action(Action::TextView, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Done);
    assert_eq!(app.tabs[1].cursor.selection(length), Some(0..length));
    assert!(app.learning.dismiss());
    assert_eq!(app.tabs[0].cursor.selection(3), Some(1..3));
    assert!(app.tabs[0].doc.dirty());
    assert_eq!(app.tabs[0].doc.undo().unwrap().label, "Original");
    app.start_tour(Topic::Windows, false);
    assert_eq!(app.tabs.len(), 2);
    Ok(())
}

#[test]
fn window_tour_tracks_selection_and_reattachment_without_claiming_screen_position() -> io::Result<()>
{
    let ctx = Context::default();
    ctx.set_embed_viewports(false);
    let mut app = App::new(&ctx);
    app.start_tour(Topic::Windows, false);
    assert!(!app.placeholder());
    assert_eq!(observe(&mut app, &ctx), Step::Select);
    app.action(Action::All, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Decode);
    app.action(Action::DecodeSelection, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Detach);
    let id = Id::unique("decoded-selection");
    crate::secondary::set_detached(
        &ctx,
        id,
        Some(Rect::from_min_size(Pos2::ZERO, vec2(500., 300.))),
    );
    assert_eq!(observe(&mut app, &ctx), Step::Move);
    assert!(app.learning.progress.discovered.contains(&Feature::Detach));
    crate::secondary::set_detached(&ctx, id, None);
    assert_eq!(observe(&mut app, &ctx), Step::Detach);
    app.action(Action::DecodeSelection, &ctx)?;
    assert_eq!(observe(&mut app, &ctx), Step::Decode);
    assert!(app.learning.dismiss());
    assert!(!app.learning.dismiss());
    assert!(!app.tabs[0].doc.dirty());
    Ok(())
}

#[test]
fn escape_cancels_the_tour_and_preserves_a_selection() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc.replace(0..0, vec![42; 4], "Exemple")?;
    app.tabs[0].cursor.select(1..3);
    app.start_tour(Topic::Windows, true);
    ctx.run_ui(
        RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..Default::default()
        },
        |ui| app.input(ui.ctx()),
    )
    .textures_delta
    .clear();
    assert!(!app.learning.open && app.learning.tour.is_none());
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tabs[0].cursor.selection(4), Some(1..3));
    Ok(())
}

#[test]
fn profile_contains_only_simple_mode_and_discoveries_and_reset_waits_for_reopening()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("progress.json");
    let mut guide = Guide::default();
    guide.restore(path.clone())?;
    guide.save()?;
    assert!(!path.exists());
    guide.progress.simple = true;
    guide.observe([true, false, false, false, true, false]);
    guide.save()?;
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(&path)?)?;
    assert_eq!(
        json,
        serde_json::json!({"simple":true, "discovered":["text","find"]})
    );
    let mut other = Guide::default();
    other.restore(path)?;
    assert!(other.simple());
    assert_eq!(other.progress.discovered.len(), 2);
    guide.progress.discovered.clear();
    guide.observe([true, false, false, false, true, false]);
    assert!(guide.progress.discovered.is_empty());
    guide.observe([false; 6]);
    guide.observe([true, false, false, false, false, false]);
    assert_eq!(guide.progress.discovered, BTreeSet::from([Feature::Text]));
    Ok(())
}
