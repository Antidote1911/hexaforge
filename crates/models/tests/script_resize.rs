use hexaforge_core::{Access, Document, Snapshot};
use hexaforge_editor::{lines::Layout, text::Encoding};
use hexaforge_models::language::{self, Language, Request, include, script};
use std::ops::Range;
use std::sync::Arc;

fn run(
    data: &Snapshot,
    range: Range<u64>,
    code: &str,
    encoding: Option<Encoding>,
    access: Access,
    template: Option<&str>,
) -> Result<script::Outcome, language::Error> {
    let mut req = Request::new(Language::Template, range);
    let editor = Arc::make_mut(&mut req.editor);
    editor.resizable = access.capabilities().resize;
    editor.read_only = !access.capabilities().overwrite;
    editor.text = encoding.map(|encoding| Layout {
        encoding,
        ..Default::default()
    });
    editor.template = "vue.bt".into();
    let files = include::Sources::new();
    let template = template.map(|code| include::prepare(code, &files, Language::Template).unwrap());
    let source = include::prepare_script(code, &files).unwrap();
    script::run(
        script::Input {
            filename: "mise-a-jour.1sc",
            script: &source,
            template: template.as_ref(),
            run_before: false,
        },
        data,
        req,
        &mut |_, _| true,
    )
}

fn whole(doc: &Document, code: &str) -> script::Outcome {
    run(
        doc.snapshot(),
        0..doc.len(),
        code,
        Some(Encoding::Utf8),
        Access::Resizable,
        None,
    )
    .unwrap()
}

#[test]
fn empty_document_grows_with_writes_and_can_be_cleared_again() {
    let mut doc = Document::default();
    let output = whole(
        &doc,
        r#"
        Assert(FileSize()==0 && FEof());
        WriteString(0,"HF"); Assert(FileSize()==2 && ReadUByte(1)==70);
        WriteUShort(2,513);
        OverwriteBytes(3,3,7);
        InsertBytes(FileSize(),2);
        Assert(FileSize()==8 && ReadUByte(6)==0 && !FEof());
    "#,
    );
    assert_eq!(
        output.changes,
        vec![script::Change {
            before: 0..0,
            after: 0..8
        }]
    );
    output.apply(&mut doc, "Script").unwrap();
    assert_eq!(
        doc.snapshot().slice(0..8).unwrap(),
        [72, 70, 1, 7, 7, 7, 0, 0]
    );
    assert!(output.apply(&mut doc, "Script").is_err());
    let clear = whole(
        &doc,
        "DeleteBytes(0,FileSize()); Assert(FEof() && FileSize()==0);",
    );
    assert_eq!(
        clear.changes,
        vec![script::Change {
            before: 0..8,
            after: 0..0
        }]
    );
    clear.apply(&mut doc, "Script").unwrap();
    assert!(doc.is_empty());
    assert!(doc.undo().is_some());
    assert_eq!(doc.len(), 8);
    assert!(doc.undo().is_some());
    assert!(doc.is_empty());
}

#[test]
fn partial_target_never_exposes_the_suffix_and_template_requires_a_fresh_binding() {
    let mut doc = Document::from_bytes(b"--abcd++".to_vec(), Access::Resizable);
    let go = |code| {
        run(
            doc.snapshot(),
            2..6,
            code,
            Some(Encoding::Utf8),
            Access::Resizable,
            Some("uchar first;"),
        )
    };
    for s in [
        "DeleteBytes(2,3);",
        "WriteUByte(4,9);",
        "InsertBytes(5,2);",
        "RunTemplate(); DeleteBytes(0,1); first=0;",
        "DeleteBytes(1,3); ReadUByte(1);",
        "int shrink(){DeleteBytes(0,3);return 1;} ReadUByte(shrink());",
        "DeleteBytes(1,1);WriteUShort(2,5);",
    ] {
        assert!(go(s).is_err(), "{s}");
    }
    let output = go(r#"
        RunTemplate();
        void grow(){InsertBytes(1,3,33);}
        grow(); Assert(FileSize()==7 && ReadUByte(6)==100);
        DeleteBytes(0,1); Assert(FileSize()==6 && ReadUByte(5)==100);
        RunTemplate(); Assert(first==33);
        InsertBytes(FileSize(),1,46);
    "#)
    .unwrap();
    output.apply(&mut doc, "Script").unwrap();
    assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), b"--!!!bcd.++");
    doc.undo();
    assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), b"--abcd++");
}

