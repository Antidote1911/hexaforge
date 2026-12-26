use super::*;
use crate::inspector::Kind;
use hexaforge_core::Access;

fn document(bytes: &[u8]) -> Document {
    Document::from_bytes(bytes.to_vec(), Access::Resizable)
}
fn plan(d: &Document, mode: Mode, descending: bool) -> io::Result<Plan> {
    Plan::prepare(
        d.snapshot().clone(),
        0..d.len(),
        Settings { mode, descending },
        &mut |_, _| true,
    )
}
fn result(input: &[u8], mode: Mode, desc: bool) -> io::Result<Vec<u8>> {
    let mut d = document(input);
    let p = plan(&d, mode, desc)?;
    p.stage(&Cache::default(), 0, None, &mut |_, _| true)?
        .apply(&mut d)?;
    let bytes = d.snapshot().slice(0..d.len())?;
    if bytes != input {
        assert_eq!(d.undo().unwrap().label, "Tri");
        assert_eq!(d.snapshot().slice(0..d.len())?, input);
        assert!(d.redo().is_some());
        assert_eq!(d.snapshot().slice(0..d.len())?, bytes);
    }
    Ok(bytes)
}
fn records(size: u64, offset: u64, key: KeyType, big: bool) -> Mode {
    Mode::Records(Binary {
        size,
        offset,
        key,
        big,
    })
}
#[test]
fn signed_offset_selection_and_pin_round_trip() -> io::Result<()> {
    let input = b"<a\x01\0b\xff\xffc\x01\0d\0\0>";
    let mut d = document(input);
    d.pin(false, 3)?;
    d.pin(true, 13)?;
    let mode = records(3, 1, KeyType::Numeric(Kind::Int(2)), false);
    let p = Plan::prepare(
        d.snapshot().clone(),
        1..13,
        Settings {
            mode,
            descending: false,
        },
        &mut |_, _| true,
    )?;
    assert_eq!(p.preview[0], (4, "-1".into()));
    assert_eq!(
        p.stage(&Cache::default(), 100, None, &mut |_, _| true)?
            .apply(&mut d)?,
        1..13
    );
    assert_eq!(
        d.snapshot().slice(0..14)?,
        b"<b\xff\xffd\0\0a\x01\0c\x01\0>"
    );
    assert_eq!(d.pins(), [Some(9), Some(13)]);
    d.pin(true, 2)?;
    d.undo().unwrap();
    assert_eq!(d.pins(), [Some(3), Some(5)]);
    assert_eq!(d.snapshot().slice(0..14)?, input);
    Ok(())
}
#[test]
fn floating_keys_and_big_endian_records() -> io::Result<()> {
    for big in [true, false] {
        let data = |v: &[f32]| {
            v.iter()
                .flat_map(|x| {
                    if big {
                        x.to_be_bytes()
                    } else {
                        x.to_le_bytes()
                    }
                })
                .collect::<Vec<_>>()
        };
        let m = records(4, 0, KeyType::Numeric(Kind::Float(4)), big);
        assert_eq!(
            result(&data(&[-1., 3., -0., 0., f32::INFINITY]), m, true)?,
            data(&[f32::INFINITY, 3., 0., -0., -1.])
        );
    }
    let m = records(2, 0, KeyType::Numeric(Kind::Uint(2)), true);
    assert_eq!(result(b"\x01\0\0\xff", m, false)?, b"\0\xff\x01\0");
    Ok(())
}
#[test]
fn strings_cannot_read_the_following_record() -> io::Result<()> {
    let key = |wide, terminated, units| KeyType::String {
        wide,
        terminated,
        units,
    };
    let fixed = records(4, 1, key(false, false, 2), false);
    assert_eq!(result(b"1zb_2za_3za!", fixed, false)?, b"2za_3za!1zb_");
    let z = records(4, 0, key(false, true, 1), false);
    assert_eq!(
        result(b"b\0__a\0ZAa\0AB", z.clone(), false)?,
        b"a\0ZAa\0ABb\0__"
    );
    assert!(result(b"abcd\0xxx", z, false).is_err());
    let wide = records(4, 0, key(true, true, 0), false);
    assert_eq!(
        result(b"\0\x01\0\0\xff\0\0\0", wide, false)?,
        b"\xff\0\0\0\0\x01\0\0"
    );
    Ok(())
}
#[test]
fn refuse_bad_ranges_partial_keys_and_records() {
    let d = document(b"abcd1234");
    for &(size, offset) in &[(0, 0), (3, 0), (4, 3), (4, u64::MAX)] {
        assert!(
            plan(
                &d,
                records(size, offset, KeyType::Numeric(Kind::Int(2)), false),
                false
            )
            .is_err()
        );
    }
    assert!(
        plan(
            &d,
            records(4, 1, KeyType::Numeric(Kind::Float(3)), false),
            false
        )
        .is_err()
    );
    assert!(plan(&document(&[0xC2]), Mode::Text(Lines::default()), false).is_err());
}
#[test]
fn text_keeps_mixed_endings_bom_and_last_line() -> io::Result<()> {
    for enc in [
        Encoding::Utf8,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf32Le,
        Encoding::Utf32Be,
    ] {
        let bytes = |s: &str| -> io::Result<Vec<u8>> {
            let mut d = enc.bom().to_vec();
            d.extend(enc.bytes(s)?);
            Ok(d)
        };
        let m = Mode::Text(Lines {
            encoding: enc,
            header: true,
            match_case: false,
            trim: true,
            column: 2,
            ..Default::default()
        });
        let input = bytes("Titre\r\nα  ÉTÉ\rβb\u{85}é A\n😉a")?;
        assert_eq!(
            result(&input, m, false)?,
            bytes("Titre\r\né A\r😉a\u{85}βb\nα  ÉTÉ")?
        );
    }
    Ok(())
}
#[test]
fn numeric_keys_keep_precision_and_the_first_equal_record() -> io::Result<()> {
    let m = Mode::Text(Lines {
        numeric: true,
        dedup: true,
        skip_empty: true,
        trim: true,
        ..Default::default()
    });
    let data = b" \n9007199254740993\n2 kg\n-1.03 V\n-1.2\n002.000\n9007199254740992\n.2e1\n\n";
    assert_eq!(
        result(data, m, true)?,
        b"9007199254740993\n9007199254740992\n2 kg\n-1.03 V\n-1.2\n"
    );
    let m = Mode::Text(Lines {
        trim: true,
        skip_empty: true,
        ..Default::default()
    });
    assert_eq!(result(b"\r\n  \r\n\t", m, false)?, b"");
    Ok(())
}
fn csv(separator: &str) -> Mode {
    Mode::Text(Lines {
        csv: Some(Delimited {
            separator: separator.into(),
            field: 2,
            quotes: true,
        }),
        header: true,
        ..Default::default()
    })
}
#[test]
fn multiline_quoted_csv_and_multi_character_separator() -> io::Result<()> {
    for sep in [",", ";", "\t", " ", "|", "::<", "→→"] {
        let text = |s: &str| s.replace('|', sep).into_bytes();
        let data = text("i|v\r\n1|\"b|c\"\n2|\"a\"\"q\"\r\n3|\"a\nx\"");
        let expected = text("i|v\r\n3|\"a\nx\"\n2|\"a\"\"q\"\r\n1|\"b|c\"");
        assert_eq!(result(&data, csv(sep), false)?, expected);
    }
    Ok(())
}
#[test]
fn malformed_csv_and_cancellation_leave_the_document_intact() -> io::Result<()> {
    for data in ["a,b\n1,\"open", "a,b\n1,\"q\"x", "a,b\n1,foo\"bar"] {
        assert!(plan(&document(data.as_bytes()), csv(","), false).is_err());
    }
    let mut d = document(b"z\ny\nx\n");
    let mode = Mode::Text(Lines::default());
    let p = plan(&d, mode.clone(), false)?;
    assert!(
        Plan::prepare(
            d.snapshot().clone(),
            0..d.len(),
            Settings {
                mode,
                descending: false
            },
            &mut |_, _| false
        )
        .is_err()
    );
    let cache = Cache::default();
    assert!(p.stage(&cache, 1024, None, &mut |_, _| false).is_err());
    assert_eq!(cache.used(), 0);
    let staged = p.stage(&cache, 1024, None, &mut |_, _| true)?;
    d.replace(0..1, vec![b'w'], "Correction")?;
    assert!(staged.apply(&mut d).is_err());
    assert_eq!(d.snapshot().slice(0..d.len())?, b"w\ny\nx\n");
    Ok(())
}
