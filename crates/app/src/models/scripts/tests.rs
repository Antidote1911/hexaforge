use super::*;
use hexaforge_core::{Access, Document};

fn session() -> io::Result<App> {
    let mut app = App::new(&Context::default());
    let t = &mut app.tabs[0];
    t.doc = Document::from_bytes(vec![0xf0, 5, 0, 9, 0, 0xfe], Access::Resizable);
    t.cursor.select(1..5);
    app.new_tab();
    let t = &mut app.tabs[1];
    t.alias = "permuter.1sc".into();
    t.doc = Document::from_bytes(
        include_bytes!("../../../../../examples/scripts/permuter.1sc").to_vec(),
        Access::Resizable,
    );
    app.new_tab();
    let t = &mut app.tabs[2];
    t.alias = "paire.bt".into();
    t.language = Some(Language::Template);
    t.doc = Document::from_bytes(
        include_bytes!("../../../../../examples/models/paire.bt").to_vec(),
        Access::Resizable,
    );
    app.scripts.toggle(&app.tabs, 2);
    app.scripts.arguments = "mesures\nété".into();
    app.scripts.selection = true;
    Ok(app)
}

#[test]
fn swapping_a_partial_target_is_reviewed_and_undoable_in_one_step() -> io::Result<()> {
    let mut app = session()?;
    let launch = app.scripts.capture(&app.tabs)?;
    assert_eq!(launch.request.range, 1..5);
    assert_eq!(launch.request.editor.arguments, ["mesures", "été"]);
    let mut review = launch.run(&mut |_, _| true)?;
    let result = review.outcome.as_ref().unwrap();
    assert_eq!(result.output.text, "mesures : gauche = 9, droite = 5\n");
    assert_eq!(result.code, 9);
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| c.after.clone())
            .collect::<Vec<_>>(),
        vec![1..5]
    );
    assert!(result.changes.iter().all(|c| c.before == c.after));
    assert!(!app.tabs[0].doc.dirty());
    assert_eq!(review.apply(&mut app.tabs)?, 0);
    assert!(review.apply(&mut app.tabs).is_err());
    let t = &mut app.tabs[0];
    assert_eq!(t.doc.snapshot().slice(0..6)?, [0xf0, 9, 0, 5, 0, 0xfe]);
    t.history(false);
    assert_eq!(t.doc.snapshot().slice(0..6)?, [0xf0, 5, 0, 9, 0, 0xfe]);
    assert!(!t.doc.dirty());
    Ok(())
}

#[test]
fn changes_to_any_input_block_the_commit_and_preserve_the_other_tabs() -> io::Result<()> {
    for index in 0..3 {
        let mut app = session()?;
        let mut review = app.scripts.capture(&app.tabs)?.run(&mut |_, _| true)?;
        app.tabs[index].doc.replace(0..1, vec![1], "Test")?;
        assert!(review.apply(&mut app.tabs).is_err());
        assert_eq!(app.tabs[0].doc.snapshot().slice(1..5)?, [5, 0, 9, 0]);
    }
    let mut app = session()?;
    let mut review = app.scripts.capture(&app.tabs)?.run(&mut |_, _| true)?;
    app.tabs[0].doc.set_locked(true);
    assert!(review.apply(&mut app.tabs).is_err());
    assert!(!app.tabs[0].doc.dirty());
    Ok(())
}

#[test]
fn opening_a_script_is_text_only_and_does_not_execute_it() -> io::Result<()> {
    let mut app = App::new(&Context::default());
    let tmp = tempfile::tempdir()?;
    let path = tmp.path().join("lecture.1SC");
    std::fs::write(
        &path,
        include_bytes!("../../../../../examples/scripts/lecture.1sc"),
    )?;
    app.tabs[0].doc = Document::from_bytes(vec![0x42], Access::Resizable);
    app.open(path);
    let s = &app.tabs[app.active];
    assert!(s.is_script() && s.text.visible && s.language.is_none());
    assert!(app.scripts.job.is_none() && !app.scripts.open);
    app.scripts.toggle(&app.tabs, app.active);
    let result = app
        .scripts
        .capture(&app.tabs)?
        .run(&mut |_, _| true)?
        .outcome
        .unwrap();
    assert_eq!(result.code, 66);
    assert!(result.changes.is_empty());
    assert!(!app.tabs[0].doc.dirty());
    Ok(())
}

#[test]
fn resizing_a_selection_is_one_reviewable_edit_and_keeps_neighbors() -> io::Result<()> {
    let mut app = session()?;
    app.tabs[1].doc = Document::from_bytes(
        b"InsertBytes(2,2,72); DeleteBytes(0,1);".to_vec(),
        Access::Resizable,
    );
    let mut review = app.scripts.capture(&app.tabs)?.run(&mut |_, _| true)?;
    let result = review.outcome.as_ref().unwrap();
    assert_eq!(
        result.changes[0],
        script::Change {
            before: 1..2,
            after: 1..1
        }
    );
    assert_eq!(
        result.changes[1],
        script::Change {
            before: 3..3,
            after: 2..4
        }
    );
    assert_eq!(app.tabs[0].doc.len(), 6);
    review.apply(&mut app.tabs)?;
    let t = &mut app.tabs[0];
    assert_eq!(t.doc.snapshot().slice(0..7)?, [0xf0, 0, 72, 72, 9, 0, 0xfe]);
    assert_eq!(t.cursor.pos, 1);
    t.history(false);
    assert_eq!(t.doc.snapshot().slice(0..6)?, [0xf0, 5, 0, 9, 0, 0xfe]);
    assert!(!t.doc.dirty());
    Ok(())
}
