use hexaforge_core::Snapshot;
use hexaforge_search::scan;

#[test]
fn matches_across_blocks_and_overlaps() {
    let boundary = 1024 * 1024;
    let mut data = vec![0; boundary + 3];
    data[boundary - 2..].fill(42);
    let s = Snapshot::bytes(data);
    let hits = scan(&s, 0..s.len(), &[42; 3], |_, _| true).unwrap();
    assert_eq!(
        (0..hits.len())
            .map(|i| hits.get(i).unwrap())
            .collect::<Vec<_>>(),
        [1048574, 1048575, 1048576]
    );
    assert_eq!(
        scan(&s, 1048575..1048578, &[42; 3], |_, _| true)
            .unwrap()
            .get(0),
        Some(1048575)
    );
    assert!(scan(&s, 0..s.len(), b"xyz", |pos, _| pos == 0).is_err());
    assert!(scan(&s, 0..s.len(), b"", |_, _| true).is_err());
}

#[test]
fn periodic_needles_and_partial_pages_match_naive_search() {
    let mut data = b"abcabcabxababababaaabaaba".repeat(9000);
    data[65511..66000].fill(b'a');
    let source = Snapshot::bytes(data.clone());
    for needle in [
        "a",
        "ab",
        "aba",
        "ababab",
        "abcabcab",
        "aaaaaaaa",
        "aaabaaba",
        "xabab",
        "xyz",
        "cabcabcabc",
    ] {
        let expected = data[9..data.len() - 11]
            .windows(needle.len())
            .enumerate()
            .filter(|(_, window)| *window == needle.as_bytes())
            .map(|(i, _)| (i + 9) as u64)
            .collect::<Vec<_>>();
        let hits = scan(&source, 9..source.len() - 11, needle.as_bytes(), |_, _| {
            true
        })
        .unwrap();
        assert_eq!(hits.len(), expected.len() as u64, "{needle}");
        assert!(
            expected
                .iter()
                .enumerate()
                .all(|(i, &pos)| hits.get(i as u64) == Some(pos)),
            "{needle}"
        );
    }
}

#[test]
fn no_result_cap_on_overlaps_at_block_boundaries() {
    let size = (1 << 21) + 23;
    let source = Snapshot::bytes(vec![0; size]);
    let hits = scan(&source, 0..source.len(), &[0; 7], |_, _| true).unwrap();
    assert_eq!(hits.len(), source.len() - 6);
    assert_eq!(hits.get(100_000), Some(100_000));
    assert_eq!(hits.get(hits.len() - 1), Some(source.len() - 7));
}

#[test]
fn search_skips_holes_and_does_not_span_disjoint_runs() {
    let base = 1u64 << 40;
    let s = Snapshot::from_regions(vec![
        (1, vec![1, 2]),
        (base, vec![3, 1]),
        (base + 2, vec![2, 3]),
    ])
    .unwrap();
    let hits = scan(&s, 0..s.len(), &[1, 2, 3], |n, total| {
        assert!(n <= total);
        assert_eq!(total, 6);
        true
    })
    .unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits.get(0), Some(base + 1));
    assert!(scan(&s, 0..s.len(), &[0], |_, _| true).unwrap().is_empty());
}

#[test]
fn masked_nibbles_overlap_cross_blocks_and_obey_physical_alignment() {
    use hexaforge_search::scan_masked;
    let base = (1 << 20) - 2;
    let mut data = vec![0; base + 22];
    for start in [base, base + 5, base + 14] {
        data[start..start + 5].copy_from_slice(&[0xDE, 0xAD, 0, 0x9F, 0x38]);
    }
    let s = Snapshot::bytes(data);
    let scan = |a| {
        scan_masked(
            &s,
            1..s.len(),
            &[0xDE, 0xAD, 0, 0x0F, 0x30],
            &[255, 255, 0, 15, 240],
            a,
            |_, _| true,
        )
        .unwrap()
    };
    let h = scan(1);
    assert_eq!(h.len(), 3);
    assert_eq!(h.get(0), Some(base as u64));
    let h = scan(4);
    assert_eq!(h.len(), 1);
    assert_eq!(h.get(0), Some(base as u64 + 14));
    let s = Snapshot::bytes(vec![0x31; 100_000]);
    let h = scan_masked(&s, 0..s.len(), &[0x30, 1], &[240, 15], 2, |_, _| true).unwrap();
    assert_eq!(h.len(), 50_000);
    assert_eq!(h.get(h.len() - 1), Some(99998));
}
#[test]
fn masked_gaps_and_empty_masks() {
    use hexaforge_search::scan_masked;
    let s = Snapshot::from_regions(vec![(10, vec![1, 2, 3]), (100, vec![1, 2])]).unwrap();
    let h = scan_masked(&s, 0..s.len(), &[0, 0], &[0, 0], 1, |_, _| true).unwrap();
    assert_eq!(h.len(), 3);
    assert_eq!(h.get(2), Some(100));
    assert!(scan_masked(&s, 0..s.len(), &[0], &[], 1, |_, _| true).is_err());
    assert!(scan_masked(&s, 0..s.len(), &[0], &[0], 0, |_, _| true).is_err());
}

