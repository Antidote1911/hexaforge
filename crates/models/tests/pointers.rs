use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    let mut buffer = vec![0xff; 5];
    buffer.extend_from_slice(data);
    buffer.extend_from_slice(&[0x5a; 32]);
    language::evaluate(
        code,
        &Snapshot::bytes(buffer),
        Request::new(Language::Pattern, 5..5 + data.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn station_addresses_are_separate_from_targets() {
    let r = run(
        include_str!("../../../examples/models/pointeurs.hexpat"),
        include_bytes!("../../../examples/models/pointeurs.bin"),
    )
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].range, 5..7);
    assert_eq!(f[0].pointer_target, Some(13));
    assert_eq!(f[0].children[0].range, 13..29);
    assert_eq!(f[0].label(), "Station");
    assert_eq!(f[1].range, 7..8);
    assert_eq!(f[2].range, 8..10);
    assert_eq!(f[2].at(29).unwrap().integer, Some(-37));
    assert_eq!(r.root.at(33).unwrap().path, "mesures[2]");
    assert_eq!(
        r.variables.output.text,
        "Station A1B2C3D4E5F61234567890AB · 3 mesures\n"
    );
}

#[test]
fn relative_pointer_uses_signed_value_and_advances_by_one_byte() {
    let r = run(
        r#"
        fn Rel(u128) { return 4; };
        u8 *p : s8 @ 4 [[pointer_base("Rel")]];
        u8 suite @ $;
        fn base(s8 offset) { return 4 - offset; };
        u8 *q : s8 @ 4 [[pointer_base("base")]];
        builtin::std::print("{} {} {}", p, suite, q);
    "#,
        &[0, 93, 0, 0, 253, 17],
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "93 17 253\n");
    assert_eq!(r.root.children[1].range, 10..11);
}

#[test]
fn member_access_and_array_byte_order_are_independent() {
    let r = run(
        r#"
        struct C { u8 y; be u16 *array[2] : le u16; };
        struct B { C *c : u8; };
        B b @ 0;
        builtin::std::print("{} {}", b.c.y, b.c.array[1]);
    "#,
        &[2, 0, 13, 5, 0, 0, 1, 1, 2],
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "13 258\n");
    assert_eq!(r.root.children[0].range, 5..6);
}

#[test]
fn invalid_addresses_cannot_escape_the_active_source() {
    for s in [
        "u8 *p : s8 @ 0;",
        "u8 *p : u8 @ 0;",
        "u16 *p : u8 @ 1;",
        "u8 *p : float @ 0;",
        r#"u8 p @ 0 [[pointer_base("absent")]];"#,
        r#"fn base(u8 a) { }; u8 *p : u8 @ 0 [[pointer_base("base")]];"#,
    ] {
        assert!(run(s, &[255, 2, 7]).is_err(), "{s}");
    }
    let r = run("try { u8 *bad : u8 @ 0; } catch { u8 ok @ 1; }", &[255, 10]).unwrap();
    assert_eq!(r.root.children[0].integer, Some(10));
    let err = run("struct Loop { Loop *next : u8; }; Loop head @ 0;", &[0]).unwrap_err();
    assert!(err.message.to_lowercase().contains("profond"), "{err:?}");
}

#[test]
fn targets_in_computed_sections_stay_in_the_section() {
    let r = run(
        r#"
        auto id = builtin::std::mem::create_section("table");
        builtin::std::mem::copy_value_to_section("ABC", id, 63);
        u8 *p : u8 @ 63 in id;
        u8 cursor @ $;
        builtin::std::print("{}", p);
    "#,
        &[0],
    )
    .unwrap();
    assert_eq!(
        r.variables.sections.computed[&1].fields[0].pointer_target,
        Some(65)
    );
    assert_eq!(r.variables.output.text, "67\n");
    assert_eq!(r.root.children[0].range, 5..6);
}
