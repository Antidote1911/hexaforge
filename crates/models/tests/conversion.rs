use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[0xA5][..], data, &[0xAA]].concat());
    language::evaluate(
        code,
        &source,
        Request::new(Language::Pattern, 1..data.len() as u64 + 1),
        &mut |_, _| true,
    )
}

#[test]
fn example_round_trips_non_utf8_codes_and_embedded_nul() {
    let bytes = include_bytes!("../../../examples/models/cafe.bin");
    let r = run(include_str!("../../../examples/models/cafe.hexpat"), bytes).unwrap();
    assert_eq!(
        r.variables.output.text,
        "Message · Café · 5 octets\nCRC-32 · 611170CB\nSymbole · atelier::total(int, int)\n"
    );
    assert_eq!(r.variables.sections.computed[&1].data, bytes);
}

#[test]
fn four_crc_widths_match_catalogue_values_for_strings_fields_and_sections() {
    let r = run(
        r#"
        padding codes[9] @ 0;
        auto id=builtin::std::mem::create_section("Copie");
        builtin::std::mem::copy_value_to_section(codes,id,0);
        u8 data[9] @ 0 in id;
        auto a=builtin::std::hash::crc8("123456789",0,7,0,0,0);
        auto b=builtin::std::hash::crc16(codes,0,0x8005,0,1,1);
        auto c=builtin::std::hash::crc32(data,0xffffffff,0x04c11db7,0xffffffff,1,1);
        auto d=builtin::std::hash::crc64(data,0,0x42f0e1eba9ea3693,0,false,false);
        builtin::std::print("{:X} {:X} {:X} {:X}",a,b,c,d);
    "#,
        b"123456789",
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "F4 BB3D CBF43926 6C40DF5F0B497347\n"
    );
}

#[test]
fn encoded_strings_preserve_bytes_through_calls_indexing_search_and_slices() {
    let r=run(r#"
        u8 data[5] @ 0;
        fn inspect(str b) {
            builtin::std::print("{} {} {}",builtin::std::string::length(b),builtin::std::string::at(b,0),builtin::std::string::at(b,-1));
        };
        str blob = builtin::hex::dec::encode("Aÿ","ISO-8859-1");
        inspect(blob);
        builtin::std::print("{}",builtin::std::mem::find_string_in_range(1,0,5,blob));
        blob = builtin::std::string::substr(blob,1,1);
        builtin::std::print("{} {}",builtin::hex::dec::decode(blob,"ISO-8859-1"),blob == builtin::hex::dec::encode("ÿ","ISO-8859-1"));
        auto pair = builtin::hex::dec::encode("Ω🌱","UTF-16 LE");
        builtin::std::print("{} {}",builtin::std::string::length(pair),builtin::hex::dec::decode(pair,"UTF-16 LE"));
    "#, &[65,255,0,65,255]).unwrap();
    assert_eq!(r.variables.output.text, "2 65 255\n3\nÿ 1\n6 Ω🌱\n");
}

#[test]
fn symbols_use_the_editor_decoder_and_leave_plain_labels_intact() {
    let r = run(
        r#"
        u8 x @ 0;
        builtin::std::print("{}",builtin::hex::dec::demangle("?total@atelier@@YAHHH@Z"));
        builtin::std::print("{}",builtin::hex::dec::demangle("_RNvCskTywaAVTvAy_7atelier5total"));
        builtin::std::print("{}",builtin::hex::dec::demangle("_D7atelier5totalFiiZi"));
        builtin::std::print("{}",builtin::hex::dec::demangle("mesure"));
    "#,
        &[1],
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "int __cdecl atelier::total(int, int)\natelier::total\natelier.total(int, int)\nmesure\n"
    );
}

#[test]
fn invalid_tables_bad_input_and_out_of_range_parameters_fail() {
    for call in [
        r#"hex::dec::decode(a, "01=A")"#,
        r#"hex::dec::encode("A","01=A\n02=A")"#,
        r#"hex::dec::encode("A","01=A\n02=AB")"#,
        r#"hex::dec::encode("é","ASCII")"#,
        r#"hex::dec::decode(a,"UTF-8")"#,
        r#"hex::dec::decode(a,"inconnu")"#,
        r#"hex::dec::demangle(42)"#,
        "std::hash::crc8(a,0,0,0,0,0)",
        "std::hash::crc16(1,0,1,0,0,0)",
        "std::hash::crc32(a,0,1,4294967296,0,0)",
        "std::hash::crc64(a,0,1,0,0)",
    ] {
        let code = format!("u8 a @ 0; auto x = builtin::{call};");
        assert!(run(&code, &[255]).is_err(), "{call}");
    }
}
