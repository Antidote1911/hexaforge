use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

// Two guards outside the selection cannot be read, even at EOF.
fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[0xAA, 0xBB][..], data, &[0, 0]].concat());
    language::evaluate(
        code,
        &source,
        Request::new(Language::Template, 2..data.len() as u64 + 2),
        &mut |_, _| true,
    )
}
fn local(r: &Report, name: &str) -> i128 {
    r.variables
        .locals
        .iter()
        .find(|v| v.path == name)
        .unwrap_or_else(|| panic!("{name}"))
        .value
}
fn text<'a>(r: &'a Report, name: &str) -> &'a str {
    r.variables
        .locals
        .iter()
        .find(|v| v.path == name)
        .unwrap()
        .text
        .as_deref()
        .unwrap()
}

#[test]
fn example_preserves_the_cursor_during_lookahead() {
    let r = run(
        include_str!("../../../examples/models/lectures.bt"),
        b"\x02AB\r\n\0\0C\0\0\x90\xc3\x7f",
    )
    .unwrap();
    assert_eq!(text(&r, "titre"), r#""AB""#);
    assert_eq!(text(&r, "apercu"), r#""C""#);
    assert_eq!(text(&r, "instruction"), r#""nop""#);
    assert_eq!(local(&r, "octets"), 1);
    assert_eq!(local(&r, "longueur"), 5);
    assert_eq!(local(&r, "unites"), 2);
    assert_eq!(r.root.children[1].range, 3..8);
    assert_eq!(r.root.children[3].range, 13..14);
    assert_eq!(r.root.children[4].integer, Some(127));
}

#[test]
fn lines_and_lengths_honour_crlf_nul_eof_and_explicit_limits() {
    let r = run(
        r#"local int a=ReadLine(0)=="abc\r\n";
          local int b=ReadLine(0,-1,false)=="abc";
          local int c=ReadLine(0,4)=="abc\r";
          local int d=ReadLine(5)=="d\r";
          local int e=ReadLine(7)=="e\n";
          local int f=ReadLine(9)=="f";
          local int g=ReadStringLength(9);
          local int h=ReadStringLength(0,4);
          local int i=ReadStringLength(11);
          local int j=ReadString(FileSize())=="";
          local int k=ReadString(11,0)=="";
          local int l=ReadString(11)=="xy";
          ubyte first;"#,
        b"abc\r\nd\re\nf\0xy",
    )
    .unwrap();
    for key in ["a", "b", "c", "d", "e", "f", "j", "k", "l"] {
        assert_eq!(local(&r, key), 1, "{key}");
    }
    assert_eq!(local(&r, "g"), 2);
    assert_eq!(local(&r, "h"), 4);
    assert_eq!(local(&r, "i"), 2);
    assert_eq!(r.root.children[0].range, 2..3);
}

#[test]
fn wide_length_uses_code_units_and_tracks_endian_changes() {
    let r = run(
        r#"local int n=ReadWStringLength(0);
        local int cap=ReadWStringLength(0,2);
        local int check=ReadWLine(0)==L"😀\n";
        local int le=IsLittleEndian() && !IsBigEndian();
        BigEndian(); local int be=IsBigEndian() && !IsLittleEndian();
        local int tail=ReadWString(8)==L"à";
        ushort first;"#,
        &[0x3D, 0xD8, 0, 0xDE, 10, 0, 0, 0, 0, 0xE0],
    )
    .unwrap();
    assert_eq!(local(&r, "n"), 4);
    assert_eq!(local(&r, "cap"), 2);
    for key in ["check", "le", "be", "tail"] {
        assert_eq!(local(&r, key), 1, "{key}");
    }
}

#[test]
fn signed_skip_and_quad_aliases_are_relative_to_the_selection() {
    let r = run(
        "FSkip(8); local int eof=FEof(); FSkip(-8);
        local int64 a=ReadQuad(); local uint64 b=ReadUQuad(0); ubyte head;
        FSkip(4); ubyte tail;",
        &[255; 8],
    )
    .unwrap();
    assert_eq!(local(&r, "eof"), 1);
    assert_eq!(local(&r, "a"), -1);
    assert_eq!(local(&r, "b"), i128::from(u64::MAX));
    assert_eq!(r.root.children[1].range, 7..8);
}

#[test]
fn bit_state_is_observable_without_flushing_the_current_storage_unit() {
    let r = run(
        "local int a=IsBitfieldPaddingEnabled() && !IsBitfieldLeftToRight();
        BitfieldLeftToRight(); int x:5; local int b=BitfieldGetCurrentShift();
        int y:12; local int c=BitfieldGetCurrentShift();
        short z:2; local int d=BitfieldGetCurrentShift();
        BitfieldDisablePadding(); short w:3; ubyte q:7;
        local int e=BitfieldGetCurrentShift();
        local int f=!IsBitfieldPaddingEnabled() && IsBitfieldLeftToRight();
        FSeek(0); local int g=BitfieldGetCurrentShift();",
        &[0; 8],
    )
    .unwrap();
    for (key, n) in [
        ("a", 1),
        ("b", 5),
        ("c", 17),
        ("d", 2),
        ("e", 2),
        ("f", 1),
        ("g", 0),
    ] {
        assert_eq!(local(&r, key), n, "{key}");
    }
}

#[test]
fn incomplete_opcode_returns_an_empty_result_and_requires_a_mode() {
    let r = run(
        r#"local int initial=DisasmGetMode();
        DisasmSetMode(DISASM_X86_64);
        local int set=DisasmGetMode()==DISASM_X86_64;
        local int n=DisasmOpSizeFromFile(0);
        local int ok=DisasmOpStringFromFile(0)=="";
        local int atEnd=DisasmOpSizeFromFile(FileSize()); ubyte tag;"#,
        &[0x0F],
    )
    .unwrap();
    for (key, n) in [
        ("initial", 0),
        ("set", 1),
        ("n", 0),
        ("ok", 1),
        ("atEnd", 0),
    ] {
        assert_eq!(local(&r, key), n, "{key}");
    }
}

#[test]
fn errors_cannot_fall_back_to_data_beyond_the_selection() {
    for code in [
        "FSkip(-1);",
        "FSkip(2);",
        "local string s=ReadString(2);",
        "local wstring w=ReadWString(0);",
        "local int n=ReadStringLength(0,-2);",
        "local string s=ReadLine();",
        "local string s=ReadString(0,2,true);",
        "local int n=DisasmOpSizeFromFile(0);",
        "local int n=IsBigEndian(1);",
        "local int n=ReadUQuad();",
    ] {
        assert!(run(&format!("{code} ubyte z;"), b"x").is_err(), "{code}");
    }
    assert!(run("local int n=ReadStringLength(0); ubyte tag;", &[1; 4097]).is_err());
    let r = run("local int n=ReadStringLength(0,16); ubyte tag;", &[1; 4097]).unwrap();
    assert_eq!(local(&r, "n"), 16);
}
