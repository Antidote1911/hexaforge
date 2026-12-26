use hexaforge_core::{
    Document,
    recovery::{inspect, restore},
};
use std::{
    fs::{self, File},
    io::{self, Seek, SeekFrom, Write},
};

fn journal(doc: &Document) -> io::Result<File> {
    let mut file = tempfile::tempfile()?;
    doc.recovery_plan("Exemple".into(), 17, true)?
        .write(&mut file, 1 << 20, |_, _| true)?;
    Ok(file)
}
fn roundtrip(doc: &Document) -> io::Result<Document> {
    let mut file = journal(doc)?;
    let (info, restored) = restore(&mut file, |_, _| true)?;
    assert!(info.big);
    assert_eq!(info.cursor, 17);
    assert_eq!(
        doc.snapshot().slice(0..doc.len())?,
        restored.snapshot().slice(0..restored.len())?
    );
    Ok(restored)
}

#[test]
fn untitled_document_preserves_undo_redo_and_lock() -> io::Result<()> {
    let mut doc = Document::default();
    doc.replace(0..0, b"Hello".to_vec(), "Saisie de texte")?;
    doc.replace(1..3, b"?".to_vec(), "Collage")?;
    doc.replace(0..1, vec![], "Suppression")?;
    doc.undo();
    doc.set_locked(true);
    let mut d = roundtrip(&doc)?;
    assert!(d.locked() && d.path().is_none());
    d.set_locked(false);
    assert_eq!(d.history_index(), 2);
    assert_eq!(d.redo().unwrap().label, "Suppression");
    assert_eq!(d.snapshot().slice(0..3)?, b"?lo");
    d.restore(0)?;
    assert!(d.is_empty() && !d.dirty());
    Ok(())
}
#[test]
fn large_disk_base_is_not_copied_and_changed_sources_are_detected() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("disk.bin");
    let size = 5u64 << 30;
    File::create(&path)?.set_len(size)?;
    let mut doc = Document::open(&path)?;
    doc.replace(size - 1..size, b"end".to_vec(), "Saisie de texte")?;
    let mut file = journal(&doc)?;
    assert!(file.metadata()?.len() < 1024);
    let (_, mut restored) = restore(&mut file, |_, _| true)?;
    assert_eq!(restored.snapshot().slice(size - 2..size + 2)?, b"\0end");
    restored.undo();
    assert!(!restored.dirty());
    fs::write(&path, b"external")?;
    assert!(inspect(&mut file)?.changed());
    assert!(restore(&mut file, |_, _| true).is_err());
    assert!(journal(&doc).is_err());
    assert_eq!(fs::read(path)?, b"external");
    Ok(())
}
#[test]
fn rewinding_before_the_checkpoint_then_branching_survives_repeated_recovery() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("disk.bin");
    fs::write(&path, b"abcde")?;
    let mut doc = Document::open(&path)?;
    doc.replace(1..2, b"new".to_vec(), "Collage")?;
    doc.replace(0..2, vec![], "Suppression")?;
    let saved = doc.save_plan(&path)?.run(|_, _| true)?;
    doc.finish_save(saved);
    doc.undo();
    let mut earlier = roundtrip(&doc)?;
    earlier.redo();
    assert!(!earlier.dirty());
    doc.undo();
    doc.replace(2..3, b"X".to_vec(), "Collage")?;
    let mut restored = roundtrip(&doc)?;
    restored.undo();
    assert!(restored.dirty());
    assert_eq!(restored.snapshot().slice(0..5)?, b"abcde");
    restored.replace(0..1, b"second".to_vec(), "Collage")?;
    let mut twice = roundtrip(&restored)?;
    twice.undo();
    assert_eq!(twice.snapshot().slice(0..5)?, b"abcde");
    assert_eq!(fs::read(path)?, b"ewcde");
    Ok(())
}
#[test]
fn refuses_damaged_truncated_cancelled_and_oversized_journals() -> io::Result<()> {
    let mut doc = Document::default();
    doc.replace(0..0, vec![4; 500_000], "Collage")?;
    let mut file = journal(&doc)?;
    file.seek(SeekFrom::End(-10))?;
    file.write_all(&[0xAA])?;
    assert!(restore(&mut file, |_, _| true).is_err());
    file.set_len(11)?;
    assert!(restore(&mut file, |_, _| true).is_err());
    let plan = || doc.recovery_plan("X".into(), 0, false);
    assert!(plan()?.write(&mut file, 128, |_, _| true).is_err());
    let e = plan()?
        .write(&mut file, 1 << 20, |n, _| n < 500)
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::Interrupted);
    Ok(())
}
