use hexaforge_core::Snapshot;
use hexaforge_models::{
    Field, Report,
    language::{self, EnvValue, Language, Request},
};

// Same document serialized with nlohmann::json (to_ubjson / to_bjdata with
// use_size and use_type enabled). These fixtures don't depend on our reader.
const EXAMPLES: [(&str, &[u8]); 6] = [
    ("Json", include_bytes!("data/decoders/mesures.json")),
    ("Bson", include_bytes!("data/decoders/mesures.bson")),
    ("Cbor", include_bytes!("data/decoders/mesures.cbor")),
    ("Msgpack", include_bytes!("data/decoders/mesures.msgpack")),
    ("Ubjson", include_bytes!("data/decoders/mesures.ubjson")),
    ("Bjdata", include_bytes!("data/decoders/mesures.bjdata")),
];

fn run(data: &[u8], code: &str) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[0, 0, 0], data, &[42]].concat());
    let mut req = Request::new(Language::Pattern, 3..3 + data.len() as u64);
    let editor = std::sync::Arc::make_mut(&mut req.editor);
    editor.document = "/home/atelier/mesures.json".into();
    editor
        .information
        .insert("permissions".into(), EnvValue::Integer(0o640));
    editor
        .information
        .insert("mime".into(), EnvValue::Text("application/json".into()));
    language::evaluate(code, &source, req, &mut |_, _| true)
}

fn code(format: &str) -> String {
    format!(
        "padding raw[builtin::std::mem::size()] @ 0 [[hidden]]; builtin::hex::dec::{format}<raw> item @ 0;"
    )
}

fn ranges(f: &Field) {
    assert!(f.read_only && f.kind.is_none());
    for c in &f.children {
        assert!(c.range.start >= f.range.start && c.range.end <= f.range.end);
        assert!(c.range.end >= c.range.start);
        ranges(c);
    }
}

#[test]
fn six_independent_serializations_produce_the_same_typed_tree() {
    for (name, data) in EXAMPLES {
        let model = code(name)
            + r#"builtin::std::print("{} · {} · {}",item.capteur, item.etat.id, item.mesures[2]+2);"#;
        let r = run(data, &model).unwrap_or_else(|e| panic!("{name} · {e}"));
        assert_eq!(r.variables.output.text, "Étage · 7 · 552\n");
        assert_eq!(r.root.children.len(), 1);
        let f = &r.root.children[0];
        assert_eq!(f.type_name, name);
        assert_eq!(f.range, 3..3 + data.len() as u64);
        ranges(f);
        let [sensor, state, gain, values, ok, empty] = f.children.as_slice() else {
            panic!("{name}");
        };
        assert_eq!(sensor.value, "Étage");
        assert_eq!(state.children[0].integer, Some(7));
        assert_eq!(gain.value, "1.5");
        assert_eq!(
            values
                .children
                .iter()
                .map(|f| f.integer.unwrap())
                .collect::<Vec<_>>(),
            [-50, 17, 550]
        );
        assert_eq!(values.children[1].path, "item.mesures[1]");
        assert_eq!(ok.integer, Some(1));
        assert_eq!(empty.value, "null");
    }
}

#[test]
fn all_truncated_inputs_and_extra_values_are_rejected() {
    for (name, data) in EXAMPLES {
        let model = code(name);
        for n in 0..data.len() {
            let e = run(&data[..n], &model).unwrap_err();
            assert!(e.message.contains(name), "{name} · {n} · {e}");
        }
        let mut bytes = data.to_owned();
        bytes.push(0);
        assert!(run(&bytes, &model).unwrap_err().message.contains("après"));
    }
}

