use hexaforge_core::{
    Access, Document, Snapshot, recovery,
    scratch::{Cache, Input},
};
use std::{fs, io};
#[test]
fn sparse_repeat_crosses_four_gibibytes_and_roundtrips_in_a_small_journal() -> io::Result<()> {
    let len = (5u64 << 30) + 1;
    let mut doc = Document::default();
    let pattern = vec![0xAA, 0xBB, 0xCC];
    doc.replace_snapshot(0..0, Snapshot::repeated(pattern.clone(), len)?, "Insertion")?;
    let pos = (1u64 << 32) + 11;
    doc.replace(pos..pos + 1, vec![42], "Collage")?;
    let mut expected: Vec<_> = (pos - 10..pos + 17)
        .map(|i| pattern[(i % 3) as usize])
        .collect();
    expected[10] = 42;
    assert_eq!(doc.snapshot().slice(pos - 10..pos + 17)?, expected);
    let mut file = tempfile::tempfile()?;
    doc.recovery_plan("Exemple".into(), pos, false)?
        .write(&mut file, 1024, |_, _| true)?;
    assert!(file.metadata()?.len() < 1024);
    let (_, mut copy) = recovery::restore(&mut file, |_, _| true)?;
    assert_eq!(copy.len(), len);
    assert_eq!(copy.snapshot().slice(pos - 10..pos + 17)?, expected);
    copy.undo();
    assert_eq!(
        copy.snapshot().slice(len - 1..len)?,
        [pattern[((len - 1) % 3) as usize]]
    );
    copy.undo();
    assert!(!copy.dirty());
    Ok(())
}
#[test]
fn cache_budget_applies_across_staged_edits_and_releases_when_history_is_dropped() -> io::Result<()>
{
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("input.bin");
    fs::write(&path, b"12345678")?;
    let cache = Cache::default();
    let stage = || cache.stage(Input::File(&path), 12, Some(dir.path()), |_, _| true);
    let one = stage()?;
    let two = stage()?;
    assert_eq!(cache.used(), 8);
    fs::write(&path, b"changed")?;
    let mut doc = Document::default();
    doc.replace_snapshot(0..0, one, "Insertion de fichier")?;
    doc.replace_snapshot(8..8, two, "Insertion de fichier")?;
    assert_eq!(doc.snapshot().slice(0..16)?, b"1234567812345678");
    doc.restore(0)?;
    assert_eq!(cache.used(), 8);
    doc.replace(0..0, vec![3], "Collage")?;
    assert_eq!(cache.used(), 0);
    assert_eq!(
        cache
            .stage(Input::Random(512), 0, Some(dir.path()), |_, _| true)?
            .len(),
        512
    );
    assert!(
        cache
            .stage(Input::Random(12), 64, None, |_, _| false)
            .is_err()
    );
    assert_eq!(cache.used(), 0);
    Ok(())
}
#[test]
fn invalid_ranges_are_rejected_without_state_change() -> io::Result<()> {
    let mut doc = Document::from_bytes(vec![0; 4], Access::FixedSize);
    assert!(
        doc.replace_snapshot(0..0, Snapshot::repeated(vec![4], 3)?, "Insertion")
            .is_err()
    );
    assert!(Snapshot::repeated(Vec::new(), 1).is_err());
    assert!(
        doc.replace_snapshot(
            0..4,
            Snapshot::from_regions(vec![(2, vec![1, 2])])?,
            "Remplissage"
        )
        .is_err()
    );
    assert!(!doc.dirty());
    doc.replace_snapshot(0..4, Snapshot::repeated(vec![1, 2, 3], 4)?, "Remplissage")?;
    assert_eq!(doc.snapshot().slice(0..4)?, [1, 2, 3, 1]);
    Ok(())
}
