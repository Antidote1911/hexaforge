use hexaforge_core::{Access, Document, Snapshot, scratch::Cache};
use hexaforge_search::{Options, Substitutions, scan, scan_masked};
use std::{io, sync::Arc};
fn yes(_: u64, _: u64) -> bool {
    true
}

#[test]
fn ordered_overlap_resize_deletion_and_pins() -> io::Result<()> {
    for backwards in [false, true] {
        for value in [b"".as_slice(), b"X", b"1234"] {
            let mut d = Document::from_bytes(b"aaaaa-aaaaa!".to_vec(), Access::Resizable);
            d.pin(false, 5)?;
            d.pin(true, 11)?;
            let hits = scan(d.snapshot(), 0..d.len(), b"aa", yes)?;
            let plan = Arc::new(Substitutions::plan(
                &hits,
                2,
                value.len() as u64,
                d.len(),
                backwards,
                yes,
            )?);
            assert_eq!(plan.count(), 4);
            let block = plan.prepare(
                d.snapshot(),
                value.to_vec(),
                &Cache::default(),
                0,
                None,
                yes,
            )?;
            let mut segment = value.repeat(2);
            segment.insert(if backwards { 0 } else { segment.len() }, b'a');
            let expected = [segment.as_slice(), b"-", &segment, b"!"].concat();
            d.replace_mapped(plan.range(), block, "Remplacer", Some(plan.clone()))?;
            assert_eq!(d.snapshot().slice(0..d.len())?, expected);
            assert_eq!(d.pins(), [Some(segment.len() as u64), Some(d.len() - 1)]);
            d.pin(false, segment.len() as u64)?;
            d.undo();
            assert_eq!(d.snapshot().slice(0..d.len())?, b"aaaaa-aaaaa!");
            assert_eq!(d.pins(), [Some(5), Some(11)]);
            d.redo();
            assert_eq!(d.snapshot().slice(0..d.len())?, expected);
        }
    }
    Ok(())
}

#[test]
fn dense_bitmap_multiple_pages_and_spill_match_greedy_reference() -> io::Result<()> {
    let data: Vec<_> = (0..180_003)
        .map(|i| {
            if i % 17 == 0 || i % 23 == 0 {
                b'!'
            } else {
                b'a'
            }
        })
        .collect();
    let source = Snapshot::bytes(data.clone());
    let hits = scan(&source, 0..source.len(), b"aaa", yes)?;
    for backwards in [true, false] {
        let plan = Substitutions::plan(&hits, 3, 2, source.len(), backwards, yes)?;
        let mut reference = data.clone();
        if backwards {
            reference.reverse();
        }
        let mut expected = String::from_utf8(reference)
            .unwrap()
            .replace("aaa", "XX")
            .into_bytes();
        if backwards {
            expected.reverse();
        }
        let cache = Cache::default();
        for limit in [0, u64::MAX] {
            let block = plan.prepare(&source, b"XX".to_vec(), &cache, limit, None, yes)?;
            assert_eq!(cache.used(), if limit == 0 { 0 } else { block.len() });
            let actual = source
                .subrange(0..plan.range().start)?
                .concat(&block)?
                .concat(&source.subrange(plan.range().end..source.len())?)?;
            assert_eq!(actual.slice(0..actual.len())?, expected);
            for rank in [0, 20_000, plan.count() - 1] {
                let (old, new) = plan.offsets(rank).unwrap();
                assert_eq!(&data[old as usize..][..3], b"aaa");
                assert_eq!(&expected[new as usize..][..2], b"XX");
            }
        }
        let cancel = plan.prepare(&source, b"XX".to_vec(), &cache, u64::MAX, None, |n, _| {
            n < 4096
        });
        assert!(matches!(cancel,Err(e) if e.kind()==io::ErrorKind::Interrupted));
        assert_eq!(cache.used(), 0);
    }
    Ok(())
}

#[test]
fn huge_runs_and_failures_never_require_full_output_allocation() -> io::Result<()> {
    let n = 5u64 << 30;
    let s = Snapshot::repeated(vec![0], n)?;
    let hits = scan_masked(&s, 0..n, &[0; 2], &[0; 2], 1, yes)?;
    let plan = Substitutions::plan(&hits, 2, 3, n, true, yes)?;
    assert_eq!(plan.count(), n / 2);
    let block = plan.prepare(&s, b"xyz".to_vec(), &Cache::default(), 0, None, yes)?;
    assert_eq!(block.len(), n / 2 * 3);
    assert_eq!(block.slice(block.len() - 6..block.len())?, b"xyzxyz");
    assert!(Substitutions::plan(&hits, 2, u64::MAX, n, true, yes).is_err());
    assert!(Substitutions::plan(&hits, 2, 0, n, true, |_, _| false).is_err());
    let truncated = scan_masked(
        &s,
        0..n,
        &[0],
        &[0],
        Options {
            limit: Some(50),
            ..1.into()
        },
        yes,
    )?;
    assert!(Substitutions::plan(&truncated, 1, 1, n, false, yes).is_err());
    Ok(())
}
