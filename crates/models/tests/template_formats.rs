use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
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
fn local(r: &Report, name: &str) -> i128 {
    r.variables
        .locals
        .iter()
        .find(|v| v.path == name)
        .unwrap_or_else(|| panic!("{name}"))
        .value
}

#[test]
fn timestamps_identifiers_and_half_precision_follow_byte_order() {
    let mut bytes = Vec::new();
    bytes.extend(((44u16 << 9) | (2 << 5) | 29).to_le_bytes());
    bytes.extend(((23u16 << 11) | (59 << 5) | 29).to_le_bytes());
    bytes.extend((-1i32).to_le_bytes());
    bytes.extend(0i64.to_le_bytes());
    bytes.extend(116444736000000001u64.to_le_bytes());
    bytes.extend((-1.25f64).to_le_bytes());
    bytes.extend(0u8..16);
    bytes.extend([0x3e, 0]);
    bytes.extend(0u8..16);
    let r = run(
        "DOSDATE day; DOSTIME clock; time_t era; time64_t epoch; FILETIME ft; OLETIME ole;
        GUID id; BigEndian(); HFLOAT half; GUID other;
        local int size=sizeof(GUID)+sizeof(hfloat)+sizeof(FILETIME);",
        &bytes,
    )
    .unwrap();
    let f = &r.root.children;
    for (field, expected) in f.iter().zip([
        "2024-02-29",
        "23:59:58",
        "1969-12-31 23:59:59",
        "1970-01-01 00:00:00",
        "1970-01-01 00:00:00.000000100",
        "1899-12-29 06:00:00",
        "{03020100-0504-0706-0809-0A0B0C0D0E0F}",
        "1.5",
        "{00010203-0405-0607-0809-0A0B0C0D0E0F}",
    ]) {
        assert_eq!(field.value, expected, "{}", field.path);
    }
    assert_eq!(f.len(), 9);
    assert_eq!(local(&r, "size"), 26);
    assert_eq!(
        f[7].kind.unwrap().encode("1.0", 2, f[7].big).unwrap(),
        [0x3c, 0]
    );
}
#[test]
fn invalid_calendar_values_keep_the_next_offset_and_truncation_is_rejected() {
    let r = run(
        "DOSDATE invalid; DOSTIME tm; ubyte tail;",
        &[0, 0, 31, 0, 7],
    )
    .unwrap();
    let f = &r.root.children;
    assert!(f[0].value.contains("0x0000"));
    assert!(f[1].value.contains("0x001F"));
    assert_eq!(f[2].range, 4..5);
    for ty in [
        "GUID", "time64_t", "HFLOAT", "FILETIME", "OLETIME", "DOSDATE", "time_t",
    ] {
        assert!(run(&format!("{ty} v;"), &[0]).is_err(), "{ty}");
    }
}

#[test]
fn opcode_arrays_cover_a_byte_span_and_keep_real_instruction_boundaries() {
    let r = run(
        "DisasmSetMode(DISASM_X86_64);
        Opcode ops[3]; local int count=DisasmNumOps(ops);
        local int pos=startof(ops[1]); local int n=sizeof(ops[0]);
        Opcode thumb <disasm=(DISASM_ARM_32 | DISASM_OPTION_ARM_THUMB)>;
        Opcode last; local int ended=FEof();",
        &[0x89, 0xd8, 0x90, 0, 0xbf, 0x90],
    )
    .unwrap();
    let fields = &r.root.children;
    assert_eq!(fields[0].range, 0..3);
    assert_eq!(fields[0].children[0].value, "mov eax, ebx");
    assert_eq!(fields[0].children[1].range, 2..3);
    assert_eq!(fields[1].value, "nop");
    assert_eq!(fields[1].range, 3..5);
    assert_eq!(fields[2].range, 5..6);
    assert_eq!(local(&r, "count"), 2);
    assert_eq!(local(&r, "pos"), 2);
    assert_eq!(local(&r, "n"), 2);
    assert_eq!(local(&r, "ended"), 1);
}
#[test]
fn opcode_settings_do_not_read_past_a_buffer_or_accept_unknown_modes() {
    let r = run(
        "Opcode a <disasm=(DISASM_X86_32 | DISASM_OPTION_ATT)>; Opcode b <disasm=DISASM_X86_16>;",
        &[0x89, 0xd8, 0x89, 0xd8],
    )
    .unwrap();
    assert_eq!(r.root.children[0].value, "movl %ebx, %eax");
    assert_eq!(r.root.children[1].value, "mov ax, bx");
    for code in [
        "Opcode x;",
        "Opcode a[1] <disasm=DISASM_X86_32>;",
        "DisasmSetMode(DISASM_X86_64 | DISASM_ARM_32); Opcode x;",
        "Opcode a[3] <disasm=DISASM_X86_32>;",
        "ubyte bad <disasm=DISASM_X86_32>;",
    ] {
        assert!(run(code, &[0x89, 0xd8]).is_err(), "{code}");
    }
}

