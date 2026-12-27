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
fn wide_fields_respect_byte_order_and_sign() {
    let mut data = vec![0; 28];
    data[0] = 0x80;
    data[11] = 0x01;
    data[27] = 0x80;
    let r = run(
        "be u96 a @ 0; le u96 b @ 0; be s96 c @ 0; le s128 d @ $;",
        &data,
    )
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].range, 0..12);
    assert_eq!(f[0].integer, Some((1 << 95) + 1));
    assert_eq!(f[1].integer, Some((1 << 88) + 128));
    assert_eq!(f[2].integer, Some(1 - (1 << 95)));
    assert_eq!(f[3].integer, Some(i128::MIN));
    assert_eq!(f[3].range, 12..28);
}

#[test]
fn maximum_unsigned_is_exact_in_fields_and_prints() {
    let r = run(
        r#"
        fn show(u128 n) { builtin::std::print("{} {:X}", n, n); };
        struct Buffer { u128 v[2]; };
        Buffer b @ 0;
        show(b.v[1]);
    "#,
        &[255; 32],
    )
    .unwrap();
    let max = u128::MAX;
    let field = &r.root.children[0].children[0].children[1];
    assert_eq!(field.integer, None);
    assert_eq!(field.value, max.to_string());
    assert_eq!(r.variables.output.text, format!("{max} {max:X}\n"));
    let e = run("u128 n @ 0; u8 s[n + 1] @ $;", &[255; 16]).unwrap_err();
    assert!(e.message.contains("i128"), "{e:?}");
}

#[test]
fn wide_casts_and_outputs_keep_high_bytes() {
    let r = run("u96 a out; s128 b out; a = u96(-1); b = s96(a);", &[0]).unwrap();
    assert_eq!(r.variables.output_bytes("a").unwrap(), vec![255; 12]);
    assert_eq!(r.variables.output_bytes("b").unwrap(), vec![255; 16]);
    assert!(run("u128 a @ 0;", &[0; 15]).is_err());
}

#[test]
fn wide_enum_labels_keep_the_number_for_expressions() {
    let report = run(
        r#"
        enum Etat : s96 { froid = -1, normal, chaud };
        Etat v @ 0;
        builtin::std::print("{}", v == Etat::froid);
    "#,
        &[255; 12],
    )
    .unwrap();
    assert_eq!(report.root.children[0].value, "froid (-1)");
    assert_eq!(report.variables.output.text, "1\n");
}
