use super::*;
use eframe::egui::Context;

fn sample() -> App {
    let mut app = App::new(&Context::default());
    app.tabs[0]
        .doc
        .replace(0..0, (0..100).collect(), "Données")
        .unwrap();
    app.reconcile_views();
    app
}
fn owner(app: &App) -> u64 {
    app.views.owner(app.tabs[app.active].id).unwrap().key
}

#[test]
fn views_share_undo_but_keep_their_own_cursor_selection_and_display() -> io::Result<()> {
    let mut app = sample();
    let first = owner(&app);
    app.tabs[0].cursor.select(4..23);
    app.view_command(Right)?;
    let other = owner(&app);
    assert_ne!(other, first);
    assert_eq!(app.tabs.len(), 1);
    app.tabs[0].cursor.select(51..65);
    app.tabs[0].text.visible = true;
    app.tabs[0].doc.replace(60..61, vec![251], "Test")?;
    app.view_command(Choose(first))?;
    assert!(!app.tabs[0].text.visible);
    assert_eq!(app.tabs[0].cursor.selection(100), Some(4..23));
    assert_eq!(app.tabs[0].doc.undo().unwrap().label, "Test");
    app.view_command(Choose(other))?;
    assert!(app.tabs[0].text.visible);
    assert_eq!(app.tabs[0].cursor.selection(100), Some(51..65));
    assert!(app.tabs[0].doc.redo_edit().is_some());
    Ok(())
}

#[test]
fn inactive_selection_is_clamped_and_partial_input_dropped_after_truncate() -> io::Result<()> {
    let mut app = sample();
    app.tabs[0].cursor.select(8..53);
    app.tabs[0].cursor.high = Some(15);
    app.view_command(Duplicate)?;
    assert!(app.tabs[0].cursor.high.is_none());
    app.tabs[0].doc.replace(16..100, vec![], "Tronquer")?;
    app.close_view();
    assert!(app.tabs[0].cursor.high.is_none());
    assert_eq!(app.tabs[0].cursor.selection(16), Some(8..16));
    assert!(app.closing.is_none());
    assert!(app.prompt.is_none());
    assert_eq!(app.views.items.len(), 1);
    app.close_view();
    assert!(app.prompt.is_some() || app.closing.is_some());
    Ok(())
}

#[test]
fn synchronized_scroll_reaches_only_visible_views_and_stops_when_merged() -> io::Result<()> {
    let mut app = sample();
    app.view_command(Duplicate)?;
    let visible = owner(&app);
    app.view_command(Below)?;
    assert!(app.views.horizontal);
    app.view_command(Synchronize)?;
    app.views.broadcast(owner(&app), 44);
    for v in &app.views.items {
        assert_eq!(v.pending_top, (v.key == visible).then_some(44));
    }
    app.view_command(Merge)?;
    assert!(!app.views.synced);
    assert!(
        app.views
            .items
            .iter()
            .all(|v| v.group == 0 && v.pending_top.is_none())
    );
    assert_eq!(app.views.selected.len(), 1);
    Ok(())
}

#[test]
fn drag_reorders_views_cycle_wraps_and_deleted_document_removes_all_views() -> io::Result<()> {
    let mut app = sample();
    let first = owner(&app);
    app.view_command(Right)?;
    let second = owner(&app);
    app.new_tab();
    app.reconcile_views();
    let third = owner(&app);
    app.views.move_to(third, 1, Some(second));
    assert_eq!(app.views.cycle(third, false), second);
    assert_eq!(app.views.cycle(first, true), second);
    app.view_command(Detach)?;
    assert!(app.views.owner(app.tabs[1].id).unwrap().group > 1);
    app.view_command(Move)?;
    app.tabs.remove(0);
    app.active = 0;
    app.reconcile_views();
    assert_eq!(app.views.selected, BTreeMap::from([(0, third)]));
    assert_eq!(app.views.items.len(), 1);
    Ok(())
}

#[test]
fn empty_document_with_two_views_survives_opening_another_document() -> io::Result<()> {
    let mut app = App::new(&Context::default());
    app.view_command(Right)?;
    assert!(!app.placeholder());
    app.add_tab(Tab::default());
    app.reconcile_views();
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.views.items.len(), 3);
    Ok(())
}

#[test]
fn moving_one_group_to_the_desktop_does_not_change_other_groups_or_future_defaults()
-> io::Result<()> {
    let mut app = sample();
    app.views.settings.native = false;
    app.view_command(Duplicate)?;
    app.view_command(Detach)?;
    let group = app.views.owner(app.tabs[0].id).unwrap().group;
    let ctx = Context::default();
    let placement = crate::secondary::Placement::new(&ctx, ctx.content_rect());
    app.views.detached.insert(group, placement);
    assert!(app.views.native_group(group));
    assert!(!app.views.native_group(0));
    assert!(!app.views.native_group(group + 1));
    app.view_command(Merge)?;
    assert!(app.views.detached.is_empty());
    assert_eq!(app.views.items.len(), 2);
    Ok(())
}
