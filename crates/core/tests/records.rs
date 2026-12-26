use hexaforge_core::records::{self, Format, Image};
fn read(s: &str) -> std::io::Result<Image> {
    records::parse(s.as_bytes(), s.len() as u64, |_, _| true)
}
#[test]
fn intel_extended_linear_and_segment_addresses() {
    let mut image = read(
        ":020000040100F9\r\n:0400100000010203E6\n:020000021230BA\n:02000100AA55FE\n:00000001FF\n",
    )
    .unwrap();
    assert_eq!(image.format, Format::Intel);
    assert_eq!(image.byte_count, 6);
    assert_eq!(image.regions, [0x12301..0x12303, 0x1000010..0x1000014]);
    let doc = &mut image.document;
    assert_eq!(doc.snapshot().preview(0x12301, 24).unwrap(), [0xaa, 0x55]);
    assert!(doc.snapshot().slice(0..1).is_err());
    assert!(doc.replace(0x12301..0x12302, vec![3], "Test").is_err());
    assert!(doc.save_plan("unused").is_err());
}
#[test]
fn motorola_relative_order_counts_and_checksums() {
    let image =
        read("S10510000102E7\nS20502000003F5\nS306FF00000004F6\nS5030003F9\nS70500000000FA\n")
            .unwrap();
    assert_eq!(image.format, Format::Motorola);
    assert_eq!(
        image.regions,
        [0x1000..0x1002, 0x20000..0x20001, 0xff000000..0xff000001]
    );
    assert_eq!(
        image.document.snapshot().preview(0xff000000, 8).unwrap(),
        [4]
    );
}
#[test]
fn rejects_bad_checksums_overlaps_lengths_and_invalid_endings() {
    for s in [
        "",
        ":00000001FF",
        ":0400100000010203E7\n:00000001FF",
        ":0400100000010203E6",
        ":0400100000010203E6\n:0400100000010203E6\n:00000001FF",
        "S10510000102E8",
        "S10510000102E7\nS5030003F9",
        "S10510000102E7\n:00000001FF",
        "S10510000102E7\nS9030000FC\nS10510000102E7",
        "S10510000102E7\nS00",
        "S10510000102E7\nS00GG",
        "S10510000102E7\nS0FF",
    ] {
        assert!(read(s).is_err(), "{s:?}");
    }
    assert!(read(&"X".repeat(4096)).is_err());
    assert!(records::parse("data".as_bytes(), 4, |_, _| false).is_err());
}

use hexaforge_core::{
    Snapshot,
    records::{Export, ExportOptions, ImportOptions, Variant},
};
use std::{fs, io, process::Command};

fn exported(source: Snapshot, first: u64, options: ExportOptions) -> io::Result<Vec<u8>> {
    let output = Export::new(source, first, options)?;
    let mut result = Vec::new();
    output.write(&mut result, &mut |_, _| true)?;
    Ok(result)
}

#[test]
fn six_variants_cross_banks_and_roundtrip_in_bytes_and_words() -> io::Result<()> {
    for variant in Variant::ALL {
        let start = match variant {
            Variant::Intel8 | Variant::S19 => 0xff00u64,
            Variant::Intel16 => 0xafffe,
            Variant::S28 => 0x1ffffe,
            _ => 0x89abfffe,
        };
        for words in [false, true] {
            let at = start * if words { 2 } else { 1 };
            let options = ExportOptions {
                variant,
                words,
                width: 16,
                ..Default::default()
            };
            let source =
                Snapshot::from_regions(vec![(0, vec![0, 255, 1, 2, 3, 4, 5]), (56, vec![7; 81])])?;
            let result = exported(source, at, options)?;
            let settings = ImportOptions {
                intel_words: words,
                motorola_words: words,
                ..Default::default()
            };
            let image =
                records::parse_with(result.as_slice(), result.len() as u64, settings, |_, _| {
                    true
                })?;
            assert_eq!(image.regions, [at..at + 7, at + 56..at + 137]);
            assert_eq!(
                image.document.snapshot().slice(at..at + 7)?,
                [0, 255, 1, 2, 3, 4, 5]
            );
            assert_eq!(image.document.snapshot().slice(at + 56..at + 137)?, [7; 81]);
            let rebased = records::parse_with(
                result.as_slice(),
                result.len() as u64,
                ImportOptions {
                    rebase: true,
                    fill: Some(0xab),
                    ..settings
                },
                |_, _| true,
            )?;
            assert_eq!(rebased.base, at);
            assert_eq!(rebased.document.len(), 137);
            assert_eq!(rebased.document.snapshot().slice(7..56)?, [0xab; 49]);
        }
    }
    Ok(())
}

