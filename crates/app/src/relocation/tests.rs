use super::*;
use crate::{Action, App};
use eframe::egui::{Context, Pos2, RawInput, Rect, vec2};
use hexaforge_core::{Access, Document};

fn tab(data: &[u8]) -> Tab {
    Tab {
        doc: Document::from_bytes(data.to_vec(), Access::Resizable),
        ..Default::default()
    }
}
fn trio() -> Vec<Tab> {
    let mut tabs: Vec<Tab> = samples().iter().map(|(_, data)| tab(data)).collect();
    for (i, t) in tabs.iter_mut().enumerate() {
        t.untitled = i;
    }
    tabs
}
fn finish(r: &mut Relocation, tabs: &mut [Tab]) {
    let start = Instant::now();
    loop {
        if r.pending.is_some() {
            r.pending = Some(Instant::now());
        }
        let trio = r.trio(tabs).unwrap();
        r.refresh(tabs, trio);
        if r.search.is_none() && r.pending.is_none() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
}
fn open(tabs: &mut [Tab]) -> Relocation {
    let mut r = Relocation::default();
    r.toggle(Mode::Port, tabs, tabs.len() - 1);
    finish(&mut r, tabs);
    r
}
fn bytes(tab: &Tab, range: Range<u64>) -> Vec<u8> {
    tab.doc.snapshot().slice(range).unwrap()
}

#[test]
fn sample_covers_every_state_and_selects_the_three_ranges() {
    let mut tabs = trio();
    let mut r = open(&mut tabs);
    assert_eq!(r.changes().len(), 5);
    let states: Vec<_> = r
        .places
        .iter()
        .map(|p| p.as_ref().unwrap()[0].state)
        .collect();
    use State::*;
    assert_eq!(states, [Original, Original, Applied, Conflict, Original]);
    assert_eq!(r.place().unwrap().pos, 0x48);
    assert_eq!(tabs[0].cursor.selection(1024), Some(0x30..0x33));
    assert_eq!(tabs[2].cursor.selection(2048), Some(0x48..0x4B));
    assert!(r.doubt().is_none());
    r.choose_change(3);
    assert!(r.doubt().is_some());
    r.choose_change(4);
    assert!(relocate::ambiguous(r.hits()));
    r.next_place(false);
    assert_eq!(r.choice, 1);
    r.next_change(false);
    assert_eq!((r.index, r.choice), (0, 0));
}

#[test]
fn apply_changes_only_the_target_and_undo_restores_the_proposal() {
    let mut tabs = trio();
    let mut r = open(&mut tabs);
    let ids = r.trio(&tabs).unwrap();
    let before = bytes(&tabs[2], 0..tabs[2].doc.len());
    assert_eq!(r.apply(&mut tabs, ids).unwrap(), 0x48);
    assert_eq!(bytes(&tabs[2], 0x48..0x4C), b"EDIT");
    finish(&mut r, &mut tabs);
    assert_eq!(r.place().unwrap().state, State::Applied);
    assert!(r.apply(&mut tabs, ids).is_err());
    assert!(!tabs[0].doc.dirty() && !tabs[1].doc.dirty());
    assert_eq!(tabs[2].doc.history_len(), 2);
    tabs[2].history(false);
    assert!(!r.fresh(&tabs, ids));
    assert!(r.apply(&mut tabs, ids).is_err());
    finish(&mut r, &mut tabs);
    assert_eq!(r.place().unwrap().state, State::Original);
    assert_eq!(bytes(&tabs[2], 0..tabs[2].doc.len()), before);
}

#[test]
fn a_resizing_change_keeps_the_rest_and_needs_a_confirmation() {
    let mut tabs = vec![
        tab(b"0123456789abcdef--ghijklmnopqrstuv"),
        tab(b"0123456789abcdef-HELLO-ghijklmnopqrstuv"),
        tab(b"###0123456789abcdef--ghijklmnopqrstuv"),
    ];
    let mut r = open(&mut tabs);
    assert_eq!(r.changes().len(), 1);
    assert!(r.doubt().is_some());
    let ids = r.trio(&tabs).unwrap();
    r.apply(&mut tabs, ids).unwrap();
    assert_eq!(
        bytes(&tabs[2], 0..tabs[2].doc.len()),
        b"###0123456789abcdef-HELLO-ghijklmnopqrstuv"
    );
    finish(&mut r, &mut tabs);
    assert_eq!(r.place().unwrap().state, State::Applied);
}

#[test]
fn manual_place_survives_a_target_edit_and_locked_targets_are_refused() {
    let mut tabs = trio();
    let mut r = open(&mut tabs);
    let ids = r.trio(&tabs).unwrap();
    assert!(r.set_manual(1 << 20).is_err());
    r.set_manual(0x100).unwrap();
    assert!(r.doubt().is_some());
    tabs[2].doc.replace(0..1, vec![0], "Essai").unwrap();
    finish(&mut r, &mut tabs);
    assert_eq!(r.manual.unwrap().pos, 0x100);
    tabs[2].doc.set_locked(true);
    assert!(r.apply(&mut tabs, ids).is_err());
}

#[test]
fn editing_a_reference_recalculates_and_a_closed_source_frees_its_slot() {
    let mut tabs = trio();
    let mut r = open(&mut tabs);
    let same = bytes(&tabs[0], 0..1024);
    let len = tabs[1].doc.len();
    tabs[1].doc.replace(0..len, same, "Essai").unwrap();
    finish(&mut r, &mut tabs);
    assert!(r.changes().is_empty());
    r.next_change(false);
    tabs.remove(0);
    assert!(r.trio(&tabs).is_none());
    assert_eq!(r.sides[0], None);
    assert_eq!(r.sides[2], Some(tabs[1].id));
}

#[test]
fn stopping_keeps_the_panel_idle_until_it_is_run_again() {
    let mut tabs = trio();
    let mut r = Relocation::default();
    r.toggle(Mode::Port, &tabs, 2);
    let ids = r.trio(&tabs).unwrap();
    r.refresh(&mut tabs, ids);
    r.stop();
    r.refresh(&mut tabs, ids);
    assert!(r.search.is_none() && r.paused);
    r.paused = false;
    r.pending = Some(Instant::now());
    finish(&mut r, &mut tabs);
    assert_eq!(r.located, 5);
}

#[test]
fn panel_draws_every_view_and_excludes_the_comparison() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let draw = |app: &mut App| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 890.))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
    };
    app.action(Action::Relocate, &ctx).unwrap();
    draw(&mut app);
    app.action(Action::RelocationSample, &ctx).unwrap();
    let start = Instant::now();
    while app.relocation.located < 5 {
        draw(&mut app);
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(2));
    }
    for view in [View::Bytes, View::Changes, View::Places] {
        app.relocation.view = view;
        for _ in 0..5 {
            draw(&mut app);
            app.action(Action::NextChange, &ctx).unwrap();
        }
    }
    app.action(Action::Compare, &ctx).unwrap();
    assert!(!app.relocation.visible() && app.comparison.visible());
    app.action(Action::Relocate, &ctx).unwrap();
    assert!(app.relocation.visible() && !app.comparison.visible());
}

