use super::*;
use std::fs;

fn finish(a: &mut App) -> io::Result<()> {
    let loaded = a.projects.loading.take().unwrap().join()?;
    a.restore_project(loaded)
}
#[test]
fn moving_a_directory_preserves_views_models_and_single_byte_selection() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("original");
    fs::create_dir(&root)?;
    let path = root.join("sample.bin");
    fs::write(&path, b"abcdefg\0")?;
    fs::write(root.join("record.hexpat"), "u8 first @ 0;")?;
    let ctx = Context::default();
    let mut a = App::new(&ctx);
    a.open(path);
    let t = &mut a.tabs[0];
    t.alias = "Trame 3".into();
    t.base.0 = 0x10000;
    t.big = true;
    t.cursor.select(3..4);
    t.doc.pin(true, 4)?;
    t.doc.set_locked(true);
    t.structure.visible = true;
    t.analyze(true)?;
    let saved = storage::View::capture(t);
    a.open(root.join("record.hexpat"));
    a.models.suggest(&a.tabs[0], &a.tabs[1]);
    a.active = 0;
    a.create_project(root.join("acquisition"), None, false)?;
    let dest = dir.path().join("copie");
    drop(a);
    fs::rename(&root, &dest)?;
    let project = dest.join("acquisition.hfproj");
    let bytes = fs::read_to_string(&project)?;
    assert!(!bytes.contains(root.to_str().unwrap()));
    let mut b = App::new(&ctx);
    b.open(project);
    finish(&mut b)?;
    assert_eq!(b.tabs.len(), 2);
    assert_eq!(b.active, 0);
    assert_eq!(b.tabs[0].cursor.selection(8), Some(3..4));
    assert_eq!(
        b.tabs[0].source_path(),
        Some(dest.join("sample.bin").as_path())
    );
    assert_eq!(storage::View::capture(&b.tabs[0]), saved);
    assert!(b.tabs[0].analysis.job.is_none());
    assert!(b.tabs[1].text.visible);
    assert_eq!(b.models.link(), Some((b.tabs[1].id, b.tabs[0].id)));
    assert!(b.tabs[0].structure.report().is_none());
    b.project_command(Command::Close(false))?;
    assert!(!b.projects.active());
    assert_eq!(b.tabs.len(), 2);
    Ok(())
}
#[test]
fn project_switch_keeps_dirty_tabs_and_never_writes_bytes() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("payload");
    let project = dir.path().join("test.hfproj");
    fs::write(&path, b"unchanged")?;
    let ctx = Context::default();
    let mut a = App::new(&ctx);
    a.open(path.clone());
    a.create_project(project.clone(), None, false)?;
    a.project_command(Command::Close(false))?;
    a.tabs[0].doc.replace(0..1, b"X".to_vec(), "Essai")?;
    a.tabs[0].cursor.go(5, false, 9);
    a.open(project.clone());
    finish(&mut a)?;
    assert_eq!(a.tabs.len(), 1);
    assert!(a.tabs[0].doc.dirty());
    assert_eq!(a.tabs[0].cursor.pos, 5);
    a.flush_project()?;
    assert_eq!(fs::read(&path)?, b"unchanged");
    assert_eq!(a.tabs[0].doc.snapshot().slice(0..1)?, b"X");
    let data: serde_json::Value = serde_json::from_slice(&fs::read(project)?)?;
    assert_eq!(data["members"][0]["view"]["offset"], 5);
    Ok(())
}
#[test]
fn external_changes_are_preserved_on_auto_save_and_retry() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("test.hfproj");
    let copy = dir.path().join("other.hfproj");
    let ctx = Context::default();
    let mut a = App::new(&ctx);
    a.create_project(project.clone(), None, false)?;
    assert!(a.create_project(project.clone(), None, false).is_err());
    let original = fs::read(&project)?;
    let s = a.projects.current_mut()?;
    s.data.groups.push("Dans la session".into());
    s.pending = Some(Instant::now() - Duration::from_secs(2));
    fs::write(&project, b"version externe")?;
    s.poll(&ctx)?;
    assert!(s.join().is_err());
    assert!(s.error.is_some());
    a.quit(&ctx);
    assert!(!a.quitting && !a.exit);
    assert!(a.project_command(Command::Save).is_err());
    assert_eq!(fs::read(&project)?, b"version externe");
    a.create_project(copy.clone(), None, true)?;
    assert_eq!(storage::read(&copy)?.0.groups, ["Dans la session"]);
    assert_eq!(fs::read(&project)?, b"version externe");
    fs::write(&project, original)?;
    a.open(project);
    finish(&mut a)?;
    assert!(a.projects.current_mut()?.data.groups.is_empty());
    Ok(())
}
#[test]
fn absent_closed_and_restored_sources_keep_separate_states() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let project = dir.path().join("test.hfproj");
    let path = dir.path().join("document");
    let p2 = dir.path().join("closed");
    let ctx = Context::default();
    let mut a = App::new(&ctx);
    fs::write(&path, b"data")?;
    fs::write(&p2, b"x")?;
    a.open(path.clone());
    a.tabs[0].cursor.select(2..4);
    a.open(p2.clone());
    a.create_project(project.clone(), None, false)?;
    a.remove();
    a.flush_project()?;
    drop(a);
    fs::remove_file(&path)?;
    let mut b = App::new(&ctx);
    b.open(project.clone());
    finish(&mut b)?;
    let members = &b.projects.current_mut()?.data.members;
    assert!(members[0].open && members[0].issue.is_some());
    assert!(!members[1].open && members[1].issue.is_none());
    fs::write(&path, b"x")?;
    b.project_command(Command::View(0))?;
    finish(&mut b)?;
    assert_eq!(b.tabs[0].cursor.pos, 1);
    assert!(b.projects.current_mut()?.data.members[0].issue.is_none());
    b.project_command(Command::View(1))?;
    finish(&mut b)?;
    b.flush_project()?;
    let data = storage::read(&project)?.0;
    assert_eq!(data.active, Some(1));
    assert!(data.members.iter().all(|m| m.open));
    Ok(())
}
#[test]
fn record_import_preserves_its_addressing_options() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("records.hex");
    fs::write(&path, ":0200100041426B\n:00000001FF\n")?;
    let options = records::ImportOptions {
        rebase: true,
        intel_words: true,
        ..Default::default()
    };
    let image = records::open_with(&path, options, |_, _| true)?;
    let mut a = App::new(&Context::default());
    a.add_tab(Tab::from_image(path, image));
    let project = dir.path().join("map.hfproj");
    a.create_project(project.clone(), None, false)?;
    let mut b = App::new(&Context::default());
    b.open(project);
    finish(&mut b)?;
    let t = &b.tabs[0];
    assert_eq!(t.mapping.as_ref().unwrap().options, options);
    assert_eq!(t.base.0, a.tabs[0].base.0);
    assert_eq!(t.doc.snapshot().slice(0..2)?, b"AB");
    Ok(())
}
#[test]
fn removing_members_renumbers_links_and_bad_indices_are_refused() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.hfproj");
    let mut d = Manifest::default();
    for name in ["a", "b", "c"] {
        d.add(dir.path().join(name), None)?;
    }
    d.model = Some((1, 2));
    d.active = Some(2);
    d.remove(0);
    assert_eq!(d.active, Some(1));
    assert_eq!(d.model, Some((0, 1)));
    d.remove(1);
    assert!(d.model.is_none() && d.active.is_none());
    d.active = Some(usize::MAX);
    fs::write(&path, serde_json::to_vec(&d)?)?;
    assert!(storage::read(&path).is_err());
    Ok(())
}

