use super::*;
use std::fs;

fn with_rules(text: &str, data: &[u8]) -> io::Result<Report> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("mesures.yar");
    fs::write(&path, text)?;
    let source = Snapshot::bytes(data.to_vec());
    scan::analyze(
        &source,
        0..source.len(),
        &Files {
            rules: vec![path],
            ..Default::default()
        },
        &mut |_, _| true,
    )
}

#[test]
fn distinct_files_and_overlapping_variables_keep_physical_offsets() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let a = dir.path().join("a.yar");
    let b = dir.path().join("b.yara");
    fs::write(
        &a,
        r#"
        rule Header : document {
            meta: description = "Titre"
            strings: $word = "TEMP" $sub = "EMP"
            condition: $word at 0 and $sub
        }
        rule Other { condition: false }
    "#,
    )?;
    fs::write(
        &b,
        r#"rule Header { strings: $last = "!" condition: $last }"#,
    )?;
    let mut files = Files::default();
    files.add(vec![a.clone(), a, b], false)?;
    assert_eq!(files.rules.len(), 2);
    let source = Snapshot::bytes(b"__TEMP TEMP!__".to_vec());
    let report = scan::analyze(&source, 2..12, &files, &mut |_, _| true)?;
    assert_eq!(report.range, 2..12);
    assert_eq!(report.matched(), 2);
    assert_eq!(report.rules.len(), 3);
    let rule = report
        .rules
        .iter()
        .find(|r| r.name == "Header" && r.file == "a.yar")
        .unwrap();
    assert_eq!(rule.tags, "document");
    assert_eq!(rule.description, "Titre");
    assert_eq!(rule.hits.len(), 4);
    assert_eq!(&*rule.hits[0].variable, "$word");
    assert_eq!(rule.hits[0].range, 2..6);
    assert_eq!(report.regions, [2..6, 7..12]);
    assert!(report.overlaps(1..3));
    assert!(!report.overlaps(6..7));
    assert!(!report.overlaps(12..14));
    let mut state = Classification {
        source: Some(source.clone()),
        report: Some(report),
        ..Default::default()
    };
    let mut rows = vec![];
    state.properties(&mut rows);
    assert!(
        rows.iter()
            .any(|(n, v)| *n == "Règles YARA" && v == "2 sur 3")
    );
    state.invalidate(&source);
    assert!(state.report.is_some());
    state.invalidate(&Snapshot::bytes(vec![0]));
    assert!(state.report.is_none());
    assert!(state.highlight(2..3).is_none());
    Ok(())
}

#[test]
fn conditions_without_variables_are_listed_and_includes_are_disabled() -> io::Result<()> {
    let report = with_rules("rule Empty { condition: filesize == 0 }", b"")?;
    assert_eq!(report.matched(), 1);
    assert!(report.regions.is_empty());
    assert!(with_rules("include \"other.yar\"\nrule Test { condition: true }", b"a").is_err());
    let result = with_rules("rule Broken { condition: }", b"test");
    assert!(result.err().unwrap().to_string().contains("mesures.yar"));
    Ok(())
}

#[test]
fn excess_matches_and_holes_never_produce_a_partial_report() -> io::Result<()> {
    let text = r#"rule Data { strings: $a = "aaa" condition: $a }"#;
    let err = with_rules(text, &vec![b'a'; 5000]).err().unwrap();
    assert!(err.to_string().contains("4096"), "{err}");
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("type.yar");
    fs::write(&path, text)?;
    let files = Files {
        rules: vec![path],
        ..Default::default()
    };
    let data = Snapshot::from_regions(vec![(0, vec![1]), (18, b"aaa".to_vec())])?;
    assert!(scan::analyze(&data, 0..21, &files, &mut |_, _| true).is_err());
    let r = scan::analyze(&data, 18..21, &files, &mut |_, _| true)?;
    assert_eq!(r.regions.first(), Some(&(18..21)));
    let large = Snapshot::repeated(vec![5], (64 << 20) + 1)?;
    assert!(scan::analyze(&large, 0..large.len(), &files, &mut |_, _| true).is_err());
    assert_eq!(
        scan::analyze(&data, 18..21, &files, &mut |_, _| false)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::Interrupted
    );
    Ok(())
}

#[test]
fn rejects_fake_magic_and_refuses_oversized_file_lists_atomically() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("wrong.mgc");
    fs::write(&path, b"0 string abc Test")?;
    let mut files = Files::default();
    files.add(vec![path.clone()], true)?;
    assert!(
        files
            .add(
                (0..4).map(|i| dir.path().join(i.to_string())).collect(),
                true
            )
            .is_err()
    );
    assert_eq!(files.magic, [path]);
    let err = scan::analyze(&Snapshot::bytes(vec![1]), 0..1, &files, &mut |_, _| true)
        .err()
        .unwrap();
    assert!(err.to_string().contains("En-tête"));
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn imported_magic_reports_custom_mime_and_extension_from_current_bytes() -> io::Result<()> {
    if !std::path::Path::new("/usr/bin/file").is_file() {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    fs::write(
        dir.path().join("local"),
        "0 string T123 Relevés locaux\n!:mime application/x-test-data\n!:ext mes\n",
    )?;
    let status = std::process::Command::new("/usr/bin/file")
        .current_dir(dir.path())
        .args(["-C", "-m", "local"])
        .status()?;
    assert!(status.success());
    let files = Files {
        magic: vec![dir.path().join("local.mgc")],
        ..Default::default()
    };
    let data = Snapshot::bytes(b"__T123abcdef".to_vec());
    let report = scan::analyze(&data, 2..data.len(), &files, &mut |_, _| true)?;
    assert!(report.bases[0].contains("Relevés locaux"));
    assert!(report.bases[0].contains("application/x-test-data"));
    assert!(report.bases[0].ends_with("mes"));
    Ok(())
}

#[test]
fn bundled_examples_find_riff_and_wave_fields() -> io::Result<()> {
    let report = with_rules(
        include_str!("../../../../../examples/classification/formats.yar"),
        b"RIFF....WAVEfmt ....data",
    )?;
    assert_eq!(report.matched(), 1);
    assert_eq!(report.rules[0].name, "Audio_WAVE");
    assert_eq!(report.rules[0].hits.len(), 4);
    Ok(())
}
