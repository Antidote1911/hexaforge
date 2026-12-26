use super::*;

fn frame(app: &mut App, ctx: &Context, w: f32, h: f32) {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
}
#[test]
fn normalization_repairs_order_invalid_sizes_and_missing_panels() {
    let mut w = Workspace::default();
    w.slots.clear();
    let mut s = Slot::new(Inspector);
    s.edge = Top;
    s.size = -1.;
    s.window = [0., 999999.];
    w.slots.extend([s, s]);
    w.normalize();
    assert_eq!(w.slots.len(), Kind::ALL.len());
    assert_eq!(w.slots[0].kind, Inspector);
    assert_eq!(w.slots[0].size, 275.);
    assert_eq!(w.slots[0].edge, Right);
    assert_eq!(w.slots[0].window, [195., 2400.]);
}
#[test]
fn imported_layout_has_a_distinct_name_and_cancelling_preserves_the_original() {
    let ctx = Context::default();
    let mut spaces = Workspaces::default();
    spaces.edit();
    let d = spaces.draft.as_mut().unwrap();
    let mut w = Workspace::minimal();
    w.name = "minimal".into();
    d.insert(w);
    assert_eq!(d.data.current().name, "minimal 2");
    assert_eq!(spaces.data.current().name, "Principal");
    assert_eq!(spaces.data.profiles.len(), 2);
    for pressed in [false, true] {
        let mut input = RawInput::default();
        if pressed {
            input.events.push(Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        ctx.run_ui(input, |_| spaces.modal(&ctx))
            .textures_delta
            .clear();
    }
    assert!(spaces.draft.is_none());
    assert_eq!(spaces.data.current().name, "Principal");
}
#[test]
fn switching_layouts_keeps_binary_edits_and_locked_profile() -> io::Result<()> {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc.replace(0..0, b"edited".to_vec(), "Essai")?;
    app.tabs[0].cursor.select(1..4);
    app.spaces.switch = Some(1);
    app.switch_workspace(&ctx);
    assert!(!app.inspector);
    app.inspector = true;
    frame(&mut app, &ctx, 1250., 890.);
    assert!(!app.spaces.data.current_mut().slot(Inspector).visible);
    app.spaces.switch = Some(0);
    app.switch_workspace(&ctx);
    assert!(app.inspector);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..6)?, b"edited");
    assert_eq!(app.tabs[0].cursor.selection(6), Some(1..4));
    assert!(app.tabs[0].doc.dirty());
    Ok(())
}
#[test]
fn floating_geometry_and_dock_size_survive_several_starts() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("workspaces.json");
    let mut data = Stored::default();
    let current = data.current_mut();
    let info = current.slot(Inspector);
    info.edge = Floating;
    info.window = [370., 485.];
    info.position = [550., 155.];
    let history = current.slot(History);
    history.visible = true;
    history.size = 197.;
    config::save(&path, &data)?;
    for _ in 0..3 {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.spaces.data = config::load(&path)?;
        app.spaces.path = Some(path.clone());
        app.apply_workspace();
        for _ in 0..5 {
            frame(&mut app, &ctx, 1250., 890.);
        }
        let w = app.spaces.data.current_mut();
        let floating = w.slot(Inspector);
        assert_eq!(floating.position, [550., 155.]);
        assert_eq!(floating.window, [370., 485.]);
        assert_eq!(w.slot(History).size, 197.);
        app.spaces.changed();
        app.spaces.flush()?;
    }
    Ok(())
}
#[test]
fn all_panels_fit_or_float_on_a_small_display() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    for s in &mut app.spaces.data.current_mut().slots {
        s.visible = true;
    }
    app.apply_workspace();
    for _ in 0..4 {
        frame(&mut app, &ctx, 760., 480.);
    }
    assert_eq!(app.spaces.data.current_mut().slot(Analysis).edge, Bottom);
}
