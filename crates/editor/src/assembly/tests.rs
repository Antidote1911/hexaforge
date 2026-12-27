use super::*;

#[test]
fn configured_modes_are_available() {
    let mut failures = Vec::new();
    for (family, f) in FAMILIES.iter().enumerate() {
        for mode in 0..f.modes().count() {
            for syntax in 0..f.syntaxes().len() {
                for big in [false, true] {
                    let target = Target {
                        family,
                        mode,
                        syntax,
                        big,
                    };
                    if let Err(e) = target.open() {
                        failures.push(e.to_string());
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

fn plan(range: std::ops::Range<u64>) -> Plan {
    Plan {
        range,
        image: 0,
        load: 0,
        target: Target::default(),
        custom: None,
    }
}

#[test]
fn one_instruction_per_architecture() {
    let fixtures: &[(&str, &[u8])] = &[
        ("x86", &[0x90]),
        ("ARM", &[0, 0xf0, 0x20, 0xe3]),
        ("AArch64", &[0x1f, 0x20, 3, 0xd5]),
        ("MIPS", &[0; 4]),
        ("PowerPC", &[0, 0, 0, 0x60]),
        ("SPARC", &[1, 0, 0, 0]),
        ("SystemZ", &[0x07, 0]),
        ("XCore", &[0xfe, 0x0f]),
        ("M68K", &[0x4e, 0x71]),
        ("TMS320C64x", &[1, 0xac, 0x88, 0x40]),
        ("M680X", &[1]),
        ("EVM", &[0x60, 42]),
        ("WebAssembly", &[0x41, 0x2a]),
        ("RISC-V", &[0x13, 0, 0, 0]),
        ("MOS 65xx", &[0xea]),
        ("BPF", &[0x06, 0, 0, 0, 0, 0, 0, 0]),
        ("SuperH", &[0x09, 0]),
        ("TriCore", &[0, 0]),
        ("Alpha", &[0x03, 0x00, 0x22, 0x40]),
        ("HPPA", &[0x03, 0x06, 0x41, 0x08]),
        ("LoongArch", &[0x74, 0x16, 0x0a, 0x74]),
        ("Xtensa", &[0x40, 0x39, 0x80]),
        ("ARC", &[0, 0x20, 0, 0]),
    ];
    assert_eq!(fixtures.len(), FAMILIES.len());
    for (name, data) in fixtures {
        let mut p = plan(0..data.len() as u64);
        p.target.family = FAMILIES.iter().position(|f| f.label == *name).unwrap();
        let page = p
            .reader(&Snapshot::bytes(data.to_vec()))
            .unwrap()
            .page(0)
            .unwrap();
        assert_eq!(page.rows.len(), 1, "{name} · {:?}", page.rows);
        assert!(!page.rows[0].data, "{name} · {:?}", page.rows);
        assert_eq!(page.bytes(&page.rows[0]), *data);
    }
}

#[test]
fn offsets_links_syntax_and_partial_bytes() -> io::Result<()> {
    let source = Snapshot::bytes(vec![0, 0, 0, 0, 0x89, 0xd8, 0xeb, 0xfc, 0x0f, 0x31]);
    let mut p = plan(4..9);
    p.image = 2;
    p.load = 0x2000;
    let page = p.reader(&source)?.page(4)?;
    assert_eq!(page.range, 4..9);
    assert_eq!(page.index(5), Some(0));
    assert_eq!(page.index(8), Some(2));
    assert_eq!(page.index(9), None);
    assert_eq!(page.rows[0].text, "mov eax, ebx");
    assert_eq!(page.rows[0].address, 0x2002);
    assert_eq!(page.rows[1].destination, Some(0x2002));
    assert_eq!(p.offset(0x2002), Some(4));
    assert_eq!(p.offset(0x2001), None);
    assert_eq!(page.rows[2].text, ".byte 0x0F");
    p.target.syntax = 1;
    let page = p.reader(&source)?.page(4)?;
    assert!(page.rows[0].text.contains("%ebx, %eax"));
    p.load = u64::MAX;
    assert!(p.reader(&source).is_err());
    Ok(())
}

#[test]
fn complete_exports_span_pages_preserve_long_instructions_and_cancel() -> io::Result<()> {
    let mut data = vec![0x90; PAGE_ROWS + 1];
    data.extend_from_slice(&[0x89, 0xd8]);
    let source = Snapshot::bytes(data);
    let mut reader = plan(0..source.len()).reader(&source)?;
    let first = reader.page(0)?;
    let second = reader.page(first.range.end)?;
    assert_eq!(second.rows.len(), 2);
    let mut out = Vec::new();
    assert_eq!(
        reader.export(&mut out, &mut |_, _| true)?,
        PAGE_ROWS as u64 + 2
    );
    assert!(String::from_utf8(out).unwrap().contains("mov eax, ebx"));
    assert!(reader.export(&mut vec![], &mut |_, _| false).is_err());
    let mut p = plan(0..34);
    p.target.family = FAMILIES.iter().position(|f| f.label == "EVM").unwrap();
    let mut data = vec![0; 34];
    data[0] = 0x7f;
    let page = p.reader(&Snapshot::bytes(data))?.page(0)?;
    assert_eq!(page.rows[0].range, 0..33);
    assert_eq!(page.rows[1].range, 33..34);
    Ok(())
}
