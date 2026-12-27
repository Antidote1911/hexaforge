use hexaforge_core::{Access, Document, Snapshot};
use hexaforge_models::language::{self, Language, Request, include, script};
use std::sync::Arc;

fn template(code: &str) -> Result<(), language::Error> {
    let source = Snapshot::bytes(b"__123456789!".to_vec());
    language::evaluate(
        &format!("{code}\nubyte marker;"),
        &source,
        Request::new(Language::Template, 2..11),
        &mut |_, _| true,
    )
    .map(|_| ())
}

#[test]
fn checksum_symbols_ranges_and_crc_parameters() {
    template(r#"
        Assert(Checksum(CHECKSUM_BYTE)==477 && Checksum(CHECKSUM_SUM8)==221);
        Assert(Checksum(CHECKSUM_SUM16,1,2)==101);
        Assert(Checksum(CHECKSUM_SHORT_LE,0,2)==0x3231 && Checksum(CHECKSUM_SHORT_BE,0,2)==0x3132);
        Assert(Checksum(CHECKSUM_INT_LE,0,4)==0x34333231 && Checksum(CHECKSUM_INT_BE,0,4)==0x31323334);
        Assert(Checksum(CHECKSUM_INT64_BE,0,8)==0x3132333435363738);
        Assert(Checksum(CHECKSUM_INT64_LE,0,8)==0x3837363534333231);
        Assert(Checksum(CHECKSUM_SUM32)==477 && Checksum(CHECKSUM_SUM64)==477);
        Assert(Checksum(CHECKSUM_CRC16)==0xBB3D);
        Assert(Checksum(CHECKSUM_CRCCCITT)==0x29B1);
        Assert(Checksum(CHECKSUM_CRCCCITT,0,0,0x1021,0)==0x31C3);
        Assert(Checksum(CHECKSUM_CRC32)==0xCBF43926 && Checksum(CHECKSUM_ADLER32)==0x091E01DE);
        Assert(Checksum(CHECKSUM_SHA256)==-1 && Checksum(CHECKSUM_BYTE,8,2)==-1);
        Assert(Checksum(CHECKSUM_CRC16,0,0,0)==-1 && Checksum(9999)==-1);
        Assert(FTell()==0);
    "#).unwrap();
}

#[test]
fn checksums_write_only_local_results_and_preserve_zeroes() {
    template(
        r#"
        local char text[65]; local string dynamic;
        local uchar bytes[33]; Memset(bytes,0xCC,33);
        Assert(ChecksumAlgStr(CHECKSUM_SHA256,text)==64);
        Assert(text=="15E2B0D3C33891EBB0F1EF609EC419420C20E320CE94C65FBC8C3312448EB225");
        Assert(ChecksumAlgBytes(CHECKSUM_SHA256,bytes)==32);
        Assert(bytes[0]==0x15 && bytes[31]==0x25 && bytes[32]==0xCC);
        Assert(ChecksumAlgStr(CHECKSUM_SUM16,dynamic,0,0,"0..2,0x8")==4 && dynamic=="010E");
        local uchar buf[4]="\x01\x00\x02\x03";
        Assert(ChecksumAlgArrayBytes(CHECKSUM_SUM16,bytes,buf,4)==2 && bytes[0]==0 && bytes[1]==6);
        Assert(ChecksumAlgArrayStr(CHECKSUM_SUM8,text,buf,4,"0..1")==2 && text=="05");
        Assert(ChecksumAlgArrayStr(CHECKSUM_SUM8,text,buf,5)==-1 && text=="05");
        Assert(ChecksumAlgStr(CHECKSUM_SUM8,text,0,0,"3..1")==-1 && text=="05");
        ubyte data[4];
        Assert(ChecksumAlgArrayStr(CHECKSUM_SUM8,text,data,4,"1")==2 && text=="98");
    "#,
    )
    .unwrap();
    for code in [
        "local uchar b[2]; ChecksumAlgBytes(CHECKSUM_CRC32,b);",
        "ubyte b[4]; ChecksumAlgBytes(CHECKSUM_CRC32,b);",
        "local char b[8]; ChecksumAlgStr(CHECKSUM_CRC32,b);",
        "Checksum();",
        "Checksum(CHECKSUM_CRC32,0,0,-1,-1,2);",
    ] {
        assert!(template(code).is_err(), "{code}");
    }
}

fn edit(data: &[u8], code: &str, resizable: bool) -> Result<Vec<u8>, language::Error> {
    let mut doc = Document::from_bytes(data.to_vec(), Access::Resizable);
    let mut req = Request::new(Language::Template, 1..doc.len() - 1);
    let editor = Arc::make_mut(&mut req.editor);
    editor.read_only = false;
    editor.resizable = resizable;
    let prepared = include::prepare_script(code, &include::Sources::new()).unwrap();
    let result = script::run(
        script::Input {
            filename: "tools.1sc",
            script: &prepared,
            template: None,
            run_before: false,
        },
        doc.snapshot(),
        req,
        &mut |_, _| true,
    )?;
    assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), data);
    result.apply(&mut doc, "Traitement").unwrap();
    let bytes = doc.snapshot().slice(0..doc.len()).unwrap();
    if bytes != data {
        doc.undo().unwrap();
        assert_eq!(doc.snapshot().slice(0..doc.len()).unwrap(), data);
    }
    Ok(bytes)
}

