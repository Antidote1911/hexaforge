use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Bookmark, EditorState, Language, Request, include},
};
use std::sync::Arc;

fn editor() -> EditorState {
    EditorState {
        document: "/tmp/mesures.bin".into(),
        text: None,
        information: Default::default(),
        template: r"C:\données\console.bt".into(),
        cursor: 4,
        selection: Some(1..5),
        starting_address: 0x1002,
        columns: 24,
        sector_size: 4096,
        file_index: 1,
        file_count: 3,
        interactive: true,
        read_only: false,
        resizable: false,
        propose_output: false,
        modified: true,
        arguments: vec!["é".into(), "nom".into()],
        process_regions: Default::default(),
        bookmarks: vec![Bookmark {
            name: "Table".into(),
            ty: "ushort".into(),
            position: 3,
            array: Some(4),
            moving: true,
            foreground: None,
            background: Some([10, 20, 30]),
        }],
    }
}
fn request() -> Request {
    let mut r = Request::new(Language::Template, 2..15);
    r.editor = Arc::new(editor());
    r
}
fn data() -> Snapshot {
    Snapshot::bytes(b"__img_42.bin\0\x05\xA0".to_vec())
}
fn run(code: &str) -> Result<Report, language::Error> {
    language::evaluate(code, &data(), request(), &mut |_, _| true)
}
#[test]
fn print_warning_and_status_are_separate_from_root_fields() {
    let r = run(include_str!("../../../examples/models/console.bt")).unwrap();
    let out = &r.variables.output;
    assert_eq!(r.root.children.len(), 2);
    assert_eq!(
        out.text,
        "mesures.bin · 13 octets\nNom lu = img_42.bin\nOptions = 0xA005"
    );
    assert_eq!(out.warnings, ["Le bit 15 est actif"]);
    assert_eq!(out.status.as_deref(), Some("console.bt · lecture terminée"));
}
#[test]
fn snapshots_use_local_coordinates_and_offer_no_live_host_operations() {
    let r = run(r#"
        Assert(FileCount()==3 && GetFileNum()==1 && IsModified() && !GetReadOnly());
        Assert(GetCursorPos()==4 && GetSelSize()==4 && GetSelStart()==1);
        Assert(GetBytesPerLine()==24 && GetSectorSize()==4096 && !IsNoUIMode());
        Assert(GetStartingAddress()==0x1002 && AddressFileToLocal(0x1005)==3);
        Assert(AddressLocalToFile(12)==0x100E);
        Assert(GetNumArgs()==2 && GetArg(-1)=="" && GetArgW(0)==L"é" && GetArg(2)=="");
        Assert(GetFileNameW()==L"/tmp/mesures.bin" && GetTemplateNameW()==L"console.bt");
        Assert(GetTemplateFileName()==GetTemplateFileNameW() && GetTemplateName()=="console.bt");
        Assert(GetNumBookmarks()==1 && GetBookmarkName(0)=="Table");
        Assert(GetBookmarkType(0)=="ushort" && GetBookmarkMoveWithCursor(0));
        Assert(GetBookmarkArraySize(0)==4 && GetBookmarkPos(0)==3);
        Assert(GetBookmarkForeColor(0)==cNone && GetBookmarkBackColor(0)==0x1E140A);
        Assert(!function_exists(Exec) && function_exists(DeleteFile));
        Assert(DeleteFile(GetFileName())<0 && RenameFile(GetFileName(),"x")<0);
        Printf("OK");"#)
    .unwrap();
    assert_eq!(r.variables.output.text, "OK");
    assert!(r.root.children.is_empty());
}
#[test]
fn formatting_can_clear_only_its_own_output_and_reports_bytes_written() {
    let r = run(r#"Printf("XX"); Warning("avant"); OutputPaneClear();
        local int size=Printf("%s","é");
        Assert(size==2);
        StatusMessage("avant"); StatusMessage("fin");"#)
    .unwrap();
    assert_eq!(r.variables.output.text, "é");
    assert_eq!(r.variables.output.warnings, ["avant"]);
    assert_eq!(r.variables.output.status.as_deref(), Some("fin"));
    let next = run("ubyte head;").unwrap();
    assert!(next.variables.output.text.is_empty());
}
#[test]
fn include_diagnostics_and_runtime_warnings_are_kept_separately() {
    let source = include::prepare(
        "#include \"a.bt\"\nubyte v;",
        &[(
            "a.bt".into(),
            "#warning \"vérifier\"\nWarning(\"test\");".to_owned(),
        )]
        .into(),
        Language::Template,
    )
    .unwrap();
    let r =
        language::evaluate_prepared(&source, &data(), request(), &mut |_, _| true, None).unwrap();
    assert_eq!(r.variables.output.warnings, ["test"]);
    assert!(r.variables.warnings[0].contains("vérifier"));
    let source = include::prepare(
        "#include \"a.bt\"\nubyte v;",
        &[(
            "a.bt".into(),
            "\nAssert(0,\"version invalide\");".to_owned(),
        )]
        .into(),
        Language::Template,
    )
    .unwrap();
    let error = language::evaluate_prepared(&source, &data(), request(), &mut |_, _| true, None)
        .unwrap_err();
    assert_eq!(error.included, Some(("a.bt".into(), 2)));
    assert!(error.message.contains("version invalide"));
}
#[test]
fn output_limit_arity_and_invalid_indices_report_errors() {
    for s in [
        r#"Assert(0);"#,
        r#"GetBookmarkName(1);"#,
        r#"GetBookmarkPos(-1);"#,
        "GetCursorPos(4);",
        "Printf();",
        r#"Warning("%s");"#,
        r#"local int i; for(i=0;i<41;i++) Warning("x");"#,
        r#"local int i; for(i=0;i<17;i++) Printf("%04096d",1);"#,
    ] {
        assert!(run(&format!("{s} ubyte z;")).is_err(), "{s}");
    }
}

#[test]
fn template_environment_is_a_private_copy_and_unknown_names_never_read_process_values() {
    let mut req = request();
    Arc::make_mut(&mut req.environment).insert("station".into(), language::EnvValue::Integer(42));
    for _ in 0..2 {
        language::evaluate(
            r#"
            Assert(GetEnv("station")=="42" && GetEnv("PATH")=="");
            Assert(SetEnv("station","Lyon")==0 && GetEnv("station")=="Lyon");
            Assert(SetEnv("a=b","n")<0 && SetEnv("","n")<0);
            Assert(SetEnv("PATH","local")==0 && GetEnv("PATH")=="local");
            ubyte marker;
        "#,
            &data(),
            req.clone(),
            &mut |_, _| true,
        )
        .unwrap();
    }
    assert_eq!(req.environment.len(), 1);
    assert_eq!(req.environment["station"], language::EnvValue::Integer(42));
}

#[test]
fn attributes_and_source_kind_come_from_granted_metadata_only() {
    use language::EnvValue::{Integer, Text};
    for (provider, kind, expected) in [
        ("file", "", "!IsDrive() && !IsProcess()"),
        (
            "disk",
            "physical",
            "IsDrive() && IsPhysicalDrive() && !IsLogicalDrive()",
        ),
        (
            "disk",
            "logical",
            "IsDrive() && IsLogicalDrive() && !IsPhysicalDrive()",
        ),
        ("process", "", "IsProcess() && !IsDrive()"),
    ] {
        let mut req = request();
        let info = &mut Arc::make_mut(&mut req.editor).information;
        info.insert("provider_type".into(), Text(provider.into()));
        info.insert("drive_kind".into(), Text(kind.into()));
        info.insert("permissions".into(), Integer(0o641));
        info.insert("windows_attributes".into(), Integer(0x23));
        language::evaluate(&format!(r#"
            Assert({expected});
            Assert(GetFileAttributesUnix()==(FILEATTR_READ_USER|FILEATTR_WRITE_USER|FILEATTR_READ_GROUP|FILEATTR_EXE_OTHER));
            Assert(GetFileAttributesWin()==(FILEATTR_READONLY|FILEATTR_HIDDEN|FILEATTR_ARCHIVE));
            Assert(OffsetGetStart()==2 && OffsetGetLimitSize()==0);
            ubyte marker;
        "#),&data(),req,&mut |_,_|true).unwrap();
    }
    let mut req = request();
    req.range = 3..7;
    language::evaluate(r#"
        RequiresFile(); RequiresVersion(17); RequiresVersion(17,0,3);
        Assert(GetFileAttributesWin()==FILEATTR_INVALID && GetFileAttributesUnix()==FILEATTR_INVALID);
        Assert(OffsetGetStart()==3 && OffsetGetLimitSize()==4 && FileSize()==4);
        ubyte marker;
    "#,&data(),req,&mut |_,_|true).unwrap();
    assert!(run("RequiresVersion(17,0,4); ubyte head;").is_err());
    assert!(run("RequiresVersion(-1); ubyte head;").is_err());
}

#[test]
fn view_changes_are_local_and_cannot_grant_access() {
    let request = request();
    let r = language::evaluate(
        r#"
        Assert(FindOpenFile(GetFileName())==1 && FindOpenFileW(GetFileNameW())==1);
        Assert(FindOpenFile("missing")==-1);
        SetSelection(1,3); SetCursorPos(4);
        Assert(GetSelStart()==1 && GetSelSize()==3 && GetCursorPos()==4 && FTell()==0);
        SetSelection(0,0); Assert(GetSelSize()==0);
        SetStartingAddress(0x6000); Assert(AddressFileToLocal(0x6002)==2);
        SetBytesPerLine(48); Assert(GetBytesPerLine()==48);
        SetBytesPerLine(0); Assert(GetBytesPerLine()==24);
        Assert(SetReadOnly(true)==0 && GetReadOnly());
        Assert(SetReadOnly(false)==0 && !GetReadOnly());
        Assert(SetFileInterface("Text")==0 && TextGetNumLines()==1);
        SetFileCharSet(CHARSET_UTF8); Assert(GetFileCharSet()==CHARSET_UTF8);
        Assert(SetFileInterface("Unicode")==0 && GetFileInterface()=="Unicode");
        Assert(SetFileInterface("invalid")==-1 && GetFileInterface()=="Unicode");
        SetFileInterface("Hex"); Assert(TextGetNumLines()==-1);
        ubyte first;
    "#,
        &data(),
        request.clone(),
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(r.root.children[0].range, 2..3);
    assert_eq!(request.editor.selection, Some(1..5));
    assert_eq!(request.editor.starting_address, 0x1002);
    assert!(request.editor.text.is_none());
    for src in [
        "SetCursorPos(14);",
        "SetSelection(12,2);",
        "SetBytesPerLine(1025);",
        "SetSelection(0,-1);",
    ] {
        assert!(run(&format!("{src} ubyte sentinel;")).is_err(), "{src}");
    }
    language::evaluate(
        "Assert(SetReadOnly(false)==-1 && GetReadOnly()); ubyte sentinel;",
        &data(),
        Request::new(Language::Template, 0..4),
        &mut |_, _| true,
    )
    .unwrap();
}

#[test]
fn bookmark_defaults_indices_and_cursor_tracking() {
    run(r#"
        AddBookmark(0,"entête","ushort");
        Assert(GetNumBookmarks()==2 && GetBookmarkName(1)=="entête");
        Assert(GetBookmarkPos(1)==0 && GetBookmarkArraySize(1)==-1);
        Assert(GetBookmarkType(1)=="ushort" && GetBookmarkForeColor(1)==cNone);
        Assert(GetBookmarkBackColor(1)==0xffffc4 && !GetBookmarkMoveWithCursor(1));
        AddBookmark(3,"abc","char",3,0x112233,cNone,true);
        RemoveBookmark(0); SetCursorPos(8);
        Assert(GetBookmarkPos(1)==8 && GetBookmarkPos(0)==0);
        Assert(GetBookmarkForeColor(1)==0x112233 && GetBookmarkBackColor(1)==cNone);
        Assert(GetBookmarkMoveWithCursor(1) && GetBookmarkArraySize(1)==3); ubyte sentinel;
    "#)
    .unwrap();
    run("Assert(GetNumBookmarks()==1 && GetBookmarkPos(0)==3); ubyte sentinel;").unwrap();
    for src in [
        r#"AddBookmark(1,"a","missing");"#,
        r#"AddBookmark(13,"b","char");"#,
        r#"AddBookmark(1,"b","char",-2);"#,
        "RemoveBookmark(1);",
    ] {
        assert!(run(&format!("{src} ubyte sentinel;")).is_err(), "{src}");
    }
}

#[test]
fn private_clipboard_slots_keep_binary_data_and_decode_explicit_encodings() {
    run(r#"
        local uchar bytes[6];
        Assert(GetClipboardIndex()==0 && GetClipboardString()=="");
        Assert(SetClipboardIndex(4)==0 && SetClipboardIndex(10)<0 && GetClipboardIndex()==4);
        SetSelection(1,3); CopyToClipboard(); Assert(GetClipboardString()=="mg_");
        SetClipboardIndex(9);
        local ubyte raw[6]="\x00A\x00B\x00\x00";
        CopyBytesToClipboard(raw,6,CHARSET_UNICODE,true);
        Assert(GetClipboardString()=="AB");
        Assert(GetClipboardBytes(bytes,3)==3 && bytes[0]==0 && bytes[1]==65 && bytes[2]==0);
        Printf("sortie"); OutputPaneCopy(); OutputPaneClear();
        SetClipboardIndex(0); Assert(GetClipboardString()=="sortie");
        SetClipboardIndex(4); Assert(GetClipboardString()=="mg_");
        CopyStringToClipboard("café", CHARSET_UTF8); Assert(GetClipboardString()=="café");
        ClearClipboard(); Assert(GetClipboardBytes(bytes,6)==0);
        Assert(!function_exists(CutToClipboard) && !function_exists(PasteFromClipboard)); ubyte sentinel;
    "#)
    .unwrap();
    run("Assert(GetClipboardIndex()==0 && GetClipboardString()==\"\"); ubyte sentinel;").unwrap();
    for src in [
        r#"local uchar b[2]; GetClipboardBytes(b,3);"#,
        r#"local uchar b[2]; CopyBytesToClipboard(b,3);"#,
        "SetSelection(0,1); CutToClipboard();",
        "PasteFromClipboard();",
    ] {
        assert!(run(&format!("{src} ubyte sentinel;")).is_err(), "{src}");
    }
}

#[test]
fn copying_mapped_bytes_does_not_depend_on_other_introspection_calls() {
    run(r#"ubyte prefix[3]; CopyBytesToClipboard(prefix,3); Assert(GetClipboardString()=="img");"#)
        .unwrap();
}

#[test]
fn formatted_file_output_is_one_authorized_proposal_or_an_error() {
    let mut req = request();
    Arc::make_mut(&mut req.editor).propose_output = true;
    let code = r#"Assert(FPrintf(0,"%s","é")==2); FPrintf(0,"%d",7); ubyte head;"#;
    let r = language::evaluate(code, &data(), req.clone(), &mut |_, _| true).unwrap();
    assert_eq!(r.variables.output.file, Some((0, "é7".into())));
    assert!(r.variables.output.text.is_empty());
    assert!(run(code).is_err());
    for tail in [1, 2, 3] {
        let code = format!(r#"FPrintf(0,"ok"); FPrintf({tail},"non"); ubyte head;"#);
        assert!(language::evaluate(&code, &data(), req.clone(), &mut |_, _| true).is_err());
    }
}
