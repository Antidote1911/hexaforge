use super::*;
use std::fs;

struct Fixture {
    _dir: tempfile::TempDir,
    project: PathBuf,
    file: PathBuf,
    other: PathBuf,
    app: App,
}
impl Fixture {
    fn new() -> io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("Projet");
        fs::create_dir(&root)?;
        let file = dir.path().join("échantillon.bin");
        let other = root.join("nouveau.bin");
        fs::write(&file, b"alpha123")?;
        fs::write(&other, b"beta9876")?;
        let project = root.join("essai.hfproj");
        let mut app = App::new(&Context::default());
        app.open(file.clone());
        app.tabs[0].cursor.select(2..7);
        app.tabs[0].big = true;
        app.tabs[0].base.0 = 0x800;
        app.tabs[0].doc.pin(true, 4)?;
        app.tabs[0].analyze(true)?;
        let model = root.join("essai.bt");
        fs::write(&model, "ubyte first;")?;
        app.open(model);
        app.models.suggest(&app.tabs[0], &app.tabs[1]);
        app.active = 0;
        app.create_project(project.clone(), None, false)?;
        let s = app.projects.current_mut()?;
        s.data.groups.push("Mesures".into());
        s.data.members[0].group = "Mesures".into();
        s.changed();
        Ok(Self {
            _dir: dir,
            project,
            file,
            other,
            app,
        })
    }
}
fn apply(app: &mut App, transfer: &Transfer) -> io::Result<()> {
    let plan = app.reuse_plan(transfer)?;
    app.accept_view(plan.read(&mut |_, _| true)?)
}

#[test]
fn detached_analysis_survives_absent_original_and_relinks_model_on_another_target() -> io::Result<()>
{
    let mut f = Fixture::new()?;
    let view = storage::View::capture(&f.app.tabs[0]);
    f.app.project_command(Command::Detach(0))?;
    f.app.flush_project()?;
    assert_eq!(f.app.tabs.len(), 2);
    assert_eq!(fs::read(&f.file)?, b"alpha123");
    assert!(!fs::read_to_string(&f.project)?.contains(f.file.to_str().unwrap()));
    drop(f.app);
    fs::remove_file(f.file)?;
    let mut app = App::new(&Context::default());
    app.open(f.project.clone());
    let loaded = app.projects.loading.take().unwrap().join()?;
    app.restore_project(loaded)?;
    assert_eq!(app.tabs.len(), 1);
    let s = app.projects.current_mut()?;
    assert_eq!(s.data.detached[0].peer, Some((0, false)));
    assert_eq!(s.data.detached[0].name, "échantillon.bin");
    app.project_command(Command::Detached)?;
    let mut transfer = app.projects.reuse.take().unwrap();
    transfer.target = Some(f.other.clone());
    apply(&mut app, &transfer)?;
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.models.link(), Some((app.tabs[0].id, app.tabs[1].id)));
    assert_eq!(app.tabs[app.active].source_path(), Some(f.other.as_path()));
    assert_eq!(storage::View::capture(&app.tabs[app.active]), view);
    assert!(app.tabs[app.active].structure.report().is_none());
    assert_eq!(fs::read(&f.other)?, b"beta9876");
    app.flush_project()?;
    let saved = storage::read(&f.project)?.0;
    assert!(saved.detached.is_empty());
    assert_eq!(saved.model, Some((0, 1)));
    assert_eq!(saved.members[1].group, "Mesures");
    Ok(())
}

#[test]
fn apply_to_an_existing_tab_keeps_its_bytes_and_the_original_analysis() -> io::Result<()> {
    let mut f = Fixture::new()?;
    let app = &mut f.app;
    let original = storage::View::capture(&app.tabs[0]);
    app.open(f.other.clone());
    app.project_command(Command::AddCurrent)?;
    app.project_command(Command::ApplyView(0))?;
    let mut transfer = app.projects.reuse.take().unwrap();
    transfer.target = Some(f.other.clone());
    apply(app, &transfer)?;
    assert_eq!(app.tabs.len(), 3);
    assert_eq!(storage::View::capture(&app.tabs[2]), original);
    assert_eq!(app.tabs[2].doc.snapshot().slice(0..8)?, b"beta9876");
    assert_eq!(storage::View::capture(&app.tabs[0]), original);
    app.project_command(Command::Detach(2))?;
    app.project_command(Command::Detached)?;
    let mut transfer = app.projects.reuse.take().unwrap();
    transfer.target = Some(f.other);
    transfer.keep = true;
    apply(app, &transfer)?;
    assert_eq!(app.projects.current_mut()?.data.detached.len(), 1);
    Ok(())
}

#[test]
fn failed_cancelled_or_dirty_target_does_not_consume_analysis() -> io::Result<()> {
    let mut f = Fixture::new()?;
    let app = &mut f.app;
    app.project_command(Command::Detach(0))?;
    app.project_command(Command::Detached)?;
    let mut transfer = app.projects.reuse.take().unwrap();
    transfer.target = Some(f.file.with_extension("absente"));
    assert!(app.reuse_plan(&transfer).is_err());
    transfer.target = Some(f.other.clone());
    let plan = app.reuse_plan(&transfer)?;
    assert!(plan.read(&mut |_, _| false).is_err());
    let loaded = app.reuse_plan(&transfer)?.read(&mut |_, _| true)?;
    app.open(f.other);
    app.tabs[app.active]
        .doc
        .replace(0..1, b"X".to_vec(), "Essai")?;
    assert!(app.accept_view(loaded).is_err());
    assert!(app.reuse_plan(&transfer).is_err());
    assert_eq!(app.tabs[app.active].doc.snapshot().slice(0..1)?, b"X");
    let s = app.projects.current_mut()?;
    assert_eq!(s.data.detached.len(), 1);
    assert_eq!(s.data.members.len(), 1);
    Ok(())
}

#[test]
fn importing_a_copy_preserves_the_original_and_never_replaces_a_new_destination() -> io::Result<()>
{
    let mut f = Fixture::new()?;
    let app = &mut f.app;
    app.project_command(Command::CopySource(0))?;
    let transfer = app.projects.reuse.take().unwrap();
    let dest = f.project.with_file_name(f.file.file_name().unwrap());
    let plan = app.reuse_plan(&transfer)?;
    fs::write(&dest, b"autre application")?;
    assert!(plan.read(&mut |_, _| true).is_err());
    assert_eq!(fs::read(&dest)?, b"autre application");
    fs::remove_file(&dest)?;
    apply(app, &transfer)?;
    assert_eq!(fs::read(&dest)?, b"alpha123");
    assert_eq!(fs::read(&f.file)?, b"alpha123");
    assert_eq!(app.tabs[app.active].source_path(), Some(dest.as_path()));
    assert_eq!(app.tabs[app.active].cursor.selection(8), Some(2..7));
    assert_eq!(app.projects.current_mut()?.data.members.len(), 3);
    Ok(())
}

#[test]
fn removing_a_linked_peer_invalidates_only_that_link() -> io::Result<()> {
    let mut f = Fixture::new()?;
    f.app.project_command(Command::Detach(1))?;
    let data = &mut f.app.projects.current_mut()?.data;
    assert_eq!(data.detached[0].peer, Some((0, true)));
    data.remove(0);
    data.validate()?;
    assert_eq!(data.detached[0].peer, None);
    data.detached[0].peer = Some((1, true));
    assert!(data.validate().is_err());
    Ok(())
}
