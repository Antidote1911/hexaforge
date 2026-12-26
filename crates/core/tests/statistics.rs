use hexaforge_core::{
    Snapshot,
    statistics::{
        Statistics,
        histogram::{Kind, Settings},
        profile::{Category, Turn},
    },
};
use std::io;

fn stats(s: &Snapshot, config: Settings) -> io::Result<Statistics> {
    Statistics::read_with(s, 0..s.len(), 32, 128, config, |_, _| true)
}

#[test]
fn integer_classes_use_inclusive_bounds_and_exact_large_values() -> io::Result<()> {
    let source = Snapshot::bytes(
        (u64::MAX - 9..=u64::MAX)
            .flat_map(u64::to_be_bytes)
            .collect(),
    );
    let settings = Settings {
        kind: Kind::U64,
        big: true,
        bins: 3,
        low: (u64::MAX - 6).to_string(),
        high: "0xffffffffffffffff".into(),
    };
    let s = stats(&source, settings)?;
    let h = s.histogram.unwrap();
    assert_eq!(h.counts, [3, 2, 2]);
    assert_eq!(h.first, [Some(24), Some(48), Some(64)]);
    assert_eq!(h.outside, 3);
    assert_eq!(h.labels[2], "18446744073709551614 … 18446744073709551615");
    let source = Snapshot::bytes(
        [i64::MIN, -1, 0, i64::MAX]
            .into_iter()
            .flat_map(i64::to_le_bytes)
            .collect(),
    );
    let h = stats(
        &source,
        Settings {
            bins: 2,
            ..Settings::new(Kind::I64, false)
        },
    )?
    .histogram
    .unwrap();
    assert_eq!(h.counts, [2, 2]);
    Ok(())
}

#[test]
fn floats_count_endpoints_and_report_invalid_values() -> io::Result<()> {
    let source = Snapshot::bytes(
        [-1.0f32, 0., 0.5, 1., 2., f32::NAN, f32::INFINITY]
            .into_iter()
            .flat_map(f32::to_be_bytes)
            .collect(),
    );
    let h = stats(
        &source,
        Settings {
            bins: 4,
            ..Settings::new(Kind::F32, true)
        },
    )?
    .histogram
    .unwrap();
    assert_eq!(h.counts, [1, 0, 1, 2]);
    assert_eq!((h.accepted, h.non_finite, h.outside), (4, 2, 1));
    let source = Snapshot::bytes(
        [-f64::MAX, 0., f64::MAX]
            .into_iter()
            .flat_map(f64::to_le_bytes)
            .collect(),
    );
    let h = stats(
        &source,
        Settings {
            bins: 2,
            low: (-f64::MAX).to_string(),
            high: f64::MAX.to_string(),
            ..Settings::new(Kind::F64, false)
        },
    )?
    .histogram
    .unwrap();
    assert_eq!(h.counts, [1, 2]);
    Ok(())
}

#[test]
fn word_alignment_restarts_at_selection_and_each_mapped_region() -> io::Result<()> {
    let start = 1u64 << 54;
    let s = Snapshot::from_regions(vec![(0, vec![0, 255, 255, 1]), (start, vec![2, 0, 0])])?;
    let cfg = Settings {
        bins: 4,
        low: "-2".into(),
        high: "4".into(),
        ..Settings::new(Kind::I16, false)
    };
    let stats = Statistics::read_with(&s, 1..s.len(), 1, 50, cfg, |_, _| true)?;
    assert_eq!(stats.total, 6);
    let h = stats.histogram.unwrap();
    assert_eq!(h.first, [Some(1), None, Some(start), None]);
    assert_eq!(h.trailing_bytes, 2);
    let mut bytes = vec![0; 1 << 20];
    bytes.extend_from_slice(&u32::MAX.to_le_bytes());
    let s = Snapshot::bytes(bytes);
    let h = Statistics::read_with(
        &s,
        0..s.len(),
        3,
        500,
        Settings::new(Kind::U32, true),
        |_, _| true,
    )?
    .histogram
    .unwrap();
    assert_eq!(h.first[255], Some(1 << 20));
    assert_eq!(h.accepted, (1 << 18) + 1);
    Ok(())
}