#[test]
fn example_highlights_exact_bytes_and_reads_captured_metadata() {
    let data = include_bytes!("../../../examples/models/mesures.json");
    let r = run(
        data,
        include_str!("../../../examples/models/mesures-json.hexpat"),
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "mesures.json · Étage · série 7\nTroisième mesure = 550\n"
    );
    let station = &r.root.children[0];
    assert_eq!(station.label(), "Relevé de la station");
    assert_eq!(station.color, [0x72, 0xd3, 0xb7]);
    let value = &station.children[3].children[0];
    assert_eq!(
        &data[value.range.start as usize - 3..value.range.end as usize - 3],
        b"-50"
    );
    let info=run(data,r#"u8 version @ 0;
      builtin::std::print("{} {} {} {} {}",builtin::hex::prv::get_information("file_extension"),
        builtin::hex::prv::get_information("permissions") + 1, builtin::hex::prv::get_information("mime"),
        builtin::hex::prv::get_information("file_path",""),builtin::hex::prv::get_information("absent"));"#).unwrap();
    assert_eq!(
        info.variables.output.text,
        ".json 417 application/json /home/atelier/mesures.json 0\n"
    );
}

#[test]
fn encoded_strings_use_longest_match_and_report_unmapped_bytes() {
    let model = include_str!("../../../examples/models/table.hexpat");
    let r = run(&[1, 2, 3, 1], model).unwrap();
    assert_eq!(r.variables.output.text, "Message = AéA\n");
    let r = run(&[1, 2, 4, 1], model).unwrap();
    let f = &r.root.children[0];
    assert_eq!(f.value, "AB⟨04⟩A");
    assert!(f.diagnostic.is_some());
    assert_eq!(f.range, 3..7);
}

#[test]
fn malformed_fields_do_not_escape_declared_ranges_or_hide_limit_errors() {
    for (kind, bad) in [
        ("Json", br#"{"x":1,"x":2}"#.as_slice()),
        ("Json", br#"[1,]"#),
        ("Json", br#""\udc01""#),
        ("Bson", &[5, 0, 0, 0, 8]),
        ("Cbor", &[0x5f, 0x62, 1, 2, 0xff]),
        ("Cbor", &[0xff]),
        ("Msgpack", &[0xdb, 255, 255, 255, 255]),
        ("Msgpack", &[0xc1]),
        ("Bjdata", b"[$u#[U\x02U\x02]\x01"),
        ("Ubjson", b"[$i]"),
        ("Ubjson", b"Si\xff"),
    ] {
        assert!(run(bad, &code(kind)).is_err(), "{kind} {bad:?}");
    }
    let result = run(
        b"[1,2,3]",
        &("#pragma array_limit 2\n".to_owned() + &code("Json")),
    )
    .unwrap_err();
    assert!(result.message.contains("array_limit"), "{result}");
}

#[test]
fn arrays_matrices_tags_and_binary_have_bounded_representations() {
    let cbor = run(
        &[
            0x9f, 0x7f, 0x61, b'a', 0x61, b'b', 0xff, 0xc1, 0x18, 42, 0x5f, 0x42, 1, 2, 0xff, 0xf9,
            0x3c, 0x00, 0xff,
        ],
        &code("Cbor"),
    )
    .unwrap();
    let children = &cbor.root.children[0].children;
    assert_eq!(children[0].value, "ab");
    assert_eq!(children[1].integer, Some(42));
    assert!(children[1].comment.contains('1'));
    assert_eq!(children[2].value, "01 02");
    assert_eq!(children[3].value, "1");
    let mp = run(&[0x92, 0xd4, 0xff, 0xab, 0xff], &code("Msgpack")).unwrap();
    let items = &mp.root.children[0].children;
    assert_eq!(items[0].value, "AB");
    assert_eq!(items[1].integer, Some(-1));
    let bj = run(
        b"[$u#[U\x02U\x02]\x01\x00\x02\x00\x03\x00\x00\x01",
        &code("Bjdata"),
    )
    .unwrap();
    let matrix = &bj.root.children[0];
    assert!(matrix.comment.contains("2 × 2"));
    assert_eq!(matrix.children[3].integer, Some(256));
    let ub = run(b"N[$I#i\x02\x01\x00\x00\x02N", &code("Ubjson")).unwrap();
    assert_eq!(ub.root.children[0].children[0].integer, Some(256));
}

#[test]
fn source_and_view_can_use_computed_sections_and_local_struct_members() {
    let r = run(
        br#"{"id":7}"#,
        r#"
        auto id = builtin::std::mem::create_section("bloc");
        builtin::std::mem::copy_to_section(0,0,id,0,8);
        padding octets[8] @ 0 in id;
        builtin::hex::dec::Json<octets> vue @ 0 in id;
        builtin::std::print("{}",vue.id);
    "#,
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "7\n");
    assert_eq!(
        r.variables.sections.computed[&1].fields[1].children[0].range,
        6..7
    );
    let r = run(
        b"123123",
        r#"
        struct Bloc {
            padding brut[3];
            builtin::hex::dec::Json<brut> copie;
        };
        Bloc bloc @ 0;
    "#,
    )
    .unwrap();
    assert_eq!(r.root.children[0].children[1].range, 6..9);
    assert_eq!(r.root.children[0].children[1].integer, Some(123));
}

#[test]
fn decoded_names_preserve_paths_and_are_usable_in_conditions() {
    let r=run(br#"{"a.b":1,"a":{"b":2},"values":["ok","other"]}"#,
        &(code("Json")+r#"
         if (builtin::hex::prv::get_information("file_extension") == ".json" && item.values[0] == "ok") {
             builtin::std::print("{} {}",item.a.b,item.values[1]);
         }"#)).unwrap();
    let f = &r.root.children[0];
    assert_ne!(f.children[0].path, f.children[1].children[0].path);
    assert_eq!(r.variables.output.text, "2 other\n");
}

#[test]
fn decoder_depth_and_memory_limits_cannot_be_caught_as_bad_input() {
    let data = [vec![b'['; 40], vec![b'0'], vec![b']'; 40]].concat();
    let e = run(
        &data,
        &format!("try {{ {} }} catch {{ u8 recovered @ 0; }}", code("Json")),
    )
    .unwrap_err();
    assert!(e.message.contains("Profondeur"), "{e}");
    let mut req = Request::new(Language::Pattern, 0..16);
    req.limits.memory = 4000;
    let err = language::evaluate(
        &code("Json"),
        &Snapshot::bytes(b"[1,2,3,4,5,6,7] ".to_vec()),
        req,
        &mut |_, _| true,
    )
    .unwrap_err();
    assert!(err.message.contains("mémoire"), "{err}");
}
