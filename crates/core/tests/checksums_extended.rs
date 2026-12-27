use hexaforge_core::{
    Snapshot,
    checksum::{Algorithm, BUFFERED_LIMIT, Extra, Parameters, Value, calculate, calculate_with},
};
use std::{io, ops::Range};

fn all(source: &Snapshot, excluded: &[Range<u64>]) -> io::Result<Vec<Value>> {
    let algorithms = Extra::ALL
        .iter()
        .copied()
        .map(Algorithm::Extra)
        .collect::<Vec<_>>();
    let params = Parameters {
        hmac: Some(b"test"),
        ..Default::default()
    };
    Ok(calculate_with(
        source,
        0..source.len(),
        excluded,
        &algorithms,
        params,
        &mut |_, _| true,
    )?
    .values)
}

// Reference results for empty input and the ASCII bytes 123456789 from
// HashLibPlus.Tests at 47716e7. BLAKE2 and HMAC use Python hashlib/hmac.
#[test]
fn all_compatibility_and_keyed_methods_match_reference_outputs() -> io::Result<()> {
    let rows = include_str!("checksums.tsv").lines().collect::<Vec<_>>();
    assert_eq!(rows.len(), Extra::ALL.len());
    let mut mismatches = Vec::new();
    for (column, input) in [b"".as_slice(), b"123456789"].into_iter().enumerate() {
        let values = all(&Snapshot::bytes(input.to_vec()), &[])?;
        assert_eq!(values.len(), rows.len());
        for ((method, line), value) in Extra::ALL.iter().zip(&rows).zip(values) {
            let fields = line.split('\t').collect::<Vec<_>>();
            assert_eq!(fields[0], method.name());
            if !value.format(false).eq_ignore_ascii_case(fields[column + 1]) {
                mismatches.push((fields[0], column, value.format(false), fields[column + 1]));
            }
        }
    }
    assert!(mismatches.is_empty(), "{mismatches:#?}");
    Ok(())
}

#[test]
fn exclusions_and_read_boundaries_are_invisible_to_each_algorithm() -> io::Result<()> {
    let input = (0..300_000).map(|i| (i % 251) as u8).collect::<Vec<_>>();
    let mut merged = input.clone();
    merged.drain(131_067..131_089);
    merged.drain(3..19);
    assert_eq!(
        all(&Snapshot::bytes(input), &[3..19, 131_067..131_089])?,
        all(&Snapshot::bytes(merged), &[])?
    );
    Ok(())
}

#[test]
fn buffered_methods_use_included_size_and_hmac_requires_an_explicit_key() -> io::Result<()> {
    let source = Snapshot::repeated(vec![5], BUFFERED_LIMIT + 3)?;
    for method in Extra::ALL.iter().filter(|v| v.buffered()) {
        let algos = &[Algorithm::Extra(*method)];
        let result = calculate(&source, 0..source.len(), &[], algos, &mut |_, _| panic!());
        assert!(result.unwrap_err().to_string().contains(method.name()));
        let report = calculate(
            &source,
            0..source.len(),
            std::slice::from_ref(&(0..BUFFERED_LIMIT)),
            algos,
            &mut |_, _| true,
        )?;
        assert_eq!(report.bytes, 3);
    }
    assert!(
        calculate(
            &source,
            0..8,
            &[],
            &[Algorithm::Extra(Extra::HmacSha256)],
            &mut |_, _| true
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn custom_seeds_and_keys_change_only_their_own_results() -> io::Result<()> {
    let data = Snapshot::bytes(b"HexaForge".to_vec());
    let algos = Extra::ALL
        .iter()
        .copied()
        .map(Algorithm::Extra)
        .collect::<Vec<_>>();
    let run = |p| calculate_with(&data, 0..data.len(), &[], &algos, p, &mut |_, _| true);
    let initial = run(Parameters {
        hmac: Some(b"test"),
        ..Default::default()
    })?;
    let custom = run(Parameters {
        hmac: Some(b"other"),
        sip: Some(&[42; 16]),
        seed: 134,
    })?;
    for ((a, b), method) in initial.values.iter().zip(custom.values).zip(Extra::ALL) {
        assert_eq!(
            *a != b,
            method.seeded() || method.sip() || method.hmac(),
            "{}",
            method.name()
        );
    }
    Ok(())
}
