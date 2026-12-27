use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(data.to_vec()),
        Request::new(Language::Pattern, 0..data.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn arrays_include_the_terminator_and_fail_before_a_truncated_read() {
    let types = "struct B { padding[3]; };";
    for decl in [
        "u8 x[3] @ 0;",
        "char x[3] @ 0;",
        "char x[] @ 0;",
        "B b @ 0;",
    ] {
        let good = format!("#pragma array_limit 0x03\n{types}{decl}");
        let report = run(&good, b"ab\0").unwrap();
        assert_eq!(report.root.children[0].range, 0..3);
        let bad =
            format!("#pragma array_limit 2\n{types}try {{{decl}}} catch {{u8 fallback @ 0;}}");
        let err = run(&bad, b"ab").unwrap_err();
        assert!(err.message.contains("array_limit"), "{err}");
    }
}

#[test]
fn loop_field_and_depth_limits_are_independent_and_cannot_raise_the_host_caps() {
    let code = "#pragma loop_limit 2\n#pragma pattern_limit 4\nfor(auto n=0,n<2,n+=1) {for(auto i=0,i<2,i+=1) {u8 v @ $;}}";
    assert_eq!(run(code, &[0; 4]).unwrap().root.children.len(), 4);
    let loop_error = run(&code.replace("loop_limit 2", "loop_limit 1"), &[0; 4]).unwrap_err();
    assert!(loop_error.message.contains("loop_limit"), "{loop_error}");
    let field_error =
        run(&code.replace("pattern_limit 4", "pattern_limit 3"), &[0; 4]).unwrap_err();
    assert!(field_error.message.contains("champs"), "{field_error}");
    let deep = "#pragma eval_depth 5\nfn f(auto i) {if(i>0){return f(i-1);}return i;};u8 x @ f(3);";
    assert!(run(deep, &[0]).unwrap_err().message.contains("Imbrication"));
    assert!(run(&deep.replace("depth 5", "depth 0"), &[0]).is_ok());
    for n in [0, 100000] {
        let mut request = Request::new(Language::Pattern, 0..4);
        request.limits.fields = 1;
        let e = language::evaluate(
            &format!("#pragma pattern_limit {n}\nu8 a @ 0; u8 b @ 1;"),
            &Snapshot::bytes(vec![0; 4]),
            request,
            &mut |_, _| true,
        )
        .unwrap_err();
        assert!(e.message.contains("champs"), "{e}");
    }
}

#[test]
fn encoding_controls_the_preview_without_moving_the_next_fixed_field() {
    for (name, data, expected) in [
        ("Latin-1", &b"\xe9\0X"[..], "é"),
        ("Windows-1252", &[0x80, 0, 0], "€"),
        ("CP1252", &[0x80, 0, 0], "€"),
        ("UTF-8", &[0xc3, 0xa9, 0], "é"),
        ("EBCDIC-037", &[0xc1, 0xc2, 0], "AB"),
        ("\"UTF-16 LE\"", &[0x41, 0, 0x42, 0, 0, 0], "AB"),
        ("Shift_JIS", &[0x82, 0xa0, 0], "あ"),
    ] {
        let s = format!(
            "#pragma encoding {name} // affichage\nchar label[{}] @ 0; u8 other @ $;",
            data.len()
        );
        let r = run(&s, &[data, &[99]].concat()).unwrap();
        assert_eq!(r.root.children[0].value, format!("{expected:?}"), "{name}");
        assert_eq!(r.root.children[1].range.start, data.len() as u64);
    }
}

#[test]
fn wide_strings_only_end_on_aligned_nul_and_respect_the_declared_byte_limit() {
    for (name, data) in [
        ("UTF-16BE", &[0, 65, 0, 66, 0, 0][..]),
        ("UTF-16LE", &[65, 0, 66, 0, 0, 0]),
        ("UTF-32BE", &[0, 0, 0, 65, 0, 0, 0, 66, 0, 0, 0, 0]),
        ("UTF-32LE", &[65, 0, 0, 0, 66, 0, 0, 0, 0, 0, 0, 0]),
    ] {
        let s = format!("#pragma encoding {name}\nchar label[] @ 0; u8 end @ $;");
        let r = run(&s, &[data, &[7]].concat()).unwrap();
        assert_eq!(r.root.children[0].value, "\"AB\"");
        assert_eq!(r.root.children[1].range.start, data.len() as u64);
        let e = run(
            &format!("#pragma array_limit {}\n{s}", data.len() - 1),
            data,
        )
        .unwrap_err();
        assert!(e.message.contains("array_limit"), "{e}");
        assert!(run(&s, &data[..data.len() - 1]).is_err());
    }
}

#[test]
fn the_bit_order_attribute_preserves_the_reserved_width_and_byte_endian() {
    let code = "#pragma endian big\nbitfield F { n:4; rest:5; } [[bitfield_order(1,16)]]; F a @ 0; le F b @ 0; u8 tail @ $;";
    let r = run(code, &[0x12, 0xab, 11]).unwrap();
    let a = &r.root.children[0];
    assert_eq!(a.range, 0..2);
    assert_eq!(a.children[0].range, 1..2);
    assert_eq!(a.children[0].integer, Some(0xb));
    assert_eq!(a.children[1].integer, Some((0x12ab >> 4) & 31));
    let b = &r.root.children[1];
    assert_eq!(b.children[0].range, 0..1);
    assert_eq!(b.children[0].integer, Some(2));
    assert_eq!(b.children[1].integer, Some((0xab12 >> 4) & 31));
    assert_eq!(r.root.children[2].range, 2..3);
    let r = run(&code.replace("(1,16)", "(0,16)"), &[0x12, 0xab, 11]).unwrap();
    assert_eq!(r.root.children[0].children[0].integer, Some(1));
    assert_eq!(r.root.children[1].children[0].integer, Some(0xa));
    for bad in ["(1,8)", "(2,16)", "(0,0)", "(1,32)"] {
        assert!(run(&code.replace("(1,16)", bad), &[0; 3]).is_err());
    }
}

#[test]
fn legacy_bit_order_is_overridden_by_an_explicit_declaration() {
    let r = run("#pragma endian native\n#pragma bitfield_order left_to_right\nbitfield F { a:4; b:4; }; F a @ 0; le F b @ 0; u16 c @ 0;", &[0x32,0x11]).unwrap();
    assert_eq!(r.root.children[0].children[0].integer, Some(3));
    assert_eq!(r.root.children[1].children[0].integer, Some(2));
    assert_eq!(
        r.root.children[2].integer,
        Some(u16::from_ne_bytes([0x32, 0x11]).into())
    );
}

#[test]
fn malformed_directives_stay_on_their_own_line() {
    for s in [
        "loop_limit",
        "loop_limit -1",
        "array_limit 9abc",
        "pattern_limit 2 4",
        "encoding xyz",
        "endian mixed",
        "bitfield_order 2",
    ] {
        let e = run(&format!("\n#pragma {s}\nu8 value @ 0;"), &[0]).unwrap_err();
        assert_eq!(e.line, 2, "{e}");
    }
}

#[test]
fn the_documented_example_combines_independent_orders_for_text_numbers_and_bits() {
    let r = run(
        include_str!("../../../examples/models/directives.hexpat"),
        &[0x41, 0, 0x42, 0, 0, 0, 0x12, 0xab, 7],
    )
    .unwrap();
    assert_eq!(r.root.children[0].value, "\"AB\"");
    assert_eq!(r.root.children[1].range, 6..8);
    assert_eq!(r.variables.output.text, "Mode 11 · niveau 10 · version 7\n");
}
