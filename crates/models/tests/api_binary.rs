use hexaforge_core::Snapshot;
use hexaforge_editor::{lines::Layout, text::Encoding};
use hexaforge_models::language::{self, Language, Request, include, script};
use std::sync::Arc;

fn template(code: &str, data: &[u8]) -> Result<(), language::Error> {
    let source = Snapshot::bytes([&[255][..], data, &[252]].concat());
    let req = Request::new(Language::Template, 1..1 + data.len() as u64);
    language::evaluate(code, &source, req, &mut |_, _| true).map(|_| ())
}

fn edit(code: &str, data: &[u8], locked: bool) -> Result<script::Outcome, language::Error> {
    let bytes = [&[255][..], data, &[252]].concat();
    let source = Snapshot::bytes(bytes.clone());
    let mut req = Request::new(Language::Template, 1..1 + data.len() as u64);
    let editor = Arc::make_mut(&mut req.editor);
    editor.read_only = locked;
    editor.text = Some(Layout {
        encoding: Encoding::Utf8,
        ..Default::default()
    });
    let script = include::prepare_script(code, &include::Sources::new()).unwrap();
    let result = script::run(
        script::Input {
            filename: "edit.1sc",
            script: &script,
            template: None,
            run_before: false,
        },
        &source,
        req,
        &mut |_, _| true,
    );
    assert_eq!(source.slice(0..source.len()).unwrap(), bytes);
    result
}

#[test]
fn scalar_buffers_keep_width_sign_order_and_tail_in_both_endians() {
    template(
        r#"
        ushort field;
        local uchar dst[9];
        Memset(dst,0xaa,9);
        Assert(ConvertDataToBytes(field,dst)==2);
        Assert(dst[0]==0x12 && dst[1]==0x34 && dst[2]==0xaa);
        BigEndian();
        Assert(ConvertDataToBytes(field,dst)==2 && dst[0]==0x34 && dst[1]==0x12);
        Assert(ConvertDataToBytes(SwapBytes(field),dst)==2 && dst[0]==0x12 && dst[1]==0x34);
        Assert(ConvertDataToBytes((short)-2,dst)==2 && dst[0]==255 && dst[1]==254);
        Assert(ConvertDataToBytes((hfloat)-2.5,dst)==2 && dst[0]==0xc1 && dst[1]==0);
        Assert(ConvertBytesToHFloat(dst)==-2.5);
        Assert(ConvertDataToBytes((float)3.5,dst)==4 && dst[0]==0x40 && dst[1]==0x60);
        Assert(ConvertBytesToFloat(dst)==3.5 && dst[4]==0xaa);
        Assert(ConvertDataToBytes(ConvertBytesToFloat(dst),dst)==4);
        LittleEndian();
        Assert(ConvertDataToBytes((double)-0.25,dst)==8);
        Assert(dst[0]==0 && dst[6]==0xd0 && dst[7]==0xbf && dst[8]==0xaa);
        Assert(ConvertBytesToDouble(dst)==-0.25);
        Assert(ConvertDataToBytes(dst[6],dst)==1 && dst[0]==0xd0);
        Assert(FTell()==2);
    "#,
        &[0x12, 0x34],
    )
    .unwrap();
}

#[test]
fn mapped_bytes_and_indices_are_evaluated_once() {
    template(
        r#"
        uchar bytes[4];
        local int calls=0;
        int idx(){calls++; return 2;}
        local uchar out[5];
        Assert(ConvertBytesToFloat(bytes)==1.5);
        Assert(ConvertDataToBytes(bytes[idx()],out)==1 && calls==1);
        Assert(out[0]==0xc0);
        Assert(ConvertDataToBytes(SwapBytes(SwapBytes(bytes[idx()])),out)==1 && calls==2);
        Assert(function_exists(ConvertBytesToHFloat) && !function_exists(WriteFloat));
    "#,
        &[0, 0, 0xc0, 0x3f],
    )
    .unwrap();
}

#[test]
fn malformed_buffers_are_rejected_without_reinterpreting_wide_or_short_inputs() {
    for s in [
        "local uchar t[3]; ConvertBytesToFloat(t);",
        "local wchar_t t[8]; ConvertBytesToDouble(t);",
        "local uchar t[2]; ConvertDataToBytes((float)1,t);",
        "local uchar t[2]; Memset(t,255,2); ConvertBytesToHFloat(t);",
        "local string t; ConvertDataToBytes(1,t);",
        "local uchar t[4]; ConvertDataToBytes(t,123);",
        "ConvertDataToBytes((uchar)1,input);",
        "ConvertBytesToFloat();",
        "WriteFloat(0,1.25);",
    ] {
        assert!(
            template(&format!("uchar input[4]; {s}"), &[0; 4]).is_err(),
            "{s}"
        );
    }
}

