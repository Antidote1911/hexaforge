use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

const SOURCE: &[u8] = include_bytes!("../../../examples/models/mesures.json");
const ZLIB: &[u8] = include_bytes!("../../../examples/models/mesures.json.zlib");
const DEFLATE: &[u8] = include_bytes!("data/compression/mesures.deflate");
const GZIP: &[u8] = include_bytes!("data/compression/mesures.gzip");

struct Example {
    name: &'static str,
    option: &'static str,
    input: &'static [u8],
    expected: &'static [u8],
    stream: bool,
}
fn examples() -> Vec<Example> {
    // Python zlib, bz2 and lzma, the zstd and lz4 command line encoders,
    // a raw literal LZ4 block, overlapping LZF runs and the PKWARE blast example.
    let mut cases = vec![];
    for (name, option, input) in [
        ("zlib", ", 15", ZLIB),
        ("zlib", ", 0", ZLIB),
        ("zlib", ", 47", ZLIB),
        ("zlib", ", -15", DEFLATE),
        ("zlib", ", 31", GZIP),
        ("zlib", ", 47", GZIP),
        ("bzip", "", include_bytes!("data/compression/mesures.bzip")),
        ("lzma", "", include_bytes!("data/compression/mesures.xz")),
        ("lzma", "", include_bytes!("data/compression/mesures.lzma")),
        ("zstd", "", include_bytes!("data/compression/mesures.zstd")),
        (
            "lz4",
            ", true",
            include_bytes!("data/compression/mesures.lz4"),
        ),
    ] {
        cases.push(Example {
            name,
            option,
            input,
            expected: SOURCE,
            stream: true,
        });
    }
    cases.push(Example {
        name: "lz4",
        option: ", false",
        input: b"\x60abcdef",
        expected: b"abcdef",
        stream: false,
    });
    cases.push(Example {
        name: "lzf",
        option: "",
        input: b"\x01AB\x80\x01",
        expected: b"ABABABAB",
        stream: false,
    });
    cases.push(Example {
        name: "lzf",
        option: "",
        input: b"\x00X\xe0\x03\x00",
        expected: b"XXXXXXXXXXXXX",
        stream: false,
    });
    cases.push(Example {
        name: "dcl",
        option: "",
        input: &[0, 4, 0x82, 0x24, 0x25, 0x8f, 0x80, 0x7f],
        expected: b"AIAIAIAIAIAIA",
        stream: true,
    });
    cases
}
fn code(name: &str, options: &str) -> String {
    format!(
        r#"
    padding input[builtin::std::mem::size()] @ 0;
    auto id=builtin::std::mem::create_section("test");
    auto used=builtin::hex::dec::{name}_decompress(input,id{options});
    builtin::std::print("{{}}",used);
    "#
    )
}
fn run(data: &[u8], model: &str) -> Result<Report, language::Error> {
    let s = Snapshot::bytes([&[0, 1], data, &[0x5a]].concat());
    language::evaluate(
        model,
        &s,
        Request::new(Language::Pattern, 2..2 + data.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn all_codecs_respect_exact_caps_and_report_the_input_consumed() {
    for x in examples() {
        let mut bytes = x.input.to_owned();
        if x.stream {
            bytes.extend_from_slice(b"tail");
        }
        for suffix in ["".into(), format!(", {}", x.expected.len())] {
            let model = code(x.name, &format!("{}{suffix}", x.option));
            let report = run(&bytes, &model)
                .unwrap_or_else(|e| panic!("{}{suffix}{} · {e}", x.name, x.option));
            assert_eq!(
                report.variables.sections.computed[&1].data, x.expected,
                "{}{}",
                x.name, x.option
            );
            assert_eq!(
                report.variables.output.text,
                format!("{}\n", x.input.len()),
                "{}{}",
                x.name,
                x.option
            );
        }
        let max = x.expected.len() - 1;
        let err = run(&bytes, &code(x.name, &format!("{}, {max}", x.option))).unwrap_err();
        assert!(
            err.message.contains("limitée"),
            "{}{} · {err}",
            x.name,
            x.option
        );
    }
}

#[test]
fn truncated_streams_and_invalid_references_do_not_succeed() {
    for x in examples() {
        let model = code(x.name, x.option);
        for n in [0, 1, x.input.len() - 1] {
            assert!(
                run(&x.input[..n], &model).is_err(),
                "{}{} · {n}",
                x.name,
                x.option
            );
        }
    }
    for (name, opt, data) in [
        ("zlib", ", 7", ZLIB),
        ("zlib", ", 15", GZIP),
        ("bzip", "", b"BZh"),
        ("lzf", "", &[0x40, 0]),
        ("lz4", ", false", &[0, 1, 0]),
        ("dcl", "", &[2, 0, 1, 2]),
    ] {
        assert!(run(data, &code(name, opt)).is_err(), "{name}{opt}");
    }
}

#[test]
fn invalid_stream_leaves_previous_section_intact_and_limit_is_not_recoverable() {
    let source = r#"
        padding input[builtin::std::mem::size()] @ 0;
        auto id=builtin::std::mem::create_section("test");
        builtin::std::mem::copy_value_to_section("original",id,0);
        try {builtin::hex::dec::zlib_decompress(input,id,15,4096);}
        catch {builtin::std::print("invalide");}
    "#;
    let mut bad = ZLIB.to_vec();
    *bad.last_mut().unwrap() ^= 0x40;
    let r = run(&bad, source).unwrap();
    assert_eq!(r.variables.output.text, "invalide\n");
    assert_eq!(r.variables.sections.computed[&1].data, b"original");
    assert!(
        run(ZLIB, &source.replace("4096", "134"))
            .unwrap_err()
            .message
            .contains("limitée")
    );
    assert!(
        run(ZLIB, &source.replace("4096", "8388609"))
            .unwrap_err()
            .message
            .contains("8 Mio")
    );
    assert!(
        run(ZLIB, &source.replace("input,id,15", "input,0,15"))
            .unwrap_err()
            .message
            .contains("lecture seule")
    );
    let fixed = source.replace("try {", "u8 value @ 0 in id; try {");
    assert!(
        run(ZLIB, &fixed)
            .unwrap_err()
            .message
            .contains("avant de placer")
    );
}

#[test]
fn example_combines_decompression_json_and_a_virtual_file() {
    let r = run(
        ZLIB,
        include_str!("../../../examples/models/decompression.hexpat"),
    )
    .unwrap();
    let result = &r.variables.sections;
    assert_eq!(result.files["mesures.json"].data, SOURCE);
    assert_eq!(
        result.computed[&1].fields[1].children[3].children[2].integer,
        Some(550)
    );
    assert_eq!(
        r.variables.output.text,
        "113 octets lus · 135 octets produits\nCapteur Étage · mesure 550\n"
    );
}

#[test]
fn rapidly_growing_output_stops_at_the_global_limit_and_can_be_cancelled() {
    use std::io::Write;
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::fast());
    let zeros = [0; 8192];
    for _ in 0..1024 {
        encoder.write_all(&zeros).unwrap();
    }
    encoder.write_all(&[1]).unwrap();
    let data = encoder.finish().unwrap();
    let model = code("zlib", ", 15");
    let err = run(&data, &model).unwrap_err();
    assert!(err.message.contains("8388608"), "{err}");
    let target = Snapshot::bytes(data);
    let mut calls = 0usize;
    let error = language::evaluate(
        &model,
        &target,
        Request::new(Language::Pattern, 0..target.len()),
        &mut |_, _| {
            calls += 1;
            calls < 20
        },
    )
    .unwrap_err();
    assert_eq!(calls, 20);
    assert!(error.message.contains("interrompue"), "{error}");
}

#[test]
fn compressed_data_may_come_from_an_earlier_computed_section() {
    let model = r#"
        padding original[builtin::std::mem::size()] @ 0;
        auto src = builtin::std::mem::create_section("entrée");
        auto dest = builtin::std::mem::create_section("sortie");
        builtin::std::mem::copy_value_to_section(original,src,0);
        padding donnees[builtin::std::mem::get_section_size(src)] @ 0 in src;
        builtin::hex::dec::zlib_decompress(donnees,dest,15,256);
    "#;
    let r = run(ZLIB, model).unwrap();
    assert_eq!(r.variables.sections.computed[&1].data, ZLIB);
    assert_eq!(r.variables.sections.computed[&2].data, SOURCE);
}