#[test]
fn invalid_histogram_settings_are_rejected_before_analysis() {
    for (low, high, bins) in [
        ("-1", "1", 2),
        ("2", "1", 1),
        ("0", "3", 5),
        ("0", "256", 1),
        ("0", "1", 0),
        ("1", "1", 4097),
    ] {
        assert!(
            Settings {
                bins,
                low: low.into(),
                high: high.into(),
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }
    for high in ["NaN", "inf", "0", "-5", "1e-323"] {
        assert!(
            Settings {
                low: "0".into(),
                high: high.into(),
                ..Settings::new(Kind::F64, false)
            }
            .validate()
            .is_err()
        );
    }
}

#[test]
fn byte_categories_and_turns_respect_plateaus_and_gaps() -> io::Result<()> {
    let s = stats(&Snapshot::bytes((0..=255).collect()), Settings::default())?;
    assert_eq!(s.profile.printable, 95);
    assert_eq!(s.profile.counts, [1, 32, 1, 10, 52, 32, 128]);
    assert_eq!(Category::of(127), Category::Control);
    assert!(s.profile.turns.is_empty());
    let s = Snapshot::from_regions(vec![
        (0, vec![0, 0, 0, 1, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0]),
        (90, vec![1, 0]),
    ])?;
    let result = Statistics::read(&s, 0..s.len(), 2, 20, |_, _| true)?;
    assert_eq!((result.profile.min, result.profile.max), (0, 1));
    assert_eq!(
        result.profile.turns,
        [
            Turn {
                index: 2,
                peak: true
            },
            Turn {
                index: 4,
                peak: false
            },
            Turn {
                index: 5,
                peak: true
            }
        ]
    );
    Ok(())
}

#[test]
fn relationship_maps_keep_real_pairs_and_absolute_offsets_across_gaps() -> io::Result<()> {
    use hexaforge_core::statistics::relations::Relations;
    let base = 1u64 << 55;
    let source = Snapshot::from_regions(vec![(0, vec![42, 1, 2]), (base, vec![3, 4, 0xff])])?;
    let maps = Relations::read(&source, 1..base + 2, 0, |_, _| true)?;
    assert_eq!((maps.sampled, maps.pair_count), (4, 2));
    assert_eq!(maps.pairs[2 * 256 + 1].first, 1);
    assert_eq!(maps.pairs[3 * 256 + 2].count, 0);
    assert_eq!(maps.pairs[4 * 256 + 3].first, base);
    assert_eq!(maps.pairs[255 * 256 + 4].count, 0);
    assert_eq!(maps.layers[192 * 256 + 4].first, base + 1);
    assert!(Relations::read(&source, 3..base, 0, |_, _| true).is_err());
    Ok(())
}

#[test]
fn sampling_skips_windows_without_inventing_neighbours() -> io::Result<()> {
    use hexaforge_core::statistics::relations::Relations;
    let source = Snapshot::bytes((0..4000).map(|i| (i % 251) as u8).collect());
    for budget in [1, 255, 256, 257, 800, 1025, 3999, 4000, 4001] {
        let maps = Relations::read(&source, 0..4000, budget, |_, _| true)?;
        assert_eq!(maps.sampled, budget.min(4000));
        assert_eq!(
            maps.layers.iter().map(|c| c.count).sum::<u64>(),
            maps.sampled
        );
        assert!(maps.pair_count == maps.sampled || maps.pair_count + 1 == maps.sampled);
        for (i, c) in maps.pairs.iter().enumerate().filter(|(_, c)| c.count > 0) {
            assert_eq!(i / 256, (i % 256 + 1) % 251);
            assert_eq!(c.first % 251, (i % 256) as u64);
        }
    }
    Ok(())
}

#[test]
fn exhaustive_pairs_cross_buffer_boundaries_and_can_be_cancelled() -> io::Result<()> {
    use hexaforge_core::statistics::relations::Relations;
    let mut bytes = vec![0xFF; 1 << 20];
    bytes.push(0xFE);
    let source = Snapshot::bytes(bytes);
    let full = Relations::read(&source, 0..source.len(), 0, |_, _| true)?;
    assert_eq!(full.pairs[65535].count, (1 << 20) - 1);
    assert_eq!(full.pairs[0xfeff].first, (1 << 20) - 1);
    assert_eq!(full.layers[0xfffe].first, 1 << 20);
    assert_eq!(full.pair_count, 1 << 20);
    let err = Relations::read(&source, 0..source.len(), 0, |done, _| done == 0);
    assert_eq!(err.err().unwrap().kind(), io::ErrorKind::Interrupted);
    Ok(())
}
