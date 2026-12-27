use super::super::{
    Folder,
    storage::{self, View},
};
use super::*;
use crate::App;
use eframe::egui::Context;

struct Sample {
    dir: tempfile::TempDir,
    project: PathBuf,
    dest: PathBuf,
    data: Manifest,
}
impl Sample {
    fn new() -> io::Result<Self> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("acquisition");
        let nested = root.join("série");
        let external = dir.path().join("archives");
        let dest = dir.path().join("partage");
        for folder in [&nested, &external, &dest] {
            fs::create_dir_all(folder)?;
        }
        fs::write(nested.join("sample.bin"), b"abcde")?;
        fs::write(external.join("sample.bin"), b"other")?;
        fs::write(
            root.join("trame.bt"),
            "#include \"série/champ.bt\"\nTYPE ref;",
        )?;
        fs::write(nested.join("champ.bt"), "typedef ubyte TYPE;")?;
        fs::write(nested.join("private.txt"), "exclu par le masque")?;
        let project = root.join("acquisition.hfproj");
        let mut data = Manifest::default();
        data.relative = false;
        data.add(nested.join("sample.bin"), None)?;
        data.add(root.join("trame.bt"), None)?;
        data.add(external.join("sample.bin"), None)?;
        data.active = Some(0);
        data.model = Some((1, 0));
        data.members[0].view = Some(View::positioned(3, Some(1), true));
        data.members[0].open = true;
        data.members[1].open = true;
        data.groups.push("Capteurs".into());
        data.members[0].group = "Capteurs".into();
        data.folders.push(Folder {
            path: root,
            mask: "*.bin;*.bt".into(),
            recursive: true,
        });
        storage::write(&project, data.clone(), None)?;
        Ok(Self {
            dir,
            project,
            dest,
            data,
        })
    }
    fn plan(&self) -> io::Result<Plan> {
        Plan::prepare(
            self.data.clone(),
            &self.project,
            Default::default(),
            &mut |_, _| true,
        )
    }
}
#[test]
fn export_reopen_after_moving_everything_matches_group_state_and_model() -> io::Result<()> {
    let sample = Sample::new()?;
    let plan = sample.plan()?;
    assert_eq!(plan.files.len(), 4);
    let path = plan.write(&sample.dest, &mut |_, _| true)?;
    let json = fs::read_to_string(path)?;
    assert!(!json.contains(sample.dir.path().to_str().unwrap()));
    assert!(!json.contains("private.txt"));
    let moved = sample.dir.path().join("mobile");
    fs::rename(sample.dest, &moved)?;
    fs::rename(
        sample.project.parent().unwrap(),
        sample.dir.path().join("source-déplacée"),
    )?;
    fs::rename(
        sample.dir.path().join("archives"),
        sample.dir.path().join("archives-déplacées"),
    )?;
    let project = moved.join("hexaforge.hfproj");
    let (manifest, _) = storage::read(&project)?;
    assert!(manifest.relative);
    assert_eq!(manifest.members[0].group, "Capteurs");
    assert_eq!(manifest.model, Some((1, 0)));
    assert_eq!(fs::read(&manifest.members[0].path)?, b"abcde");
    assert_eq!(fs::read(&manifest.members[2].path)?, b"other");
    assert!(manifest.folders[0].path.join("série/champ.bt").is_file());
    assert!(!manifest.folders[0].path.join("série/private.txt").exists());
    let mut app = App::new(&Context::default());
    app.open(project);
    let loaded = app.projects.loading.take().unwrap().join()?;
    app.restore_project(loaded)?;
    assert_eq!(app.tabs[app.active].cursor.selection(5), Some(1..4));
    assert!(app.tabs[app.active].doc.locked());
    assert!(app.models.link().is_some());
    Ok(())
}
#[test]
fn missing_explicit_member_filtered_include_and_pending_sync_file_block_copy() -> io::Result<()> {
    let mut sample = Sample::new()?;
    let path = sample.data.members[0].path.with_file_name("champ.bt");
    let mut t = Tab {
        doc: Document::open(&path)?,
        ..Default::default()
    };
    t.doc.replace(0..1, b"x".to_vec(), "Essai")?;
    let result = Plan::prepare(
        sample.data.clone(),
        &sample.project,
        blocked(&[t]),
        &mut |_, _| true,
    );
    assert!(result.err().unwrap().to_string().contains("attente"));
    sample.data.folders[0].mask = "*.bin".into();
    assert!(
        sample
            .plan()
            .err()
            .unwrap()
            .to_string()
            .contains("champ.bt")
    );
    sample.data.folders[0].mask = "*.bt".into();
    fs::remove_file(&sample.data.members[2].path)?;
    assert!(
        sample
            .plan()
            .err()
            .unwrap()
            .to_string()
            .contains("sample.bin")
    );
    assert_eq!(fs::read_dir(sample.dest)?.count(), 0);
    Ok(())
}
#[test]
fn cancellation_changed_source_and_nonempty_destination_leave_other_files_alone() -> io::Result<()>
{
    let s = Sample::new()?;
    let keep = s.dest.join("déjà là");
    fs::write(&keep, "ok")?;
    assert!(s.plan()?.write(&s.dest, &mut |_, _| true).is_err());
    assert_eq!(fs::read_to_string(&keep)?, "ok");
    fs::remove_file(keep)?;
    assert!(s.plan()?.write(&s.dest, &mut |n, _| n == 0).is_err());
    assert_eq!(fs::read_dir(&s.dest)?.count(), 0);
    let plan = s.plan()?;
    fs::write(&s.data.members[2].path, "changed")?;
    assert!(plan.write(&s.dest, &mut |_, _| true).is_err());
    assert_eq!(fs::read_dir(&s.dest)?.count(), 0);
    let nested = s.data.folders[0].path.join("intérieur");
    fs::create_dir(&nested)?;
    assert!(s.plan()?.write(&nested, &mut |_, _| true).is_err());
    assert_eq!(fs::read_dir(nested)?.count(), 0);
    Ok(())
}
#[test]
fn unexpected_file_appearing_during_export_is_preserved() -> io::Result<()> {
    let s = Sample::new()?;
    let new_file = s.dest.join("autre.txt");
    let result = s.plan()?.write(&s.dest, &mut |n, total| {
        if n == total && !new_file.exists() {
            fs::write(&new_file, b"fixture").unwrap();
        }
        true
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&new_file)?, b"fixture");
    assert_eq!(fs::read_dir(&s.dest)?.count(), 1);
    Ok(())
}

#[test]
fn export_checks_only_active_template_includes() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let model = dir.path().join("device.bt");
    fs::write(
        &model,
        "#ifdef OLD\n#include <legacy.bt>\n#else\nubyte v;\n#endif",
    )?;
    includes(&model, &BTreeSet::new())?;
    fs::write(
        &model,
        "#define OLD\n#ifdef OLD\n#include <legacy.bt>\n#endif",
    )?;
    let error = includes(&model, &BTreeSet::new()).unwrap_err().to_string();
    assert!(error.contains("legacy.bt"));
    Ok(())
}
