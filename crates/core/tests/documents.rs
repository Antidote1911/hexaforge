use hexaforge_core::{Access, Document};
use std::fs;

#[test]
fn edits_match_a_flat_buffer_and_keep_old_snapshots_valid() {
    let mut doc = Document::default();
    let mut expected = Vec::new();
    let mut state = 23u64;
    let mut random = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (state >> 32) as usize
    };
    for _ in 0..3000 {
        let start = random() % (expected.len() + 1);
        let end = (start + random() % 7).min(expected.len());
        let data = vec![random() as u8; random() % 10];
        let before = doc.snapshot().clone();
        doc.replace(start as u64..end as u64, data.clone(), "Test")
            .unwrap();
        assert_eq!(before.slice(0..before.len()).unwrap(), expected);
        expected.splice(start..end, data);
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), expected);
    }
    while doc.undo().is_some() {}
    assert!(doc.is_empty() && !doc.dirty());
    while doc.redo().is_some() {}
    assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), expected);
}

#[test]
fn cancelled_save_and_external_conflicts_leave_destination_intact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("f");
    fs::write(&path, b"0123").unwrap();
    let mut doc = Document::open(&path).unwrap();
    doc.replace(1..3, vec![42], "Test").unwrap();
    assert!(
        doc.save_plan(&path)
            .unwrap()
            .run(|pos, _| pos == 0)
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"0123");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    let plan = doc.save_plan(&path).unwrap();
    fs::write(&path, b"external").unwrap();
    assert!(doc.changed_on_disk());
    assert!(plan.run(|_, _| true).is_err());
    assert!(doc.save_plan(&path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"external");
    assert!(doc.dirty());
}

#[test]
fn saved_revision_survives_undo_and_new_branches() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("saved");
    fs::write(&p, b"ABC").unwrap();
    let mut doc = Document::open(&p).unwrap();
    doc.replace(1..2, b"X".to_vec(), "Edit").unwrap();
    let saved = doc.save_plan(&p).unwrap().run(|_, _| true).unwrap();
    doc.finish_save(saved);
    assert!(!doc.changed_on_disk() && !doc.dirty());
    assert_eq!(fs::read(&p).unwrap(), b"AXC");
    doc.undo();
    assert!(doc.dirty());
    assert_eq!(doc.snapshot().slice(0..3).unwrap(), b"ABC");
    doc.redo();
    assert!(!doc.dirty());
    doc.undo();
    doc.replace(1..2, vec![0], "Different").unwrap();
    assert!(doc.dirty() && doc.redo().is_none());
    let saved = doc.save_plan(&p).unwrap().run(|_, _| true).unwrap();
    doc.finish_save(saved);
    assert_eq!(fs::read(p).unwrap(), b"A\0C");
}

#[test]
fn access_rules_and_bounds_are_checked_in_one_place() {
    let mut doc = Document::from_bytes(vec![1, 2], Access::FixedSize);
    assert!(doc.replace(0..0, vec![1], "Insert").is_err());
    assert!(doc.replace(1..2, vec![], "Delete").is_err());
    doc.replace(0..1, vec![0], "Edit").unwrap();
    assert!(doc.snapshot().read(u64::MAX, &mut [0]).is_err());
    assert!(doc.snapshot().read(1, &mut [0, 0]).is_err());
    let mut doc = Document::from_bytes(vec![1], Access::ReadOnly);
    assert!(doc.replace(0..1, vec![2], "Edit").is_err());
    assert!(!doc.dirty());
}

#[test]
fn readonly_file_allows_an_independent_writable_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("original");
    let copy = dir.path().join("copy");
    fs::write(&path, b"example").unwrap();
    let mut permissions = path.metadata().unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    let mut doc = Document::open(&path).unwrap();
    assert_eq!(doc.capabilities(), Access::ReadOnly.capabilities());
    assert!(doc.replace(0..1, vec![42], "Overwrite").is_err());
    assert!(doc.save_plan(&path).is_err());
    let saved = doc.save_plan(&copy).unwrap().run(|_, _| true).unwrap();
    doc.finish_save(saved);
    assert_eq!(doc.capabilities(), Access::Resizable.capabilities());
    fs::remove_file(&path).unwrap();
    doc.replace(0..1, vec![42], "Overwrite").unwrap();
    assert_eq!(doc.snapshot().slice(0..7).unwrap(), b"*xample");
    assert_eq!(fs::read(&copy).unwrap(), b"example");
}

#[test]
fn destination_change_during_save_prevents_replacement() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("target");
    fs::write(&path, b"old").unwrap();
    let mut doc = Document::default();
    doc.replace(0..0, b"edited".to_vec(), "Insert").unwrap();
    let save = doc.save_plan(&path).unwrap();
    let result = save.run(|n, total| {
        if n == total {
            fs::write(&path, b"someone else").unwrap();
        }
        true
    });
    assert!(result.is_err());
    assert_eq!(fs::read(&path).unwrap(), b"someone else");
    assert!(doc.dirty());
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[test]
fn source_capabilities_are_checked_independently() {
    use hexaforge_core::{Capabilities, Snapshot};
    let defaults = Access::Resizable.capabilities();
    let source = || Snapshot::bytes(vec![0, 1, 2]);
    assert!(
        Document::from_source(
            source(),
            Capabilities {
                read: false,
                ..defaults
            }
        )
        .is_err()
    );
    let mut doc = Document::from_source(
        source(),
        Capabilities {
            delete: false,
            overwrite: false,
            save_as: false,
            ..defaults
        },
    )
    .unwrap();
    doc.replace(2..2, vec![4], "Insert").unwrap();
    assert!(doc.replace(1..2, vec![7], "Overwrite").is_err());
    assert!(doc.replace(1..2, vec![], "Delete").is_err());
    assert!(doc.save_plan("unused").is_err());
    assert_eq!(doc.snapshot().slice(0..4).unwrap(), [0, 1, 4, 2]);
    let mut doc = Document::from_source(
        source(),
        Capabilities {
            insert: false,
            ..defaults
        },
    )
    .unwrap();
    doc.replace(1..2, vec![], "Delete").unwrap();
    assert!(doc.replace(1..1, vec![4], "Insert").is_err());
    let mut doc = Document::from_source(
        source(),
        Capabilities {
            resize: false,
            ..defaults
        },
    )
    .unwrap();
    doc.replace(1..2, vec![7], "Overwrite").unwrap();
    assert!(doc.replace(2..2, vec![4], "Insert").is_err());
    assert!(doc.replace(1..2, vec![], "Delete").is_err());
}

#[test]
fn sparse_windows_keep_holes_distinct_from_zero() {
    use hexaforge_core::Snapshot;
    let base = (1_u64 << 40) + 4;
    let s = Snapshot::from_regions(vec![
        (base + 8, vec![7]),
        (base, vec![0, 1]),
        (base + 2, vec![2, 3]),
    ])
    .unwrap();
    assert_eq!(
        s.mapped_ranges(0..s.len()).unwrap(),
        [base..base + 4, base + 8..base + 9]
    );
    assert_eq!(
        s.window(base - 1..base + 5).unwrap(),
        [None, Some(0), Some(1), Some(2), Some(3), None]
    );
    assert_eq!(s.preview(base + 1, 24).unwrap(), [1, 2, 3]);
    assert!(s.preview(base - 1, 24).unwrap().is_empty());
    assert!(s.slice(base..base + 9).is_err());
    assert!(Snapshot::from_regions(vec![(5, vec![0, 1]), (6, vec![1, 2])]).is_err());
    assert!(Snapshot::from_regions(vec![(u64::MAX, vec![0])]).is_err());
}