#[test]
fn sparse_address_space_and_limits_are_checked_before_writing() -> io::Result<()> {
    let top = (1u64 << 32) - 1;
    let input = Snapshot::from_regions(vec![(0, vec![42]), (top, vec![0xff])])?;
    let options = ExportOptions::default();
    let sparse = Export::new(input.clone(), 0, options)?;
    assert_eq!(sparse.size(), 2);
    assert!(sparse.preview(4)?.contains(":01FFFF00FF02"));
    let expanded = Export::new(
        input.clone(),
        0,
        ExportOptions {
            fill: Some(0),
            ..options
        },
    )?;
    assert_eq!(expanded.size(), 1 << 32);
    assert!(expanded.preview(3)?.ends_with('…'));
    assert_eq!(
        expanded
            .write(&mut io::sink(), &mut |_, _| false)
            .unwrap_err()
            .kind(),
        io::ErrorKind::Interrupted
    );
    assert!(Export::new(input.clone(), 1, options).is_err());
    assert!(
        Export::new(
            input.clone(),
            0,
            ExportOptions {
                words: true,
                ..options
            }
        )
        .is_err()
    );
    for variant in Variant::ALL {
        let options = ExportOptions { variant, ..options };
        let bits = match variant {
            Variant::S19 | Variant::Intel8 => 16,
            Variant::Intel16 => 20,
            Variant::S28 => 24,
            _ => 32,
        };
        let last = (1u64 << bits) - 1;
        assert!(Export::new(Snapshot::bytes(vec![0]), last, options).is_ok());
        assert!(Export::new(Snapshot::bytes(vec![0, 1]), last, options).is_err());
        assert!(
            Export::new(
                Snapshot::bytes(vec![0]),
                1,
                ExportOptions {
                    words: true,
                    ..options
                }
            )
            .is_err()
        );
    }
    Ok(())
}

#[test]
fn holes_and_record_widths_are_independent_of_region_boundaries() -> io::Result<()> {
    let src = Snapshot::from_regions(vec![
        (0x40, vec![1, 2, 3]),
        (0x46, vec![4, 5]),
        (0x49, vec![6]),
    ])?;
    let bytes = exported(
        src,
        0x10,
        ExportOptions {
            variant: Variant::Intel8,
            fill: Some(0xff),
            width: 8,
            crlf: false,
            ..Default::default()
        },
    )?;
    let s = String::from_utf8(bytes).unwrap();
    assert!(s.starts_with(":08001000010203FFFFFF0405"));
    assert!(s.ends_with(":00000001FF\n"));
    let image = read(&s)?;
    assert_eq!(
        image.document.snapshot().slice(0x10..0x1a)?,
        [1, 2, 3, 255, 255, 255, 4, 5, 255, 6]
    );
    Ok(())
}

#[test]
fn independent_objcopy_reads_all_six_exports_when_available() -> io::Result<()> {
    if Command::new("objcopy").arg("--version").output().is_err() {
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    let original = (0..201).map(|i| (i * 197) as u8).collect::<Vec<_>>();
    for variant in Variant::ALL {
        let options = ExportOptions {
            variant,
            width: 32,
            ..Default::default()
        };
        let start = match variant {
            Variant::Intel8 | Variant::S19 => 0x100,
            Variant::Intel16 => 0xafff0,
            _ => 0xffff0,
        };
        let bytes = exported(Snapshot::bytes(original.clone()), start, options)?;
        let format = if variant.extension() == "hex" {
            "ihex"
        } else {
            "srec"
        };
        fs::write(dir.path().join("input"), bytes)?;
        let result = Command::new("objcopy")
            .args(["-I", format, "-O", "binary", "input", "out"])
            .current_dir(dir.path())
            .output()?;
        assert!(
            result.status.success(),
            "{variant:?} {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(fs::read(dir.path().join("out"))?, original, "{variant:?}");
    }
    Ok(())
}
