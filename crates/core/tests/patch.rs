use hexaforge_core::{
    Access, Document, Snapshot,
    patch::{self, Format, Plan},
};
use std::io;

fn decode(a: &Snapshot, bytes: &[u8]) -> io::Result<Plan> {
    Plan::decode(a, &Snapshot::bytes(bytes.to_vec()), &mut |_, _| true)
}
fn encode(f: Format, src: &Snapshot, dst: &Snapshot) -> io::Result<Vec<u8>> {
    let mut out = vec![];
    let mut progress = 0;
    patch::encode(f, src, dst, &mut out, &mut |n, total| {
        assert!(n >= progress && n <= total);
        progress = n;
        true
    })?;
    Ok(out)
}

#[test]
fn literal_rle_overlap_and_truncation_are_one_edit() -> io::Result<()> {
    let mut d = Document::from_bytes(b"0123456789".to_vec(), Access::Resizable);
    let bytes = b"PATCH\0\0\x01\0\x03ABC\0\0\x03\0\0\0\x04!EOF\0\0\x08";
    let p = decode(d.snapshot(), bytes)?;
    assert_eq!(p.records(), 2);
    assert_eq!(p.ranges(), [1..7, 8..10]);
    assert_eq!(p.result().slice(0..8)?, b"0AB!!!!7");
    assert_eq!(d.len(), 10);
    p.apply(&mut d)?;
    assert_eq!(d.snapshot().slice(0..8)?, b"0AB!!!!7");
    assert_eq!(d.history_index(), 1);
    d.undo();
    assert_eq!(d.snapshot().slice(0..10)?, b"0123456789");
    d.redo();
    assert_eq!(d.snapshot().slice(0..8)?, b"0AB!!!!7");
    Ok(())
}
#[test]
fn reads_final_32_bit_address_without_allocating_gigabytes() -> io::Result<()> {
    let mut d = Document::default();
    let plan = decode(d.snapshot(), b"IPS32\xFF\xFF\xFF\xFF\0\x01ZEEOF")?;
    plan.apply(&mut d)?;
    assert_eq!(d.len(), 1u64 << 32);
    assert_eq!(d.snapshot().slice(d.len() - 2..d.len())?, b"\x00Z");
    d.undo();
    assert!(d.is_empty());
    assert!(decode(d.snapshot(), b"IPS32\xFF\xFF\xFF\xFF\0\x02ZQEEOF").is_err());
    Ok(())
}
#[test]
fn round_trips_empty_long_repeats_and_random_literal_records() -> io::Result<()> {
    for f in [Format::Ips, Format::Ips32] {
        let cases = [
            (vec![], vec![]),
            (vec![], vec![3; 140_000]),
            (vec![7; 22], vec![]),
            (vec![8; 120_000], (0..140_123).map(|v| v as u8).collect()),
            (vec![0; 25], vec![0; 13]),
            (vec![0; 13], vec![0; 25]),
            (b"A22AAxx77YY".to_vec(), b"A11AAxx88CC".to_vec()),
        ];
        for (src, dst) in cases {
            let mut d = Document::from_bytes(src.clone(), Access::Resizable);
            let bytes = encode(f, d.snapshot(), &Snapshot::bytes(dst.clone()))?;
            if dst.len() == 140_000 {
                assert!(bytes.len() < 50);
            }
            let p = decode(d.snapshot(), &bytes)?;
            assert_eq!(p.format(), Some(f));
            p.apply(&mut d)?;
            assert_eq!(d.snapshot().slice(0..d.len())?, dst);
            d.undo();
            assert_eq!(d.snapshot().slice(0..d.len())?, src);
        }
    }
    Ok(())
}
#[test]
fn reserved_eof_address_and_block_boundary_are_unambiguous() -> io::Result<()> {
    let at = 0x454F46;
    for start in [at, at - 65535] {
        let a = Snapshot::repeated(vec![0], at + 5)?;
        let b = Snapshot::repeated(vec![0], start)?
            .concat(&Snapshot::repeated(vec![1], at + 5 - start)?)?;
        let bytes = encode(Format::Ips, &a, &b)?;
        let p = decode(&a, &bytes)?;
        assert_eq!(p.result().slice(at - 1..at + 5)?, b.slice(at - 1..at + 5)?);
    }
    Ok(())
}
#[test]
fn rejects_partial_records_missing_terminator_garbage_and_stale_preview() -> io::Result<()> {
    let mut doc = Document::from_bytes(b"test".to_vec(), Access::Resizable);
    let valid = b"IPS32\0\0\0\x01\0\x03XYZEEOF";
    for n in 0..valid.len() {
        assert!(decode(doc.snapshot(), &valid[..n]).is_err());
    }
    for bad in [
        &b"ERRORone"[..],
        b"PATCHEOF!",
        b"PATCHEOFaaaa",
        b"PATCH\0\0\0\0\0\0\0XEOF",
        b"PATCH\xFF\xFF\xFF\0\x02XYEOF",
    ] {
        assert!(decode(doc.snapshot(), bad).is_err());
    }
    let p = decode(doc.snapshot(), valid)?;
    doc.set_locked(true);
    assert!(p.apply(&mut doc).is_err());
    doc.set_locked(false);
    doc.replace(0..1, vec![4], "Édition")?;
    assert!(p.apply(&mut doc).is_err());
    assert_eq!(doc.history_index(), 1);
    assert!(
        patch::encode(
            Format::Ips,
            doc.snapshot(),
            &Snapshot::repeated(vec![0], (1 << 24) + 1)?,
            &mut Vec::new(),
            &mut |_, _| true
        )
        .is_err()
    );
    Ok(())
}
#[test]
fn modified_file_exact_spans_across_pages_undo_and_cancellation() -> io::Result<()> {
    let n = 1 << 20;
    let base = vec![b'a'; n + 8];
    let mut raw = base.clone();
    raw[4] = 7;
    raw[n - 2..n + 5].fill(42);
    let mut doc = Document::from_bytes(base.clone(), Access::FixedSize);
    let modified = Snapshot::bytes(raw.clone());
    let p = Plan::modified(doc.snapshot(), &modified, &mut |_, _| true)?;
    assert_eq!(p.ranges(), [4..5, n as u64 - 2..n as u64 + 5]);
    p.apply(&mut doc)?;
    assert_eq!(doc.snapshot().slice(0..doc.len())?, raw);
    doc.undo();
    assert_eq!(doc.snapshot().slice(0..doc.len())?, base);
    assert!(Plan::modified(doc.snapshot(), &Snapshot::default(), &mut |_, _| true).is_err());
    assert!(Plan::modified(doc.snapshot(), &modified, &mut |n, _| n == 0).is_err());
    assert!(
        Plan::decode(
            doc.snapshot(),
            &Snapshot::bytes(b"PATCHEOF".to_vec()),
            &mut |_, _| false
        )
        .is_err()
    );
    Ok(())
}
