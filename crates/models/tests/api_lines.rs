use hexaforge_core::Snapshot;
use hexaforge_editor::{lines::Layout, text::Encoding};
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};
use std::sync::Arc;

fn run(code: &str, data: &[u8], encoding: Option<Encoding>) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([b"before\n".as_slice(), data, b"\nafter"].concat());
    let mut request = Request::new(Language::Template, 7..7 + data.len() as u64);
    Arc::make_mut(&mut request.editor).text = encoding.map(|encoding| Layout {
        words: false,
        encoding,
        tab: 4,
        columns: 11,
    });
    let code = format!("{code}\nubyte marker;");
    language::evaluate(&code, &source, request, &mut |_, _| true)
}

#[test]
fn logical_lines_crlf_tabs_and_multibyte_columns_are_relative_to_the_analysed_range() {
    let code = r#"
        Assert(TextGetNumLines()==4);
        Assert(TextLineToAddress(0)==0 && TextLineToAddress(1)==7);
        Assert(TextAddressToLine(5)==0 && TextAddressToLine(6)==0 && TextAddressToLine(7)==1);
        Assert(TextAddressToColumn(1)==1 && TextAddressToColumn(2)==4 && TextAddressToColumn(3)==4);
        Assert(TextAddressToColumn(4)==5 && TextColumnToAddress(0,4)==2);
        Assert(TextColumnToAddress(0,2)==1 && TextColumnToAddress(0,99)==4);
        Assert(TextGetLineSize(0)==7 && TextGetLineSize(0,false)==5);
        Assert(TextGetLineSize(1)==1 && TextGetLineSize(1,0)==0);
        Assert(TextGetLineSize(2)==3 && TextGetLineSize(3)==0);
        Assert(TextGetLineSize(4)==-1 && TextLineToAddress(-1)==-1);
        Assert(TextAddressToLine(11)==-1 && TextAddressToColumn(-1)==-1);
        Assert(TextColumnToAddress(4,0)==-1 && TextColumnToAddress(0,-1)==-1);
        local char buf[10];
        Assert(TextReadLine(buf,0,9,false)==5 && buf=="A\téB");
        Assert(TextReadLine(buf,0,9)==7 && buf=="A\téB\r\n");
        Assert(TextReadLine(buf,0,2)==2 && buf=="A\t");
        Assert(TextReadLine(buf,9,9)==0 && buf=="");
        Assert(FTell()==0);
    "#;
    run(code, "A\téB\r\n\nOK\n".as_bytes(), Some(Encoding::Utf8)).unwrap();
}

#[test]
fn wide_lines_skip_the_bom_and_do_not_split_surrogate_pairs() {
    for encoding in [
        Encoding::Utf8,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf32Be,
    ] {
        let start = encoding.bom().len();
        let data = [encoding.bom(), &encoding.bytes("é🐟\r\nC").unwrap()].concat();
        let code = format!(
            r#"
            Assert(TextGetNumLines()==2 && TextLineToAddress(0)=={start});
            Assert(TextGetLineSize(0)=={} && TextGetLineSize(0,false)=={});
            local wchar_t w[12];
            Assert(TextReadLineW(w,0,10)==5 && w==L"é🐟\r\n");
            Assert(TextReadLineW(w,0,10,0)==3 && w==L"é🐟");
            Assert(TextReadLineW(w,0,2)==1 && w==L"é");
            Assert(TextReadLineW(w,1,1)==1 && w==L"C");
        "#,
            encoding.bytes("é🐟\r\n").unwrap().len(),
            encoding.bytes("é🐟").unwrap().len()
        );
        run(&code, &data, Some(encoding)).unwrap();
    }
}

#[test]
fn includes_whole_wrapped_lines_and_keeps_raw_embedded_zero() {
    let text = format!("{}\r\nx\0y", "z".repeat(12_000));
    run(
        r#"
        Assert(TextGetNumLines()==2 && TextGetLineSize(0)==12002);
        Assert(TextGetLineSize(0,0)==12000 && TextColumnToAddress(0,9000)==9000);
        Assert(TextAddressToColumn(11990)==11990 && TextAddressToLine(11990)==0);
        Assert(TextLineToAddress(1)==12002 && TextColumnToAddress(0,99999)==11999);
        local char b[4]; local int size=TextReadLine(b,1,4);
        Assert(size==3 && b[1]==0 && b[2]==121);
    "#,
        text.as_bytes(),
        Some(Encoding::Utf8),
    )
    .unwrap();
}

#[test]
fn hex_view_invalid_arguments_and_small_buffers() {
    run(r#"
        Assert(TextGetNumLines()==-1 && TextGetLineSize(0)==-1 && TextLineToAddress(0)==-1);
        Assert(TextAddressToColumn(0)==-1 && TextColumnToAddress(0,0)==-1 && TextAddressToLine(0)==-1);
        local char b[6]="hello"; Assert(TextReadLine(b,0,4)==0 && b=="");
    "#,b"1234",None).unwrap();
    for code in [
        "TextGetNumLines(1);",
        "TextAddressToLine();",
        "TextGetLineSize(0,1,2);",
        "local char b[2]; TextReadLineW(b,0,2);",
        "local char b[2]; TextReadLine(b,0,4);",
        "local char b[6]; TextReadLine(b,0,-1);",
    ] {
        assert!(run(code, b"abcd", Some(Encoding::Utf8)).is_err(), "{code}");
    }
}

#[test]
fn file_interface_and_character_set_follow_the_captured_view() {
    for (enc, interface, charset) in [
        (None, "Hex", "ASCII"),
        (Some(Encoding::Utf8), "Text", "UTF8"),
        (Some(Encoding::Utf16Be), "Unicode", "UNICODE"),
        (
            Some(Encoding::Legacy(hexaforge_core::charset::Page::Ebcdic)),
            "Text",
            "EBCDIC",
        ),
    ] {
        run(&format!("Assert(GetFileInterface()==\"{interface}\" && GetFileCharSet()==CHARSET_{charset});"),b"xx",enc).unwrap();
    }
}