#[test]
fn different_byte_forward_reverse_and_bounds() -> std::io::Result<()> {
    use hexaforge_search::different;
    let mut values = vec![9; 2_100_000];
    values[0] = 1;
    values[2_099_999] = 2;
    let s = Snapshot::bytes(values);
    assert_eq!(different(&s, 1, false, |_, _| true)?, Some(2_099_999));
    assert_eq!(different(&s, 2_099_998, true, |_, _| true)?, Some(0));
    assert_eq!(different(&s, s.len(), true, |_, _| true)?, Some(2_099_998));
    assert!(different(&s, 1, false, |_, _| false).is_err());
    let s = Snapshot::from_regions(vec![(0, vec![1, 1]), (4, vec![2, 2])])?;
    assert_eq!(different(&s, 0, false, |_, _| true)?, None);
    assert!(different(&s, 3, true, |_, _| true).is_err());
    Ok(())
}

#[test]
fn limited_and_count_only_keep_exact_totals_for_all_match_types() -> std::io::Result<()> {
    use hexaforge_search::{Options, scan_by, scan_masked};
    let mut bytes = vec![0; 1 << 20];
    bytes.extend((0..150_000).map(|i| if i % 3 == 0 || i % 11 == 0 { 0 } else { 58 }));
    let source = Snapshot::bytes(bytes);
    for limit in [0, 1, 7, 1 << 20, (1 << 20) + 37] {
        let opt = Options {
            alignment: 1,
            whole_word: None,
            limit: Some(limit),
        };
        for mask in [255, 240, 0] {
            let scan =
                |opts| scan_masked(&source, 0..source.len(), &[0], &[mask], opts, |_, _| true);
            let all = scan(Options { limit: None, ..opt })?;
            let result = scan(opt)?;
            assert_eq!(all.len(), result.total());
            assert_eq!(result.len(), limit);
            assert_eq!(result.get(limit), None);
            if limit != 0 {
                assert_eq!(result.get(limit - 1), all.get(limit - 1));
                assert_eq!(
                    result.predecessor(source.len()),
                    Some((limit - 1, all.get(limit - 1).unwrap()))
                );
            }
        }
        let aligned = scan_by(
            &source,
            0..source.len(),
            1,
            Options {
                alignment: 8,
                ..opt
            },
            |_| true,
            |_, _| true,
        )?;
        assert_eq!(aligned.total(), source.len().div_ceil(8));
        assert_eq!(aligned.len(), limit.min(aligned.total()));
    }
    Ok(())
}

#[test]
fn whole_words_look_across_selections_blocks_and_surrogate_pairs() -> std::io::Result<()> {
    use hexaforge_core::charset::Page;
    use hexaforge_search::{Encoding::*, Options, scan_masked};
    for encoding in [
        Utf8,
        Utf16Le,
        Utf16Be,
        Latin1,
        Legacy(Page::Ebcdic),
        Legacy(Page::Ansi),
        Legacy(Page::ShiftJis),
        Legacy(Page::EucJp),
    ] {
        let encode = |s: &str| -> Vec<u8> {
            match encoding {
                Utf8 => s.as_bytes().to_vec(),
                Utf16Le => s.encode_utf16().flat_map(u16::to_le_bytes).collect(),
                Utf16Be => s.encode_utf16().flat_map(u16::to_be_bytes).collect(),
                Latin1 => s.chars().map(|c| c as u8).collect(),
                Legacy(page) => s
                    .chars()
                    .flat_map(|c| {
                        let mut b = [0; 4];
                        let n = page.encode(c, &mut b).unwrap();
                        b[..n].to_vec()
                    })
                    .collect(),
            }
        };
        let letter = match encoding {
            Legacy(page) if page.multibyte() => "語",
            Latin1 | Legacy(_) => "é",
            _ => "𐐀",
        };
        let pattern = encode("mot");
        let text = format!("{letter}mot mot3 _mot mot{letter} (mot) mot");
        let mut bytes = vec![0; (1 << 20) - encode(letter).len()];
        bytes.extend(encode(&text));
        let source = Snapshot::bytes(bytes);
        let width = pattern.len() as u64;
        let search = |r| {
            scan_masked(
                &source,
                r,
                &pattern,
                &vec![255; pattern.len()],
                Options {
                    whole_word: Some(encoding),
                    ..1.into()
                },
                |_, _| true,
            )
        };
        let result = search(0..source.len())?;
        assert_eq!(result.total(), 2, "{encoding:?}");
        assert_eq!(result.get(1), Some(source.len() - width));
        assert!(search((1 << 20)..(1 << 20) + width)?.is_empty());
    }
    Ok(())
}