#[test]
fn different_lengths_preserve_original_linefeeds_bom_and_neighboring_characters() {
    for encoding in [
        Encoding::Utf8,
        Encoding::Utf16Le,
        Encoding::Utf16Be,
        Encoding::Utf32Le,
        Encoding::Utf32Be,
    ] {
        let start = encoding.bom();
        let data = Snapshot::bytes([start, &encoding.bytes("a\r\nlongue\nfin").unwrap()].concat());
        let code = r#"
            Assert(TextGetNumLines()==3);
            TextWriteLineW(L"été 🐟",0,false);
            TextWriteLineW(L"X\r\n",1);
            TextWriteLineW(L"",2,false);
            Assert(TextGetNumLines()==3);
            Assert(TextGetLineSize(2)==0);
            wchar_t s[24];
            TextReadLineW(s,0,22); Assert(s==L"été 🐟\r\n");
        "#;
        let output = run(
            &data,
            0..data.len(),
            code,
            Some(encoding),
            Access::Resizable,
            None,
        )
        .unwrap();
        assert_eq!(
            output.snapshot.slice(0..output.snapshot.len()).unwrap(),
            [start, &encoding.bytes("été 🐟\r\nX\r\n").unwrap()].concat()
        );
    }
}

#[test]
fn resizing_denied_and_bad_line_arguments_fail_before_publication() {
    let s = Snapshot::bytes(b"abc\r\n".to_vec());
    let run_as = |code, access, encoding| run(&s, 0..5, code, encoding, access, None);
    for code in [
        "InsertBytes(0,1);",
        "DeleteBytes(1,1);",
        "WriteString(5,\"z\");",
        "TextWriteLine(\"xy\",0,false);",
    ] {
        for access in [Access::ReadOnly, Access::FixedSize] {
            assert!(
                run_as(code, access, Some(Encoding::Utf8)).is_err(),
                "{code}"
            );
        }
    }
    for code in [
        r#"TextWriteLine("x",0);"#,
        r#"TextWriteLine("x\n",0,false);"#,
        r#"TextWriteLine("x\nz\n",0);"#,
        r#"TextWriteLine("x\n",2);"#,
        r#"TextWriteLineW("x\n",0);"#,
        r#"TextWriteLine("x\n",0,1,2);"#,
        "InsertBytes(0,65537);",
        "DeleteBytes(0,-1);",
    ] {
        assert!(
            run_as(code, Access::Resizable, Some(Encoding::Utf8)).is_err(),
            "{code}"
        );
    }
    let code = r#"TextWriteLine("xyz",0,false);"#;
    assert!(run_as(code, Access::Resizable, None).is_err());
    let fixed = run_as(code, Access::FixedSize, Some(Encoding::Utf8)).unwrap();
    assert_eq!(fixed.snapshot.slice(0..5).unwrap(), b"xyz\r\n");
    assert_eq!(s.slice(0..5).unwrap(), b"abc\r\n");
}

#[test]
fn inserted_and_removed_bytes_preserve_moving_endpoints_and_cancel_cleanly() {
    let mut doc = Document::from_bytes(b"0123456789".to_vec(), Access::Resizable);
    doc.pin(false, 3).unwrap();
    doc.pin(true, 8).unwrap();
    let result = whole(
        &doc,
        "InsertBytes(1,2,42); DeleteBytes(7,2); WriteByte(9,65);",
    );
    assert_eq!(result.changes.len(), 3);
    result.apply(&mut doc, "Script").unwrap();
    assert_eq!(doc.snapshot().slice(0..10).unwrap(), b"0**123478A");
    assert_eq!(doc.pins(), [Some(5), Some(8)]);
    doc.undo();
    assert_eq!(doc.pins(), [Some(3), Some(8)]);
    let cleared = whole(&doc, "InsertBytes(1,5,97); DeleteBytes(1,5);");
    assert!(cleared.changes.is_empty());
}

#[test]
fn small_insertion_into_a_five_gib_snapshot_reviews_only_the_new_bytes() {
    let n = 5u64 << 30;
    let s = Snapshot::repeated(vec![7], n).unwrap();
    let result = run(
        &s,
        0..n,
        "InsertBytes(2,3,9); WriteUByte(FileSize()-1,42);",
        None,
        Access::Resizable,
        None,
    )
    .unwrap();
    assert_eq!(
        result.changes,
        vec![
            script::Change {
                before: 2..2,
                after: 2..5
            },
            script::Change {
                before: n - 1..n,
                after: n + 2..n + 3
            }
        ]
    );
    assert_eq!(result.snapshot.slice(n..n + 3).unwrap(), [7, 7, 42]);
}

