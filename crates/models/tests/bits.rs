use hexaforge_core::Snapshot;
use hexaforge_models::{
    Change, Control, Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(data.to_vec()),
        Request::new(Language::Template, 0..data.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn padded_bit_order_can_differ_from_byte_order_and_reset_on_endian_change() {
    for (endian, dir, raw, first, second, expected) in [
        (
            "LittleEndian",
            "BitfieldLeftToRight",
            [0x34, 0x12],
            1,
            2,
            12..16,
        ),
        (
            "BigEndian",
            "BitfieldRightToLeft",
            [0x12, 0x34],
            4,
            3,
            12..16,
        ),
        ("BigEndian", "BitfieldLeftToRight", [0x12, 0x34], 1, 2, 0..4),
        (
            "LittleEndian",
            "BitfieldRightToLeft",
            [0x34, 0x12],
            4,
            3,
            0..4,
        ),
    ] {
        let code = format!("{endian}(); {dir}(); ushort a:4; ushort b:4; BigEndian(); ubyte c:4;");
        let r = run(&code, &[raw[0], raw[1], 0xA2]).unwrap();
        let f = &r.root.children;
        assert_eq!(f[0].integer, Some(first));
        assert_eq!(f[0].bits(), expected);
        assert_eq!(f[1].integer, Some(second));
        assert_eq!(f[2].integer, Some(10));
    }
}

#[test]
fn unpadded_structs_continue_at_the_next_bit_and_only_align_for_full_bytes() {
    for (dir, bytes) in [
        ("BitfieldRightToLeft", [0b11010001, 0b00000011, 0xF9]),
        ("BitfieldLeftToRight", [0b00101011, 0b11000000, 0xF9]),
    ] {
        let code = format!(
            "BitfieldDisablePadding(); {dir}(); typedef struct {{ ubyte n:3; }} S; S a[2]; ushort m:4; ubyte tail;"
        );
        let r = run(&code, &bytes).unwrap();
        let f = &r.root.children;
        let a = &f[0].children;
        assert_eq!(a[0].children[0].integer, Some(1));
        assert_eq!(a[1].range, 0..1);
        assert_eq!(a[1].children[0].integer, Some(2));
        assert_eq!(f[1].bits(), 6..10);
        assert_eq!(f[1].integer, Some(15));
        assert_eq!(f[2].range, 2..3);
        assert_eq!(f[2].integer, Some(249));
    }
    assert!(run("BitfieldDisablePadding(); ushort a:9;", &[0]).is_err());
    let r = run(
        "BitfieldDisablePadding(); uint x:4; BitfieldEnablePadding(); ushort y:2; ubyte tail;",
        &[2, 1, 0, 9],
    )
    .unwrap();
    assert_eq!(r.root.children[2].range, 3..4);
}

#[test]
fn inline_enum_anonymous_padding_auto_checkboxes_and_cross_byte_flags() {
    let code = include_str!("../../../examples/models/bits.bt");
    let r = run(code, &[0xD5, 0x79, 7]).unwrap();
    let f = &r.root.children;
    assert_eq!(f.len(), 7);
    assert_eq!(f[0].value, "Alerte (3)");
    assert!(matches!(f[1].control, Some(Control::Check(false))));
    assert_eq!(f[2].bits(), 5..9);
    assert_eq!(f[2].value, "Distant | Prioritaire");
    assert_eq!(
        f[2].encode_change(Change::Flags(5), &[0xD5, 0x79]).unwrap(),
        [0xD2, 0xF9]
    );
    assert_eq!(f[3].integer, Some(121));
    assert!(f[4].control.is_none());
    assert!(matches!(f[5].control, Some(Control::Check(true))));
    assert_eq!(f[6].encode_change(Change::Check(false), &[7]).unwrap(), [3]);
}

#[test]
fn packed_enum_constants_are_available_in_nested_conditions() {
    let code = "typedef struct { enum <ubyte> E { Off=0, On=2 } mode:2; ubyte : 6; if(mode==On) { ubyte extra; } } Record; Record r; BitfieldSetAutoCheckBox(false); local int n=BitfieldGetAutoCheckBox();";
    let r = run(code, &[2, 17]).unwrap();
    let f = &r.root.children[0].children;
    assert_eq!(f[0].value, "On (2)");
    assert_eq!(f[1].integer, Some(17));
    assert_eq!(r.variables.locals[0].value, 0);
}

#[test]
fn a_misaligned_64_bit_flag_span_preserves_its_two_neighbors() {
    let r=run("typedef enum <uint64> { Low=1, High=0x8000000000000000 } F <edit=flags>; BitfieldDisablePadding(); ubyte x:3; F f:64; ubyte y:5;",&[255;9]).unwrap();
    let f = &r.root.children[1];
    assert_eq!(f.range, 0..9);
    let mut expected = [255; 9];
    expected[0] = 0xF7;
    expected[8] = 0xFB;
    assert_eq!(
        f.encode_change(Change::Flags(0), &[255; 9]).unwrap(),
        expected
    );
}
