use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};
use std::{ops::Range, sync::Arc};

fn run(
    code: &str,
    data: &[u8],
    base: u64,
    selection: Option<Range<u64>>,
) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[255][..], data, &[254]].concat());
    let mut request = Request::new(Language::Pattern, 1..data.len() as u64 + 1);
    let editor = Arc::make_mut(&mut request.editor);
    editor.starting_address = base;
    editor.selection = selection;
    language::evaluate(code, &source, request, &mut |_, _| true)
}

#[test]
fn memory_example_keeps_the_full_selection_address_and_length() {
    let code = include_str!("../../../examples/models/piste.hexpat");
    let data = include_bytes!("../../../examples/catalogue/thermo.hfm");
    let r = run(code, data, 0x8000_0000_0000_0100, Some(1..4)).unwrap();
    assert_eq!(
        r.variables.output.text,
        "HF à 0x8000000000000100 · 21.5 °C\nSélection à 0x8000000000000101 · 3 octets\n"
    );
    assert_eq!(r.root.children[0].range, 1..6);
    for none in [None, Some(1..1), Some(3..6)] {
        let r = run(code, data, 4096, none).unwrap();
        assert_eq!(r.variables.output.text, "HF à 0x1000 · 21.5 °C\n");
    }
    assert!(
        run(code, b"xxxxx", 0, None)
            .unwrap_err()
            .message
            .contains("Signature")
    );
}

#[test]
fn overlapping_matches_span_blocks_and_stay_inside_the_requested_interval() {
    let mut data = vec![0; 65534];
    data.extend_from_slice(b"ababa");
    let r = run(
        r#"
        u8 first @ 0;
        auto base = builtin::std::mem::base_address();
        auto end = base + builtin::std::mem::size();
        builtin::std::print("{} {} {}",
            builtin::std::mem::find_string_in_range(0, base, end, "aba"),
            builtin::std::mem::find_string_in_range(1, base, end, "aba"),
            builtin::std::mem::find_string_in_range(2, base, end, "aba"));
        builtin::std::print("{} {}",
            builtin::std::mem::find_sequence_in_range(1, base, end - 1, 97, 98, 97),
            builtin::std::mem::find_sequence_in_range(0, base, end, 97, 254));
    "#,
        &data,
        2,
        None,
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "65536 65538 -1\n-1 -1\n");
}

#[test]
fn signed_unsigned_and_bit_reads_observe_order_and_width() {
    let mut data = vec![0x10, 0x32, 0xff, 0x80];
    data.extend_from_slice(&[0xff; 16]);
    for (order, bits) in [("little", 0x21), ("big", 0x03)] {
        let code = format!(
            "#pragma endian {order}\n{}",
            r#"
            u8 first @ 0;
            builtin::std::print("{} {} {} {}",
                builtin::std::mem::read_unsigned(4, 2, 2),
                builtin::std::mem::read_signed(6, 2, 1),
                builtin::std::mem::read_bits(4, 4, 8),
                builtin::std::mem::read_signed(8, 16, 1));
            builtin::std::print("{} {} {}",
                builtin::std::mem::read_unsigned(8, 16, 2),
                builtin::std::mem::read_bits(8, 0, 128),
                builtin::std::mem::current_bit_offset());
        "#
        );
        let r = run(&code, &data, 4, None).unwrap();
        let max = u128::MAX;
        assert_eq!(
            r.variables.output.text,
            format!("12816 -128 {bits} -1\n{max} {max} 0\n")
        );
    }
}

#[test]
fn computed_sections_have_their_own_address_space() {
    let r = run(
        r#"
        u8 first @ 0;
        auto id = builtin::std::mem::create_section("abc");
        builtin::std::mem::set_section_size(id, 3);
        builtin::std::mem::copy_to_section(0, 1, id, 0, 3);
        builtin::std::print("{} {} {} {}",
            builtin::std::mem::base_address(id),
            builtin::std::mem::size(id),
            builtin::std::mem::read_string(0, 3, id),
            builtin::std::mem::read_unsigned(1, 2, 1, id));
    "#,
        b"zABCx",
        123,
        None,
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "0 3 ABC 16963\n");
}

#[test]
fn strings_preserve_nul_and_use_utf8_byte_offsets() {
    let r = run(
        r#"
        fn show(str s) { builtin::std::print("{}", s); };
        u8 first @ 0;
        auto full = builtin::std::mem::read_string(0, 6);
        str part = builtin::std::string::substr(full, 0, 2);
        show(part);
        part = builtin::std::string::substr(full, 3, 3);
        if (part == "-FF") {
            builtin::std::print("{} {} {} {} {}",
                builtin::std::string::length(full),
                builtin::std::string::at(full, 2),
                builtin::std::string::at(full, -1),
                builtin::std::string::parse_int(part, 16),
                builtin::std::string::parse_int(part, 10));
        }
    "#,
        "é\0-FF".as_bytes(),
        0,
        None,
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "é\n6 0 70 -255 0\n");
}

#[test]
fn invalid_addresses_sizes_sections_and_string_offsets_stop_the_model() {
    for call in [
        "mem::read_string(7, 1)",
        "mem::read_string(8, 6)",
        "mem::read_string(8, 1, 77)",
        "mem::read_signed(8, 0, 1)",
        "mem::read_unsigned(8, 17, 0)",
        "mem::read_unsigned(8, 1, 3)",
        "mem::read_bits(8, 8, 1)",
        "mem::read_bits(8, 1, 128)",
        "mem::read_bits(12, 4, 8)",
        "mem::find_sequence_in_range(0, 8, 14, 1)",
        "mem::find_sequence_in_range(0, 8, 13, 256)",
        "string::at(\"abc\", 3)",
        "string::at(\"abc\", -3)",
        "string::substr(\"é\", 0, 1)",
        "string::parse_int(\"111\", 1)",
        "string::length(42)",
        "mem::size(55)",
    ] {
        let code = format!("u8 first @ 0; auto x = builtin::std::{call};");
        assert!(run(&code, b"abcde", 8, None).is_err(), "{call}");
    }
    assert!(
        run(
            "u8 first @ 0; str x = builtin::std::mem::read_string(0, 1);",
            &[255],
            0,
            None
        )
        .is_err()
    );
}