fn settle(r: &mut Relocation, tabs: &mut [Tab]) {
    let start = Instant::now();
    loop {
        if r.three.waiting() {
            r.three.hurry();
        }
        let trio = r.trio(tabs).unwrap();
        r.three.refresh(tabs, trio);
        if !r.three.waiting() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn three_versions_navigate_copy_undo_and_refuse_a_short_document() {
    let mut tabs = vec![tab(b"abcdefghij"), tab(b"abXdefghij"), tab(b"abcdefgYZ")];
    let mut r = Relocation::default();
    r.toggle(Mode::Three, &tabs, 2);
    settle(&mut r, &mut tabs);
    let ids = r.trio(&tabs).unwrap();
    let runs = |r: &Relocation| {
        let report = r.three.report.clone().unwrap();
        report
            .runs
            .iter()
            .map(|r| r.range.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(runs(&r), [2..3, 7..10]);
    for t in &tabs {
        assert_eq!(t.cursor.selection(t.doc.len()), Some(2..3));
    }
    assert_eq!(r.three.copy(&mut tabs, ids, 0, 1).unwrap(), 2..3);
    // Le rapport périmé ne peut plus servir à écrire.
    assert!(r.three.copy(&mut tabs, ids, 0, 1).is_err());
    settle(&mut r, &mut tabs);
    assert_eq!((runs(&r).len(), &runs(&r)[0]), (1, &(7..10)));
    assert!(r.three.copy(&mut tabs, ids, 0, 2).is_err());
    assert_eq!(tabs[2].doc.len(), 9);
    tabs[1].history(false);
    settle(&mut r, &mut tabs);
    assert_eq!(runs(&r).len(), 2);
    // Le recalcul garde l’écart affiché, ici le dernier : le suivant est le premier.
    for expected in [2..3, 7..9] {
        r.next_change(false);
        settle(&mut r, &mut tabs);
        assert_eq!(tabs[2].cursor.selection(9), Some(expected));
    }
}

#[test]
fn switching_modes_keeps_the_sources_and_draws_every_three_way_view() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let draw = |app: &mut App| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 890.))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
    };
    app.action(Action::CompareThree, &ctx).unwrap();
    app.action(Action::RelocationSample, &ctx).unwrap();
    let sides = app.relocation.sides;
    let start = Instant::now();
    while app.relocation.three.report.is_none() {
        draw(&mut app);
        assert!(start.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.relocation.refs.is_none());
    for _ in 0..3 {
        app.relocation.three.cycle_view();
        draw(&mut app);
        app.action(Action::NextChange, &ctx).unwrap();
        app.action(Action::NextPlace, &ctx).unwrap();
        draw(&mut app);
    }
    app.action(Action::Relocate, &ctx).unwrap();
    assert!(app.relocation.visible() && app.relocation.sides == sides);
    app.action(Action::Relocate, &ctx).unwrap();
    assert!(!app.relocation.visible());
}
