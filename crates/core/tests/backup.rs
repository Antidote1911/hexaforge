use hexaforge_core::{
    Document,
    backup::{Backup, Naming},
};
use std::{
    fs, io,
    time::{Duration, SystemTime},
};

fn options() -> Backup {
    Backup {
        directory: None,
        naming: Naming::Append(".bak".into()),
        max_bytes: None,
    }
}

#[test]
fn copies_are_the_previous_contents_and_do_not_clobber() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("notes.bin");
    fs::write(&path, b"abc")?;
    let time = SystemTime::UNIX_EPOCH + Duration::from_secs(123456);
    fs::File::options()
        .write(true)
        .open(&path)?
        .set_modified(time)?;
    let mut doc = Document::open(&path)?;
    for (byte, name, expected) in [
        (b'd', "notes.bin.bak", b"abc"),
        (b'e', "notes.bin.1.bak", b"abd"),
    ] {
        doc.replace(2..3, vec![byte], "Saisie")?;
        let mut events = vec![];
        let saved =
            doc.save_plan(&path)?
                .run_with_options(Some(&options()), true, |n, total| {
                    events.push((n, total));
                    true
                })?;
        assert_eq!(events.last(), Some(&(6, 6)));
        assert!(events.windows(2).all(|pair| pair[0].0 <= pair[1].0));
        assert_eq!(
            saved.backup.as_deref(),
            Some(dir.path().join(name).as_path())
        );
        assert_eq!(fs::read(saved.backup.as_ref().unwrap())?, expected);
        doc.finish_save(saved);
        assert!(!doc.changed_on_disk());
        assert_eq!(fs::metadata(&path)?.modified()?, time);
    }
    assert_eq!(fs::read(dir.path().join("notes.bin.bak"))?, b"abc");
    assert_eq!(fs::read(path)?, b"abe");
    Ok(())
}

#[test]
fn backup_naming_size_and_cancellation() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.bin");
    let other = dir.path().join("copies");
    fs::write(&path, b"012345")?;
    let mut doc = Document::open(&path)?;
    doc.replace(0..1, vec![42], "Saisie")?;
    let mut backup = Backup {
        directory: Some(other.clone()),
        ..options()
    };
    assert!(
        doc.save_plan(&path)?
            .run_with_options(Some(&backup), false, |_, _| true)
            .is_err()
    );
    fs::create_dir(&other)?;
    let result = doc
        .save_plan(&path)?
        .run_with_options(Some(&backup), false, |n, _| n == 0);
    assert_eq!(result.err().unwrap().kind(), io::ErrorKind::Interrupted);
    assert_eq!(fs::read(&path)?, b"012345");
    assert_eq!(fs::read_dir(&other)?.count(), 0);
    for (naming, name) in [
        (Naming::Keep, "test.bin"),
        (Naming::Replace("old".into()), "test.old"),
    ] {
        backup.naming = naming;
        let saved = doc
            .save_plan(&path)?
            .run_with_options(Some(&backup), false, |_, _| true)?;
        assert_eq!(saved.backup, Some(other.join(name)));
        doc.finish_save(saved);
    }
    backup.max_bytes = Some(5);
    let saved = doc
        .save_plan(&path)?
        .run_with_options(Some(&backup), false, |_, _| true)?;
    assert!(saved.backup.is_none());
    assert_eq!(fs::read_dir(&other)?.count(), 2);
    backup.naming = Naming::Append("../test".into());
    assert!(backup.validate().is_err());
    Ok(())
}

#[test]
fn lock_prevents_history_changes_and_overwriting_the_source() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("test.bin");
    fs::write(&path, b"abc")?;
    let mut doc = Document::open(&path)?;
    doc.replace(1..2, vec![0], "Saisie")?;
    doc.replace(0..0, vec![1, 2], "Ajout")?;
    assert_eq!(doc.history_len(), 3);
    assert_eq!(doc.history_step(2).unwrap().edit.unwrap().added, 2);
    doc.restore(1)?;
    doc.set_locked(true);
    assert!(doc.undo().is_none() && doc.redo().is_none());
    assert!(doc.restore(0).is_err());
    assert!(doc.replace(0..1, vec![1], "Saisie").is_err());
    assert!(doc.save_plan(&path).is_err());
    assert!(doc.save_plan(dir.path().join("test2.bin")).is_ok());
    assert_eq!(doc.history_index(), 1);
    doc.set_locked(false);
    assert!(doc.restore(3).is_err());
    doc.restore(0)?;
    assert!(!doc.dirty() && doc.history_step(0).unwrap().saved);
    doc.replace(0..1, vec![1], "Saisie")?;
    assert_eq!(doc.history_len(), 2);
    assert_eq!(doc.revision(), 3);
    Ok(())
}