fn text<'a>(r: &'a Report, name: &str) -> &'a str {
    r.variables
        .locals
        .iter()
        .find(|v| v.path == name)
        .unwrap_or_else(|| panic!("{name}"))
        .text
        .as_deref()
        .unwrap()
}

#[test]
fn the_guide_example_combines_narrow_and_wide_strings_dates_and_instructions() {
    let mut bytes = b"HF\0L\0y\0o\0n\0\0\0\x5D\x58\0\x3e".to_vec();
    bytes.extend(0u8..16);
    bytes.extend([0x89, 0xd8, 0x90]);
    let r = run(include_str!("../../../examples/models/formats.bt"), &bytes).unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].range, 0..3);
    assert_eq!(f[1].range, 3..13);
    assert_eq!(f[2].value, "2024-02-29");
    assert_eq!(f[5].range, 33..36);
    assert_eq!(text(&r, "titre"), "\"HF / Lyon\"");
    assert_eq!(local(&r, "longueur"), 9);
    assert_eq!(local(&r, "nombre"), 2);
    assert_eq!(text(&r, "derniere"), "\"nop\"");
}
#[test]
fn utf16_respects_code_unit_boundaries_surrogates_and_trailing_storage() {
    let mut bytes = Vec::new();
    for x in "é😀\0Q".encode_utf16() {
        bytes.extend(x.to_be_bytes());
    }
    bytes.extend([0, 65, 0, 0, 1, 2]);
    let r = run(
        r#"BigEndian(); wchar_t field[5]; wchar_t other[]; wchar_t c;
        local int first=field[0]; local int tail=field[4]; local int pos=startof(field[4]);
        local int n=sizeof(field[3])+sizeof(other)+sizeof(wchar_t);
        local int same=field==L"é😀"; local int units=WStrlen(field);
        local int inRange=exists(field[4]) && !exists(field[5]);"#,
        &bytes,
    )
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].range, 0..10);
    assert_eq!(f[0].value, "\"é😀\"");
    assert_eq!(f[1].range, 10..14);
    assert_eq!(f[2].integer, Some(258));
    for (name, n) in [
        ("first", 233),
        ("tail", 81),
        ("pos", 8),
        ("n", 8),
        ("same", 1),
        ("units", 3),
        ("inRange", 1),
    ] {
        assert_eq!(local(&r, name), n, "{name}");
    }
}

#[test]
fn local_capacity_escapes_comparison_and_termination_are_explicit() {
    let r = run(
        r#"char v[4]; local char s[8]="\101\x42"; s+='C';
        local wstring w=L"é"; w+=L'!'; local wchar_t buffer[6]=w;
        local int match=(s=="ABC" && buffer==L"é!" && v[1]==0 && v[2]==0xFF);
        local string escaped="\a\b\f\n\r\t\v\\\'\"\?\101\x42\0ignore";
        local int count=Strlen(escaped); local int size=sizeof(buffer)+sizeof(s);
        local int byteCount=Strlen(WStringToString(w));
        local int flags=('\?'==63 && '\x41'==65 && '\101'==65 && L'é'==233);"#,
        &[65, 0, 255, 42],
    )
    .unwrap();
    assert_eq!(local(&r, "match"), 1);
    assert_eq!(local(&r, "flags"), 1);
    assert_eq!(local(&r, "count"), 13);
    assert_eq!(local(&r, "size"), 20);
    assert_eq!(local(&r, "byteCount"), 3);
    assert_eq!(text(&r, "s"), "\"ABC\"");
    assert_eq!(text(&r, "buffer"), "\"é!\"");
}

#[test]
fn bad_literals_short_buffers_and_missing_terminators_are_diagnosed() {
    for s in [
        r#"local string s="\x";"#,
        r#"local string s="\777";"#,
        r#"local string s="\q";"#,
        r#"local wchar_t s[2]=L"abc";"#,
        r#"local int x=L'😀';"#,
        "wstring s;",
        "wchar_t s[];",
        "char s[];",
        "wchar_t s[0xffffffffffffffff];",
        r#"const string s="a"; s+="b";"#,
        r#"local char c[1]="A"; c+="B";"#,
    ] {
        assert!(run(s, &[65, 0x01, 65]).is_err(), "{s}");
    }
    let mut request = Request::new(Language::Template, 0..6);
    request.limits.value_bytes = 2;
    assert!(
        language::evaluate(
            "wstring s;",
            &Snapshot::bytes(vec![65, 0, 66, 0, 0, 0]),
            request,
            &mut |_, _| true
        )
        .is_err()
    );
}

#[test]
fn nested_rendered_fields_work_without_an_explicit_size_query() {
    let r = run(
        r#"struct Entry {
        string name;
        GUID id;
        Opcode ops[1] <disasm=DISASM_X86_64>;
        local int n=DisasmNumOps(ops);
        local string info=name+" "+GUIDToString(id)+" "+DisasmOpString(ops[0]);
    } e;"#,
        &[
            b'A', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x90,
        ],
    )
    .unwrap();
    assert_eq!(local(&r, "e.n"), 1);
    assert_eq!(
        text(&r, "e.info"),
        "\"A {00000000-0000-0000-0000-000000000000} nop\""
    );
}
