use super::*;
use hexaforge_core::Document;
use std::{fs, path::Path};

fn tab(path: &Path) -> Tab {
    Tab {
        doc: Document::open(path).unwrap(),
        ..Default::default()
    }
}

#[test]
fn first_mask_wins_explicit_choice_and_new_document_have_priority() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Flux-28.BIN");
    fs::write(&path, b"abcd")?;
    let mut t = tab(&path);
    let mut data = Settings::default();
    data.profiles[0].mask = "*.txt ; flux-??.bin".into();
    data.profiles[1].mask = "*.bin".into();
    data.profiles[0].parent = Some(2);
    data.profiles[1].rules.look.palette = Some(THEMES[2].1);
    data.normalize()?;
    let prior = t.text.state();
    data.apply(&mut t, Choice::Automatic, true)?;
    assert_eq!(t.profile.id, Some(1));
    assert_eq!(t.profile.layout.unwrap().columns, 16);
    assert_eq!(t.profile.look.palette, Some(THEMES[2].1));
    assert!(t.text.visible);
    data.apply(&mut t, Choice::Profile(2), false)?;
    assert_eq!(t.profile.id, Some(2));
    assert_eq!(t.text.state(), prior);
    data.apply(&mut t, Choice::Global, false)?;
    assert!(t.profile.layout.is_none());
    assert_eq!(t.profile.look, DocumentLook::default());
    assert!(!t.doc.dirty());
    data.profiles.reverse();
    assert_eq!(data.resolve(Choice::Automatic, &t), Some(2));
    data.new = Choice::Profile(1);
    let mut fresh = Tab::default();
    data.apply(&mut fresh, Choice::Automatic, true)?;
    assert!(fresh.text.visible);
    Ok(())
}

#[test]
fn validate_references_and_cycles_before_writing() {
    let mut data = Settings::default();
    data.profiles[0].parent = Some(2);
    data.profiles[1].parent = Some(1);
    assert!(data.normalize().is_err());
    data.profiles[1].parent = Some(42);
    assert!(data.normalize().is_err());
    data.profiles[1].parent = None;
    data.profiles[0].name = data.profiles[1].name.to_uppercase();
    assert!(data.normalize().is_err());
}

#[test]
fn initial_flags_never_unlock_a_file_or_reset_an_open_tab() -> io::Result<()> {
    let mut data = Settings::default();
    data.profiles[1].rules.initial = Some(Initial {
        base: 4096,
        big: true,
        insert: true,
        locked: false,
    });
    let mut t = Tab::default();
    t.doc.set_locked(true);
    data.apply(&mut t, Choice::Profile(2), true)?;
    assert!(t.doc.locked() && t.big);
    assert_eq!(t.base.0, 4096);
    t.big = false;
    t.base.0 = 0x200;
    data.apply(&mut t, Choice::Profile(2), false)?;
    assert!(!t.big);
    assert_eq!(t.base.0, 0x200);
    Ok(())
}

#[test]
fn optional_storage_round_trip_and_revocation_do_not_execute_links() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("image.dat");
    fs::write(&path, b"abcdefghij")?;
    let mut t = tab(&path);
    let mut a = Profiles::default();
    a.data.remember(&t, None, None);
    assert!(a.data.documents.is_empty());
    a.data.keep = Keep {
        cursor: false,
        selection: true,
        profile: true,
        syntax: true,
        project: true,
        model: true,
        script: true,
    };
    a.data.apply(&mut t, Choice::Profile(1), true)?;
    t.profile.links.script = Some(dir.path().join("inspect.1sc"));
    t.cursor.select(1..5);
    t.cursor.reverse();
    a.data.remember(
        &t,
        Some(dir.path().join("data.hfproj")),
        Some(dir.path().join("data.bt")),
    );
    let mut b = Profiles {
        data: serde_json::from_slice(&serde_json::to_vec(&a.data)?)?,
        ..Default::default()
    };
    let mut other = tab(&path);
    b.attach(&mut other)?;
    assert_eq!(other.cursor.pos, 4);
    assert_eq!(other.cursor.anchor, Some(1));
    assert!(other.text.visible);
    assert_eq!(other.profile.id, Some(1));
    assert_eq!(other.profile.links.script, t.profile.links.script);
    assert!(other.profile.links.project.is_some() && other.profile.links.model.is_some());
    b.data.keep = Keep {
        selection: true,
        ..Default::default()
    };
    b.data.normalize()?;
    let d = &b.data.documents[0];
    assert!(
        d.links == Links::default()
            && d.syntax.is_none()
            && d.profile.is_none()
            && d.offset.is_none()
    );
    t.cursor.select(8..9);
    b.data.remember(&t, None, None);
    let mut other = tab(&path);
    b.attach(&mut other)?;
    assert_eq!(other.cursor.selection(10), Some(8..9));
    assert_eq!(b.data.documents.len(), 1);
    b.data.keep = Keep::default();
    b.data.normalize()?;
    assert!(b.data.documents.is_empty());
    Ok(())
}

