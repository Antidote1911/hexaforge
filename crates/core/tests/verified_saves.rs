use hexaforge_core::{
    Document, Output, Snapshot,
    backup::{Backup, Naming},
};
use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::Path,
};

const MIB: u64 = 1 << 20;

// Only the original and the temporary file are present in this test directory.
fn corrupt_first_byte(original: &Path) -> io::Result<()> {
    for entry in original.parent().unwrap().read_dir()? {
        let path = entry?.path();
        if path != original {
            let mut file = fs::File::options().write(true).open(path)?;
            assert!(file.metadata()?.len() > 0);
            return file.write_all(&[0]);
        }
    }
    panic!("missing temporary file");
}

#[test]
fn same_size_corruption_prevents_replacement_and_keeps_undo() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("original");
    fs::write(&path, b"old")?;
    let mut doc = Document::open(&path)?;
    doc.replace(0..3, vec![42; MIB as usize + 7], "Test")?;
    let mut corrupted = false;
    let result = doc.save_plan(&path)?.run(|n, _| {
        if n > 0 && !corrupted {
            corrupt_first_byte(&path).unwrap();
            corrupted = true;
        }
        true
    });
    assert!(corrupted);
    assert_eq!(
        result.err().expect("corrupt save accepted").kind(),
        ErrorKind::InvalidData
    );
    assert_eq!(fs::read(&path)?, b"old");
    assert_eq!(dir.path().read_dir()?.count(), 1);
    assert!(doc.dirty());
    assert_eq!(doc.snapshot().slice(0..1)?, [42]);
    doc.undo().unwrap();
    assert!(!doc.dirty());
    Ok(())
}

#[test]
fn cancellation_during_readback_leaves_no_partial_sparse_copy() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("copy");
    let mut doc = Document::default();
    let size = 2 * MIB + 3;
    doc.replace_snapshot(0..0, Snapshot::repeated(vec![0], size)?, "Test")?;
    doc.replace(MIB..MIB + 1, vec![7], "Test")?;
    let mut last = 0;
    let result = doc.save_plan(&path)?.run(|n, total| {
        assert_eq!(total, size);
        assert!(n >= last && n <= size);
        last = n;
        n <= total / 2
    });
    assert_eq!(result.err().unwrap().kind(), ErrorKind::Interrupted);
    assert!(last > size / 2 && last < size);
    assert_eq!(dir.path().read_dir()?.count(), 0);
    assert!(doc.dirty());
    doc.export_plan(&path, 0..size)?
        .run(None, false, |_, _| true)?;
    assert_eq!(fs::read(path)?, doc.snapshot().slice(0..size)?);
    assert!(doc.dirty());
    Ok(())
}

#[test]
fn read_only_destination_at_the_end_of_verification_is_preserved() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("original");
    fs::write(&path, b"old")?;
    let original = path.metadata()?.permissions();
    let mut doc = Document::open(&path)?;
    doc.replace(0..3, b"new".to_vec(), "Test")?;
    let result = doc.save_plan(&path)?.run(|n, total| {
        if n == total {
            let mut perms = original.clone();
            perms.set_readonly(true);
            fs::set_permissions(&path, perms).unwrap();
        }
        true
    });
    fs::set_permissions(&path, original)?;
    assert_eq!(result.err().unwrap().kind(), ErrorKind::PermissionDenied);
    assert_eq!(fs::read(&path)?, b"old");
    assert_eq!(dir.path().read_dir()?.count(), 1);
    assert!(doc.dirty());
    Ok(())
}

#[test]
fn generated_exports_check_the_bytes_delivered_by_the_producer() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("export");
    fs::write(&path, b"old")?;
    let err = Output::new(&path)?
        .write(
            None,
            false,
            |_, _| true,
            |out, _| {
                out.write_all(b"first")?;
                out.flush()?;
                corrupt_first_byte(&path)?;
                out.write_all(b"last")
            },
        )
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidData);
    assert_eq!(fs::read(&path)?, b"old");
    assert_eq!(dir.path().read_dir()?.count(), 1);
    Ok(())
}

#[test]
fn corrupt_backup_stops_the_save_before_replacing_the_original() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("original");
    fs::write(&path, b"old")?;
    let mut doc = Document::open(&path)?;
    doc.replace(0..3, b"new".to_vec(), "Test")?;
    let backup = Backup {
        directory: None,
        naming: Naming::Append(".bak".into()),
        max_bytes: None,
    };
    let result = doc
        .save_plan(&path)?
        .run_with_options(Some(&backup), false, |n, _| {
            if n == 1 {
                corrupt_first_byte(&path).unwrap();
            }
            true
        });
    assert_eq!(result.err().unwrap().kind(), ErrorKind::InvalidData);
    assert_eq!(fs::read(&path)?, b"old");
    assert_eq!(dir.path().read_dir()?.count(), 1);
    assert!(doc.dirty());
    Ok(())
}

#[test]
fn empty_save_is_cancelable_and_can_replace_a_nonempty_file() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("original");
    fs::write(&path, b"old")?;
    let mut doc = Document::open(&path)?;
    doc.replace(0..3, vec![], "Test")?;
    let canceled = doc.save_plan(&path)?.run(|_, _| false);
    assert_eq!(canceled.err().unwrap().kind(), ErrorKind::Interrupted);
    assert_eq!(fs::read(&path)?, b"old");
    let saved = doc.save_plan(&path)?.run(|_, _| true)?;
    doc.finish_save(saved);
    assert!(!doc.dirty() && !doc.changed_on_disk());
    assert_eq!(fs::metadata(path)?.len(), 0);
    Ok(())
}