#[test]
fn linked_project_and_standalone_workspace_share_byte_selections() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let paths = [root.join("A & B.bin"), root.join("nom avec espaces.dat")];
    for p in &paths {
        fs::write(p, b"0123456789")?;
    }
    let mut app = App::new(&Context::default());
    for p in &paths {
        app.open(p.clone());
    }
    app.tabs[0].cursor.select(4..7);
    app.tabs[0].cursor.reverse();
    app.tabs[0].doc.set_locked(true);
    app.tabs[1].cursor.select(6..7);
    let mut data = Manifest::default();
    add_tabs(&mut data, &app.tabs)?;
    data.active = Some(0);
    data.groups = vec!["Mesures".into(), "Mesures/Été & hiver".into()];
    data.members[0].group = data.groups[1].clone();
    data.folders.push(Folder {
        path: root.to_owned(),
        recursive: true,
        mask: "*.bin;*.dat".into(),
    });
    let path = root.join("acquisition.1pj");
    exchange::export(&data, &path, Format::Linked)?;
    let bytes = fs::read(&path)?;
    assert!(!String::from_utf8_lossy(&bytes).contains(root.to_str().unwrap()));
    let workspace = path.with_extension("1wk");
    for p in [path.clone(), workspace.clone()] {
        let mut b = App::new(&Context::default());
        b.open(p.clone());
        finish(&mut b)?;
        assert_eq!(b.tabs.len(), 2);
        assert!(b.tabs[0].doc.locked());
        assert_eq!(b.tabs[0].cursor.selection(10), Some(4..7));
        assert_eq!(b.tabs[0].cursor.pos, 6);
        assert_eq!(b.tabs[1].cursor.selection(10), Some(6..7));
        assert_eq!(b.active, 0);
        let s = b.projects.current_mut()?;
        assert!(s.imported() && s.pending.is_none());
        if p == path {
            assert_eq!(s.data.groups, data.groups);
            assert!(s.data.folders == data.folders);
            assert_eq!(s.data.members[0].group, data.groups[1]);
        }
        b.tabs[0].cursor.go(1, false, 10);
        assert!(b.flush_project().is_err());
        b.project_command(Command::Close(true))?;
        assert_eq!(fs::read(&path)?, bytes);
    }
    fs::remove_file(workspace)?;
    let (d, _) = storage::read(&path)?;
    assert_eq!(d.members.len(), 2);
    assert!(d.members.iter().all(|m| !m.open));
    Ok(())
}
#[test]
fn xml_exports_never_overwrite_an_existing_sibling_or_parse_dtds() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("a.1pj");
    let sibling = path.with_extension("1wk");
    fs::write(&sibling, b"existant")?;
    let data = Manifest::default();
    assert!(exchange::export(&data, &path, Format::Linked).is_err());
    assert!(!path.try_exists()?);
    assert_eq!(fs::read(&sibling)?, b"existant");
    exchange::export(&data, &path, Format::Project)?;
    assert!(!storage::read(&path)?.0.workspace);
    assert_eq!(fs::read(&sibling)?, b"existant");
    assert!(exchange::parse(&path,br#"<!DOCTYPE f [<!ENTITY x "x">]><_010editor_project version="1.0"><file>&x;</file></_010editor_project>"#).is_err());
    assert!(exchange::parse(&path, b"<unknown/>").is_err());
    Ok(())
}

#[test]
fn explicit_save_required_when_autosave_is_off() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("x.hfproj");
    let ctx = Context::default();
    let mut a = App::new(&ctx);
    a.create_project(path.clone(), None, false)?;
    let s = a.projects.current_mut()?;
    s.data.auto_save = false;
    s.pending = Some(Instant::now() - Duration::from_secs(3));
    s.poll(&ctx)?;
    assert!(s.writing.is_none());
    assert!(storage::read(&path)?.0.auto_save);
    assert!(a.project_command(Command::Close(false)).is_err());
    a.project_command(Command::Save)?;
    assert!(!storage::read(&path)?.0.auto_save);
    a.project_command(Command::Close(false))?;
    Ok(())
}