#[test]
fn mixed_splices_match_a_reference_vector_and_each_preview_reconstructs_the_result() {
    use std::fmt::Write;
    let mut counter = 4581u64;
    let mut next = |modulus: usize| {
        counter = counter.wrapping_mul(6364136223846793005).wrapping_add(1);
        (counter >> 32) as usize % modulus
    };
    for _ in 0..24 {
        let old: Vec<u8> = (0..96).collect();
        let mut reference = old.clone();
        let mut code = String::new();
        for _ in 0..54 {
            let at = next(reference.len() + 1);
            let len = next(11);
            let value = next(256) as u8;
            match next(3) {
                0 => {
                    let end = (at + len).min(reference.len());
                    writeln!(&mut code, "DeleteBytes({at},{});", end - at).unwrap();
                    reference.drain(at..end);
                }
                op => {
                    let end = if op == 1 {
                        at
                    } else {
                        (at + len).min(reference.len())
                    };
                    let name = if op == 1 {
                        "InsertBytes"
                    } else {
                        "OverwriteBytes"
                    };
                    writeln!(&mut code, "{name}({at},{len},{value});").unwrap();
                    reference.splice(at..end, std::iter::repeat_n(value, len));
                }
            }
        }
        let mut doc = Document::from_bytes(old.clone(), Access::Resizable);
        let outcome = whole(&doc, &code);
        assert_eq!(
            outcome.snapshot.slice(0..outcome.snapshot.len()).unwrap(),
            reference
        );
        let mut rebuilt = Vec::new();
        let mut offset = 0;
        for change in &outcome.changes {
            let b = change.before.start as usize..change.before.end as usize;
            let a = change.after.start as usize..change.after.end as usize;
            assert!(offset <= b.start && b.len() <= 8 && a.len() <= 8);
            rebuilt.extend_from_slice(&old[offset..b.start]);
            assert_eq!(rebuilt.len(), a.start);
            rebuilt.extend_from_slice(&reference[a]);
            offset = b.end;
        }
        rebuilt.extend_from_slice(&old[offset..]);
        assert_eq!(rebuilt, reference);
        outcome.apply(&mut doc, "Script").unwrap();
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), reference);
        doc.undo();
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), old);
    }
}

#[test]
fn clipboard_edits_stay_in_the_script_window_and_undo_as_one_change() {
    let mut doc = Document::from_bytes(b"XabcdefY".to_vec(), Access::Resizable);
    let code = r#"
        SetSelection(1,2); CutToClipboard();
        Assert(GetClipboardString()=="bc" && FileSize()==4 && GetSelSize()==0 && GetCursorPos()==1);
        SetCursorPos(4); PasteFromClipboard();
        Assert(GetCursorPos()==6 && ReadUByte(4)==98);
        CopyStringToClipboard("Z"); SetSelection(0,1); PasteFromClipboard();
        Assert(GetCursorPos()==1 && GetSelSize()==0);
    "#;
    let out = run(doc.snapshot(), 1..7, code, None, Access::Resizable, None).unwrap();
    assert_eq!(doc.snapshot().slice(0..8).unwrap(), b"XabcdefY");
    assert_eq!(out.snapshot.slice(0..8).unwrap(), b"XZdefbcY");
    out.apply(&mut doc, "Collage").unwrap();
    doc.undo().unwrap();
    assert_eq!(doc.snapshot().slice(0..8).unwrap(), b"XabcdefY");
    for src in [code, "SetReadOnly(false); WriteByte(0,1);"] {
        assert!(run(doc.snapshot(), 1..7, src, None, Access::ReadOnly, None).is_err());
    }
    assert!(
        run(
            doc.snapshot(),
            1..7,
            "SetReadOnly(true); WriteByte(0,1);",
            None,
            Access::Resizable,
            None
        )
        .is_err()
    );
}

#[test]
fn resized_windows_keep_selection_and_bookmarks_on_their_original_bytes() {
    let source = Snapshot::bytes(b"<abcdef>".to_vec());
    let result = run(
        &source,
        1..7,
        r#"
        SetCursorPos(4); SetSelection(1,3);
        AddBookmark(4,"fixe","char"); AddBookmark(2,"mobile","char",-1,cNone,cNone,true);
        InsertBytes(0,2,33);
        Assert(GetCursorPos()==6 && GetSelStart()==3 && GetSelSize()==3);
        Assert(GetBookmarkPos(0)==6 && GetBookmarkPos(1)==6);
        InsertBytes(6,1,33);
        Assert(GetSelSize()==3);
        CopyToClipboard(); Assert(GetClipboardString()=="bcd");
        DeleteBytes(0,FileSize());
        Assert(GetCursorPos()==0 && GetSelSize()==0 && GetBookmarkPos(0)==0);
        PasteFromClipboard();
    "#,
        None,
        Access::Resizable,
        None,
    )
    .unwrap();
    assert_eq!(result.snapshot.slice(0..5).unwrap(), b"<bcd>");
    assert_eq!(source.slice(0..8).unwrap(), b"<abcdef>");
}
