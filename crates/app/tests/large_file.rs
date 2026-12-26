use hexaforge_core::Document;
use hexaforge_editor::{Cursor, inspector::Kind};
use hexaforge_search::scan;
use std::{
    fs::File,
    io::{Seek, SeekFrom, Write},
};

#[test]
#[ignore = "reads a 5 GiB sparse file and writes a sparse copy"]
fn five_gib_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let (src, dst) = (dir.path().join("image"), dir.path().join("copy"));
    const SIZE: u64 = 5 << 30;
    const OFFSET: u64 = (1 << 32) - 2;
    let mut f = File::create(&src).unwrap();
    f.set_len(SIZE).unwrap();
    f.seek(SeekFrom::Start(OFFSET)).unwrap();
    f.write_all(&[0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
    drop(f);
    let mut doc = Document::open(&src).unwrap();
    assert_eq!(doc.len(), SIZE);
    let hits = scan(
        doc.snapshot(),
        0..SIZE,
        &[0xDE, 0xAD, 0xBE, 0xEF],
        |_, _| true,
    )
    .unwrap();
    assert_eq!(hits.len(), 1);
    let found = hits.get(0).unwrap();
    assert_eq!(found, OFFSET);
    let mut cursor = Cursor::default();
    cursor.select(found..found + 4);
    let selected = cursor.selection(doc.len()).unwrap();
    let data = doc.snapshot().slice(selected.clone()).unwrap();
    assert_eq!(Kind::Hex.decode(&data, true).unwrap(), "0xDEADBEEF");
    assert_eq!(Kind::Hex.decode(&data, false).unwrap(), "0xEFBEADDE");
    let new_bytes = Kind::Hex.encode("0x01020304", 4, true).unwrap();
    doc.replace(selected, new_bytes, "Edit").unwrap();
    cursor.go(0, false, doc.len());
    cursor.insert = true;
    cursor.type_text(&mut doc, "07").unwrap();
    cursor.go(SIZE, false, doc.len());
    cursor.delete(&mut doc, false).unwrap();
    for _ in 0..3 {
        doc.undo().unwrap();
    }
    assert!(!doc.dirty());
    doc.redo().unwrap();
    let saved = doc.save_plan(&dst).unwrap().run(|_, _| true).unwrap();
    doc.finish_save(saved);
    let copy = Document::open(&dst).unwrap();
    assert_eq!(copy.len(), SIZE);
    let orig = Document::open(&src).unwrap();
    assert_eq!(
        orig.snapshot().slice(OFFSET..OFFSET + 4).unwrap(),
        [0xDE, 0xAD, 0xBE, 0xEF]
    );
    let mut a = vec![0; 1024 * 1024];
    let mut b = a.clone();
    for pos in (0..SIZE).step_by(a.len()) {
        orig.snapshot().read(pos, &mut a).unwrap();
        copy.snapshot().read(pos, &mut b).unwrap();
        if pos == OFFSET + 2 {
            a[..2].copy_from_slice(&[3, 4]);
        }
        if pos + a.len() as u64 == OFFSET + 2 {
            let n = a.len();
            a[n - 2..].copy_from_slice(&[1, 2]);
        }
        assert!(a == b, "different block at {pos}");
    }
}

#[test]
#[ignore = "scans all zeroes in a 5 GiB sparse file"]
fn five_gib_of_matches() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("zeros");
    let file = File::create(&path).unwrap();
    file.set_len(5 << 30).unwrap();
    drop(file);
    let doc = Document::open(&path).unwrap();
    let hits = scan(doc.snapshot(), 0..doc.len(), &[0], |_, _| true).unwrap();
    assert_eq!(hits.len(), 5 << 30);
    assert_eq!(hits.get((1 << 32) + 7), Some((1 << 32) + 7));
    assert_eq!(
        hits.predecessor(doc.len()),
        Some((doc.len() - 1, doc.len() - 1))
    );
}
