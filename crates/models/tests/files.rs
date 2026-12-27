use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request, Resources},
};
use std::sync::Arc;

fn run(code: &str, inputs: Arc<Resources>) -> Result<Report, language::Error> {
    let mut request = Request::new(Language::Pattern, 1..6);
    request.resources = inputs;
    let data = Snapshot::bytes(
        [
            &[255][..],
            include_bytes!("../../../examples/catalogue/thermo.hfm"),
            &[254],
        ]
        .concat(),
    );
    language::evaluate(code, &data, request, &mut |_, _| true)
}

#[test]
fn report_example_is_only_a_virtual_file() {
    let r = run(
        include_str!("../../../examples/models/rapport.hexpat"),
        Default::default(),
    )
    .unwrap();
    let f = &r.variables.sections.files["export/mesure.txt"];
    assert_eq!(f.data, "Capteur HF\nMesure 21.5 °C\n".as_bytes());
    assert!(!f.has_origin);
    assert_eq!(f.range, 0..f.data.len() as u64);
    assert_eq!(
        r.variables.output.text,
        format!(
            "export/mesure.txt · {} octets\nCapteur HF\nMesure 21.5 °C\n\n",
            f.data.len()
        )
    );
}

#[test]
fn two_cursors_share_writes_but_keep_their_own_offsets() {
    let r=run(r#"
        u8 data[5] @ 0;
        auto f = builtin::std::file::open("tmp",3);
        builtin::std::file::write(f,data);
        auto g = builtin::std::file::open("tmp",1);
        auto first=builtin::std::file::read(g,2);
        builtin::std::file::seek(f,1);
        builtin::std::file::write(f,"XY");
        builtin::std::file::resize(f,4);
        builtin::std::file::seek(f,6);
        builtin::std::file::write(f,"a");
        builtin::std::file::flush(f);
        auto tail=builtin::std::file::read(g,16);
        auto end=builtin::std::file::read(g,1);
        builtin::std::print("{} {} {} {}",first,builtin::std::string::length(tail),builtin::std::string::length(end),builtin::std::file::size(f));
        builtin::std::file::close(g);
        builtin::std::file::close(f);
    "#,Default::default()).unwrap();
    assert_eq!(r.variables.output.text, "HF 5 0 7\n");
    assert_eq!(
        r.variables.sections.files["tmp"].data,
        [72, 88, 89, 215, 0, 0, 97]
    );
}

#[test]
fn edits_remove_and_rollback_cannot_modify_supplied_snapshots() {
    let mut grants = Resources::default();
    grants.files.insert("a/b".into(), Arc::from(&b"ABCDE"[..]));
    let grants = Arc::new(grants);
    let r = run(
        r#"
        auto f=builtin::std::file::open("a/b",2);
        builtin::std::file::seek(f,1);
        try {
            builtin::std::file::write(f,"ZZZ");
            builtin::std::file::remove(f);
            u64 missing @ 0;
        } catch { builtin::std::file::write(f,"x"); }
        builtin::std::file::resize(f,7);
        auto other=builtin::std::file::open("a/tmp",3);
        builtin::std::file::remove(other);
        builtin::std::file::close(f);
    "#,
        grants.clone(),
    )
    .unwrap();
    assert_eq!(r.variables.sections.files.len(), 1);
    assert_eq!(r.variables.sections.files["a/b"].data, b"AxCDE\0\0");
    assert_eq!(&*grants.files["a/b"], b"ABCDE");
}

#[test]
fn absolute_paths_directory_collisions_invalid_handles_and_limits_are_rejected() {
    for s in [
        r#"auto bad=builtin::std::file::open("/etc/absent",3);"#,
        r#"auto bad=builtin::std::file::open("../memoire",3);"#,
        r#"auto bad=builtin::std::file::open("C:\\absent",3);"#,
        r#"auto bad=builtin::std::file::open("folder/file",3);"#,
        r#"auto bad=builtin::std::file::open("file",4);"#,
        r#"builtin::std::file::create_directories("a/b");"#,
        r#"builtin::std::file::create_directories("d/e"); auto bad=builtin::std::file::open("d",3);"#,
        r#"builtin::std::file::write(r,"x");"#,
        "builtin::std::file::remove(r);",
        "builtin::std::file::resize(r,1);",
        "builtin::std::file::resize(w,8388609);",
        "builtin::std::file::seek(w,8388609);",
        "builtin::std::file::close(r); builtin::std::file::flush(r);",
        "builtin::std::file::remove(w); builtin::std::file::size(r);",
        "auto data=builtin::std::file::read(r,65537);",
        "builtin::std::file::close(0);",
    ] {
        let code = format!(
            r#"u8 x @ 0; auto w=builtin::std::file::open("a",3); auto r=builtin::std::file::open("a",1); {s}"#
        );
        assert!(run(&code, Default::default()).is_err(), "{s}");
    }
}

#[test]
fn virtual_field_origin_disappears_only_after_a_change() {
    let code = r#"
        u8 item @ 1;
        builtin::hex::core::add_virtual_file("source",item);
        auto f=builtin::std::file::open("source",2);
    "#;
    let r = run(code, Default::default()).unwrap();
    assert!(r.variables.sections.files["source"].has_origin);
    let r = run(
        &format!(r#"{code} builtin::std::file::write(f,"!");"#),
        Default::default(),
    )
    .unwrap();
    assert!(!r.variables.sections.files["source"].has_origin);
    assert_eq!(r.variables.sections.files["source"].data, b"!");
}

#[test]
fn exact_grants_allow_repeatable_binary_responses_without_an_http_client() {
    let mut inputs = Resources::default();
    inputs
        .responses
        .insert("https://example.invalid/a".into(), Arc::from([0, 255, 1]));
    let inputs = Arc::new(inputs);
    let code = r#"
        auto f=builtin::std::file::open("recu",3);
        str response=builtin::hex::http::get("https://example.invalid/a");
        builtin::std::file::write(f,response);
        builtin::std::file::write(f,builtin::hex::http::get("https://example.invalid/a"));
    "#;
    let r = run(code, inputs.clone()).unwrap();
    assert_eq!(
        r.variables.sections.files["recu"].data,
        [0, 255, 1, 0, 255, 1]
    );
    assert!(run(code, Default::default()).is_err());
    assert!(run(&code.replace("/a\"", "/a?x=1\""), inputs).is_err());
}