#[test]
fn close_remembers_named_files_and_clips_saved_selection_to_new_size() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("report.txt");
    fs::write(&path, b"abcdefghij")?;
    let mut app = App::new(&Context::default());
    app.profiles.path = Some(dir.path().join("profiles.json"));
    app.profiles.data.keep.selection = true;
    app.open(path.clone());
    app.tabs[0].cursor.select(2..7);
    app.close();
    fs::write(&path, b"abcd")?;
    app.profiles.data = config::load(app.profiles.path.as_ref().unwrap())?;
    app.open(path);
    assert_eq!(app.tabs[0].cursor.selection(4), Some(2..4));
    Ok(())
}

#[test]
fn local_grid_does_not_change_other_tabs_or_saved_global_layout() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let base = app.layout;
    app.tabs[0].profile.layout = Some(LayoutOptions {
        columns: 16,
        ..Default::default()
    });
    let origin = app.begin_profile(&ctx);
    let before = app.layout;
    assert_eq!(before.columns, 16);
    app.layout.columns = 32;
    app.new_tab();
    app.end_profile(&ctx, origin, before);
    assert_eq!(app.layout, base);
    assert_eq!(app.tabs[0].profile.layout.unwrap().columns, 32);
    assert!(app.tabs[1].profile.layout.is_none());
}

#[test]
fn file_colors_override_inherited_rules_and_survive_a_rename() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("essai.bin");
    fs::write(&path, [0u8, 1])?;
    let rules = |c| -> crate::color_rules::Set {
        serde_json::from_value(serde_json::json!([{"name":"Nul","enabled":true,
            "clauses":[{"format":"Condition","text":"value == 0","color":[c,17,50],"big":false,"ignore_case":false}]}])).unwrap()
    };
    let config_file = dir.path().join("profils.json");
    let mut profiles = Profiles {
        path: Some(config_file.clone()),
        ..Default::default()
    };
    profiles.data.profiles[0].rules.colors = Some(rules(10));
    profiles.data.profiles[1].parent = Some(1);
    profiles.data.profiles[1].mask = "*.bin".into();
    let mut t = tab(&path);
    profiles.attach(&mut t)?;
    assert_eq!(t.colors.color(0..1, Some(0)).unwrap().r(), 10);
    profiles.file_colors(&t, Some(rules(20)))?;
    let renamed = dir.path().join("deux.bin");
    fs::rename(&path, &renamed)?;
    profiles.rename(&path, &renamed, &mut [])?;
    profiles.data = config::load(&config_file)?;
    profiles.data.normalize()?;
    let mut reloaded = tab(&renamed);
    profiles.attach(&mut reloaded)?;
    assert_eq!(reloaded.colors.color(0..1, Some(0)).unwrap().r(), 20);
    profiles.file_colors(&reloaded, None)?;
    let mut again = tab(&renamed);
    profiles.attach(&mut again)?;
    assert_eq!(again.colors.color(0..1, Some(0)).unwrap().r(), 10);
    Ok(())
}