#[test]
fn script_float_writes_are_visible_without_publishing_the_source() {
    let result = edit(
        r#"
        Assert(function_exists(WriteFloat) && function_exists(OverwriteBytes));
        BigEndian(); WriteHFloat(0,1.5); WriteFloat(2,-2.5);
        LittleEndian(); WriteDouble(6,0.125);
        Assert(ReadDouble(6)==0.125 && FTell()==0);
        BigEndian();
        Assert(ReadHFloat(0)==1.5 && ReadFloat(2)==-2.5);
    "#,
        &[0x77; 14],
        false,
    )
    .unwrap();
    let expected = [
        &[255, 0x3e, 0][..],
        &(-2.5f32).to_be_bytes(),
        &0.125f64.to_le_bytes(),
        &[252],
    ]
    .concat();
    assert_eq!(result.snapshot.slice(0..16).unwrap(), expected);
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| c.after.clone())
            .collect::<Vec<_>>(),
        vec![1..9, 9..15]
    );
    assert!(result.changes.iter().all(|c| c.before == c.after));
    let result = edit(
        include_str!("../../../examples/scripts/etalonnage.1sc"),
        include_bytes!("../../../examples/models/vecteur.hfv"),
        false,
    )
    .unwrap();
    assert_eq!(
        result.snapshot.slice(1..9).unwrap(),
        [1.5f32.to_be_bytes(), 2.0f32.to_be_bytes()].concat()
    );
}

#[test]
fn strings_stop_at_zero_binary_writes_preserve_it_and_text_queries_follow_edits() {
    let result = edit(
        r#"
        Assert(TextGetNumLines()==1);
        char buf[5]="x\0z\n";
        WriteBytes(buf,0,4);
        Assert(TextGetNumLines()==2 && TextLineToAddress(1)==4);
        WriteString(4,"A\0B");
        BigEndian(); WriteWString(6,L"é🐟\0z");
        LittleEndian(); WriteWString(12,L"é");
        OverwriteBytes(15,2);
        OverwriteBytes(17,2,0xee);
        WriteBytes(buf,20,0);
        Assert(TextGetNumLines()==2);
    "#,
        &[0x21; 20],
        false,
    )
    .unwrap();
    assert_eq!(
        result.snapshot.slice(1..21).unwrap(),
        [
            b'x', 0, b'z', 10, b'A', 33, 0, 0xe9, 0xd8, 0x3d, 0xdc, 0x1f, 0xe9, 0, 33, 0, 0, 0xee,
            0xee, 33
        ]
    );
}

#[test]
fn script_refuses_readonly_overflow_truncation_and_invalid_bytes() {
    for code in [
        "WriteHFloat(0,1);",
        "WriteFloat(0,1);",
        "WriteDouble(0,1);",
        "WriteString(0,\"ok\");",
        "WriteWString(0,L\"ok\");",
        "OverwriteBytes(0,2);",
        "uchar b[3]; WriteBytes(b,0,2);",
    ] {
        assert!(
            edit(code, &[0; 8], true)
                .err()
                .unwrap()
                .to_string()
                .contains("lecture seule"),
            "{code}"
        );
    }
    for code in [
        "WriteHFloat(0,1e20);",
        "WriteFloat(0,1e50);",
        "WriteDouble(1,1);",
        "WriteString(8,\"ab\");",
        "WriteWString(7,L\"é\");",
        "OverwriteBytes(0,-1);",
        "OverwriteBytes(0,1,256);",
        "OverwriteBytes(0,65537);",
        "OverwriteBytes(1,8);",
        "uchar b[2]; WriteBytes(b,0,3);",
        "wchar_t w[2]; WriteBytes(w,0,2);",
        "WriteFloat(0,1); Assert(false);",
    ] {
        assert!(edit(code, &[0; 8], false).is_err(), "{code}");
    }
}

#[test]
fn signed_unsigned_and_quad_names_share_the_typed_preview_and_preserve_ftell() {
    let result = edit(
        r#"
        LittleEndian();
        WriteInt(0,-2);
        Assert(ReadByte()==-2 && ReadShort()==-2 && ReadInt()==-2);
        Assert(ReadUInt(0)==4294967294 && FTell()==0);
        WriteInt64(0,-3);
        Assert(ReadInt64()==-3 && ReadQuad()==-3);
        WriteUInt64(0,0x8000000000000000);
        Assert(ReadUInt64()==0x8000000000000000 && ReadUQuad()==ReadUInt64());
        BigEndian();
        WriteQuad(0,-5);
        Assert(ReadInt64(0)==-5 && ReadByte(7)==-5);
        WriteUQuad(0,0x8877665544332211);
        Assert(ReadUInt64()==0x8877665544332211 && ReadUInt()==0x88776655 && FTell()==0);
    "#,
        &[0; 8],
        false,
    )
    .unwrap();
    assert!(!result.changes.is_empty());
    assert!(edit("WriteInt64(1,-1);", &[0; 8], false).is_err());
    assert!(edit("WriteUQuad(0,1);", &[0; 8], true).is_err());
}