#[test]
fn script_sorting_respects_range_endian_stability_and_resize_permission() {
    assert_eq!(
        edit(b"<b\na\nb>", "SortLines(); Assert(IsModified());", false).unwrap(),
        b"<a\nb\nb>"
    );
    assert_eq!(
        edit(
            b"<Z,10\nA,2\nB,2>",
            r#"SortLines(0,0,true,true,true,false,false,true,1,",",1,true);"#,
            true
        )
        .unwrap(),
        b"<A,2\nZ,10>"
    );
    assert_eq!(
        edit(
            b"<A\x01\x00B\x00\x02C\x00\x02>",
            r#"BigEndian(); SortRecords(3,"ushort",0,1);"#,
            false
        )
        .unwrap(),
        b"<B\x00\x02C\x00\x02A\x01\x00>"
    );
    assert_eq!(
        edit(b"<Z1A2>", r#"SortRecords(2,"string",1);"#, false).unwrap(),
        b"<A2Z1>"
    );
    assert!(edit(b"<a\na>", "SortLines(0,0,true,true,true);", false).is_err());
    assert!(edit(b"<abcd>", r#"SortRecords(3,"short");"#, true).is_err());
    assert!(template("SortLines();").is_err());
}

#[test]
fn histogram_writes_local_counts_and_respects_the_declared_extent() {
    template(
        r#"
        local int64 bins[257];
        bins[256] = 9000;
        bins[255]++;
        Assert(sizeof(bins)==2056 && sizeof(bins[1])==8 && exists(bins[256]));
        Assert(Histogram(0,FileSize(),bins)==9);
        Assert(bins[49]==1 && bins[57]==1 && bins[255]==0 && bins[256]==9000);
        Assert(Histogram(1,1,bins)==1 && bins[49]==0 && bins[50]==1);
        Assert(Histogram(9,0,bins)==0 && bins[50]==0 && FTell()==0);
    "#,
    )
    .unwrap();
    for code in [
        "local int64 b[255]; Histogram(0,1,b);",
        "local const int64 b[256]; Histogram(0,1,b);",
        "local int64 b[256]; Histogram(1,9,b);",
        "local int64 b[256]; b[256]=1;",
        "local int64 b[256]; Assert(b[256]==0);",
        "local char b[256]; Histogram(0,9,b);",
    ] {
        assert!(template(code).is_err(), "{code}");
    }
}

#[test]
fn hex_operation_obeys_operand_width_step_skip_and_current_endian() {
    assert_eq!(
        edit(
            b"<123456>",
            "Assert(HexOperation(HEXOP_ASSIGN,0,0,(uchar)65,1,1)==3);",
            false
        )
        .unwrap(),
        b"<A2B4C6>"
    );
    assert_eq!(edit(b"<aabb>", "HexOperation(HEXOP_ADD,0,2,(ushort)1); BigEndian(); HexOperation(HEXOP_ADD,2,2,(ushort)2);",false).unwrap(),b"<babd>");
    assert_eq!(
        edit(
            b"<abcd>",
            "Assert(HexOperation(HEXOP_SWAP_BYTES,0,0,(ushort)0)==4);",
            false
        )
        .unwrap(),
        b"<badc>"
    );
    assert_eq!(
        edit(
            b"<\x00\x00\x80\x3F>",
            "HexOperation(HEXOP_ADD,0,0,(float)2.0);",
            false
        )
        .unwrap(),
        b"<\x00\x00\x40\x40>"
    );
    assert_eq!(edit(b"<abcd>", "Assert(HexOperation(999,0,0,(uchar)1)==-1 && HexOperation(HEXOP_ADD,3,2,(uchar)1)==-1 && !IsModified());",false).unwrap(),b"<abcd>");
    assert!(
        edit(
            b"<abc>",
            "SetReadOnly(true); HexOperation(HEXOP_ADD,0,0,(uchar)1);",
            true
        )
        .is_err()
    );
    assert!(template("HexOperation(HEXOP_ADD,0,0,(uchar)1);").is_err());
}

fn search(data: &[u8], code: &str) -> Result<(), language::Error> {
    let source = Snapshot::bytes([&b"ab"[..], data, b"ab"].concat());
    language::evaluate(
        &format!("{code}\nubyte marker;"),
        &source,
        Request::new(Language::Template, 2..source.len() - 2),
        &mut |_, _| true,
    )
    .map(|_| ())
}

#[test]
fn find_next_and_result_lists_are_independent_and_local() {
    search(
        b"ab AB abc ab",
        r#"
        Assert(FindNext()==-1 && FindFirst("ab")==0);
        local TFindResults r=FindAll("ab",false,true);
        Assert(r.count==3 && r.start[1]==3 && r.size[1]==2);
        Assert(FindNext()==6 && FindNext()==10 && FindNext()==-1 && FindNext(0)==6);
        local TFindResults copy=r;
        r=FindAll("ab",false,false,FINDMETHOD_NORMAL,0,0,1,7);
        Assert(r.count==2 && r.start[0]==6 && r.start[1]==3 && copy.start[0]==0);
        Assert(FindFirst("ab",true,false,0,0,0)==10 && FindNext(0)==6);
        Assert(FindFirst("absent")==-1 && FindNext()==-1 && FTell()==0);
    "#,
    )
    .unwrap();
    search(
        b"a34b a2b a0123b",
        r#"
        local TFindResults r;
        r=FindAll("a*b",true,false,FINDMETHOD_WILDCARDS,0,1,0,0,2);
        Assert(r.count==2 && r.size[0]==4 && r.start[1]==5);
        r=FindAll("a[0-9]+b",true,false,FINDMETHOD_REGEX);
        Assert(r.count==3 && r.size[2]==6);
        Assert(FindFirst("a?b",true,false,FINDMETHOD_WILDCARDS)==5);
    "#,
    )
    .unwrap();
}

#[test]
fn searches_preserve_types_nulls_and_float_tolerance() {
    search(
        b"\x00\xFF\x00\x20\x00\x00\x80\x3F",
        r#"
        local uchar pattern[3]="\x00\xFF\x00";
        Assert(FindFirst(pattern)==0);
        Assert(FindFirst((ushort)0xFF00)==0 && FindFirst((ubyte)0xFF)==1);
        Assert(FindFirst((float)1.01,true,false,0,0.02)==4);
        BigEndian();
        Assert(FindFirst((ushort)0xFF00)==1);
        ubyte mapped[3];
        Assert(FindFirst(mapped)==0 && FTell()==3);
    "#,
    )
    .unwrap();
    search(
        b"\x00a\x00b\x00c",
        r#"BigEndian(); Assert(FindFirst(L"ab")==0);"#,
    )
    .unwrap();
}

#[test]
fn find_strings_distinguishes_character_groups_byte_width_and_terminators() {
    search(b"a_b!\0ABC\0$23\0gone",r#"
        local TFindStringsResults s=FindStrings(3,FINDSTRING_ASCII,FINDSTRING_LETTERS|FINDSTRING_UNDERSCORE|FINDSTRING_CUSTOM|FINDSTRING_NUMBERS,"$",0,0,true);
        Assert(s.count==2 && s.start[0]==5 && s.size[0]==3 && s.start[1]==9 && s.type[1]==FINDSTRING_ASCII);
        s=FindStrings(4,FINDSTRING_ASCII,FINDSTRING_LETTERS);
        Assert(s.count==1 && s.start[0]==13);
    "#).unwrap();
    search(b"\x00A\x00\xE9\x00B\x00\0more",r#"
        BigEndian();
        local TFindStringsResults r=FindStrings(3,FINDSTRING_BOTH,FINDSTRING_LETTERS_ALL,"",0,8,true);
        Assert(r.count==1 && r.start[0]==0 && r.size[0]==6 && r.type[0]==FINDSTRING_UNICODE);
    "#).unwrap();
}

#[test]
fn search_rejects_bad_options_and_protects_results() {
    for s in [
        r#"FindFirst("");"#,
        r#"FindFirst("a",true,false,0,0,1,8,2);"#,
        r#"FindFirst("(",true,false,FINDMETHOD_REGEX);"#,
        r#"local TFindResults r=FindAll("1"); Assert(r.start[1]==0);"#,
        r#"local TFindResults r=FindStrings(1,FINDSTRING_ASCII,FINDSTRING_LETTERS);"#,
        r#"local const TFindResults r=FindAll("1"); r=FindAll("2");"#,
        r#"ReplaceAll("1","2");"#,
    ] {
        assert!(template(s).is_err(), "{s}");
    }
}

#[test]
fn replace_all_is_a_single_undoable_change_with_optional_padding() {
    assert_eq!(
        edit(
            b"<ab ab>",
            r#"
        Assert(FindFirst("ab")==0);
        Assert(ReplaceAll("ab","X")==2 && FindNext()==-1);
        Assert(FindFirst("X")==0 && FindNext()==2 && FileSize()==3);
    "#,
            true
        )
        .unwrap(),
        b"<X X>"
    );
    assert_eq!(
        edit(
            b"<abc ABC>",
            r#"Assert(ReplaceAll("abc","?",false,false,0,0,1,0,0,true)==2);"#,
            false
        )
        .unwrap(),
        b"<?\0\0 ?\0\0>"
    );
    assert_eq!(
        edit(
            b"<abc1234ABC>",
            r#"Assert(ReplaceAll("[0-9]+","",true,false,FINDMETHOD_REGEX)==1);"#,
            true
        )
        .unwrap(),
        b"<abcABC>"
    );
    assert_eq!(
        edit(
            b"<ab ab>",
            r#"Assert(ReplaceAll("ab","xy",true,false,0,0,0,1,4)==1);"#,
            false
        )
        .unwrap(),
        b"<ab xy>"
    );
    assert!(edit(b"<ab>", r#"ReplaceAll("a","xy");"#, false).is_err());
}

#[test]
fn documented_examples_run_on_cafe_without_touching_the_source() {
    let source = Snapshot::bytes(include_bytes!("../../../examples/models/cafe.bin").to_vec());
    let report = language::evaluate(
        include_str!("../../../examples/models/bilan-octets.bt"),
        &source,
        Request::new(Language::Template, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(
        report.variables.output.text,
        "Octets 5 · Zéros 1 · CRC32 611170CB\nPremier zéro à la position 1\n"
    );
    let bytes = [&b"<"[..], &source.slice(0..5).unwrap(), b">"].concat();
    assert_eq!(
        edit(
            &bytes,
            include_str!("../../../examples/scripts/trier-octets.1sc"),
            false
        )
        .unwrap(),
        b"<\x00\x7f\x81\xfe\xff>"
    );
}

#[test]
fn tools_stop_on_cancellation_and_reject_oversized_results() {
    let source = Snapshot::bytes(vec![0; 65537]);
    for code in [
        "Checksum(CHECKSUM_CRC32);",
        "local int64 counts[256]; Histogram(0,FileSize(),counts);",
        r#"local TFindResults hits=FindAll("z");"#,
        "local TFindStringsResults words=FindStrings(4,FINDSTRING_ASCII,FINDSTRING_LETTERS);",
    ] {
        let mut running = true;
        let failure = language::evaluate(
            &format!("{code} ubyte sentinel;"),
            &source,
            Request::new(Language::Template, 0..source.len()),
            &mut |_, _| std::mem::take(&mut running),
        )
        .unwrap_err();
        assert!(
            failure.message.contains("interrompue"),
            "{code} · {failure}"
        );
    }
    let input = vec![b'a'; 65539];
    for code in [
        "HexOperation(HEXOP_ADD,0,0,(uchar)1);",
        "SortLines();",
        r#"ReplaceAll("a","b");"#,
    ] {
        assert!(
            edit(&input, code, true)
                .unwrap_err()
                .message
                .contains("64 Kio"),
            "{code}"
        );
    }
    assert!(
        edit(&input[..40002], r#"ReplaceAll("a","ba");"#, true)
            .unwrap_err()
            .message
            .contains("64 Kio")
    );
}
