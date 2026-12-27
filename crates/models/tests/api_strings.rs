use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    let source = Snapshot::bytes([&[0xEE][..], data, &[0xAA]].concat());
    language::evaluate(
        code,
        &source,
        Request::new(Language::Template, 1..data.len() as u64 + 1),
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
fn check(code: &str) {
    let r = run(&format!("{code} ubyte sentinel;"), b"!").unwrap();
    assert_eq!(local(&r, "ok"), 1, "{code}");
    assert_eq!(r.root.children.last().unwrap().integer, Some(33));
}

#[test]
fn guide_combines_a_local_copy_pattern_extraction_and_formatting() {
    let r = run(
        include_str!("../../../examples/models/chaines.bt"),
        b"img_42.bin\0\x05\xA0",
    )
    .unwrap();
    assert_eq!(local(&r, "debut"), 4);
    assert_eq!(local(&r, "longueur"), 2);
    assert_eq!(local(&r, "numero"), 42);
    assert_eq!(r.root.children[0].name, "chemin");
    assert_eq!(r.root.children[0].label(), "Image 42");
    assert_eq!(r.root.children[0].comment, ".bin");
    assert_eq!(r.root.children[1].comment, "10100000 00000101");
    assert_eq!(r.root.children[0].range, 1..12);
}
#[test]
fn path_components_use_either_separator_and_ignore_dots_in_directories() {
    check(
        r#"local string p="c:\\data.v1\\list.bin";
          local int ok=FileNameGetExtension(p)==".bin" && FileNameGetBase(p)=="list.bin" &&
            FileNameGetBase(p,false)=="list" && FileNameGetPath(p,false)=="c:\\data.v1" &&
            FileNameSetExtension(p,"txt")=="c:\\data.v1\\list.txt" &&
            FileNameGetPathW(L"d.1/é")==L"d.1/" && FileNameGetExtensionW(L"d.1/é")==L"" &&
            FileNameGetBaseW(L"d/é")==L"é" && FileNameSetExtensionW(L"d/é",L".bt")==L"d/é.bt";"#,
    );
}
#[test]
fn compare_find_and_slice_preserve_utf16_indices_and_embedded_nuls() {
    check(
        r#"local string a="ababaabc";
        local int found=Strstr(a,"abaabc")==2 && Strstr(a,"")==0 && Strstr(a,"x")==-1 &&
            Strchr(a,'b')==1 && Strchr(a,'q')==-1;
        local int ok=found && Strcmp("a","b")<0 && Stricmp("A","a")==0 &&
            Strncmp(a,"abZZ",2)==0 && Strnicmp("AB","ab",2)==0 &&
            SubStr(a,5)=="abc" && StrDel(a,2,3)=="ababc" &&
            Strcmp("ab\0c","ab")==0 && Strncmp(a,"x",0)==0;"#,
    );
    check(
        r#"local wstring w=L"😀éx";
        local int ok=WStrstr(w,L"éx")==2 && WStrchr(w,L'x')==3 &&
            WStrcmp(w,w)==0 && WStricmp(L"É",L"é")==0 && WStrncmp(w,L"😀",2)==0 &&
            WStrnicmp(L"Àx",L"àY",1)==0 && WSubStr(w,0,2)==L"😀" && WStrDel(w,2,1)==L"😀x" &&
            WStringToUTF8(w)=="😀éx" && StringToUTF8("é")=="é";"#,
    );
}
#[test]
fn binary_conversions_are_bounded_and_round_trip_signed_integers() {
    check(
        r#"local int ok=IntToBinaryStr(0)=="00000000" &&
            IntToBinaryStr(1,2,false)=="0000000000000001" &&
            IntToBinaryStr(256)=="00000001 00000000" &&
            BinaryStrToInt(IntToBinaryStr(-42))==-42 &&
            BinaryStrToInt("002")==0 && BinaryStrToInt("11")==3;"#,
    );
}
#[test]
fn character_classification_distinguishes_symbols_and_punctuation() {
    check(
        r#"local int ok=IsCharAlpha('a') && IsCharNum('8') && IsCharAlphaNum('Z') &&
            IsCharWhitespace('\t') && IsCharSymbol('$') && !IsCharPunct('$') && IsCharPunct('_') &&
            IsCharAlphaW(L'ñ') && IsCharNumW(L'٤') && IsCharAlphaNumW(L'字') &&
            IsCharWhitespaceW(0x2003) && IsCharPunctW(L'。') && IsCharSymbolW(L'€') &&
            ToUpper('j')=='J' && ToLower('K')=='k' && ToUpperW(L'à')==L'À' && ToLowerW(L'É')==L'é';"#,
    );
}
#[test]
fn regex_reports_code_unit_positions_full_matches_and_invalid_patterns() {
    check(
        r#"local int len=99;
        local int x=RegExSearch("é42xy77","[0-9]+",len,4);
        local int ok=x==6 && len==2 && RegExMatch("xxx","x")==0 && RegExMatch("xxx","x+")==1 &&
            RegExMatchW(L"éé",L"é+")==1 && RegExMatch("text","[")==-1 &&
            RegExSearchW(L"😀Aé",L"Aé",len)==2 && len==2 &&
            RegExSearch("abc","q",len)==-1 && len==0 &&
            RegExSearch("abc","[",len)==-2 && len==0;"#,
    );
}
#[test]
fn raw_memory_copies_preserve_tails_are_overlap_safe_and_do_not_touch_input() {
    check(
        r#"local char raw[8]="ABCDEF"; local uchar b[8];
        Memcpy(raw,raw,4,1,0); Memcpy(b,raw,8); Memset(raw,0,2);
        local wchar_t w[5]=L"1234"; local wchar_t v[5];
        WMemcpy(v,w,5); WMemset(v,L'9',1);
        local int ok=raw[2]=='B' && raw[5]=='F' && b=="AABCDF" &&
            Memcmp(raw,b,2)<0 && WMemcmp(w,v,1)<0 && v==L"9234";"#,
    );
}
#[test]
fn copies_and_formatting_only_modify_the_specified_local() {
    check(
        r#"local char buf[10]; local string a="abc"; local wchar_t w[10];
        Strcpy(buf,a); Strcat(buf,"!"); Strncpy(a,"XYZQ",2);
        WStrcpy(w,L"é"); WStrcat(w,L"x"); local wstring u;
        WStrncpy(u,w,1); local char msg[16]; local int n=SPrintf(msg,"%s-%02d",a,3);
        local int ok=buf=="abc!" && a=="XY" && w==L"éx" && u==L"é" && msg=="XY-03" && n==5;"#,
    );
}
#[test]
fn bounds_const_and_external_destinations_are_rejected() {
    for s in [
        r#"local char a[2]; Strcpy(a,"long");"#,
        r#"local char a[2]; Strcat(a,"long");"#,
        r#"local char a[2]; ReadBytes(a,0,3);"#,
        r#"local char a[2]; ReadBytes(a,1,2);"#,
        r#"local char a[2]; Memcpy(a,"abc",2,1);"#,
        r#"local char a[2]; Memcpy(a,"abc",2,0,9);"#,
        r#"local char a[2]; Memset(a,0,-1);"#,
        r#"local char a[2]; WStrcpy(a,L"x");"#,
        r#"local string a=IntToBinaryStr(1,99999999);"#,
        r#"const string a="b"; Strcpy(a,"c");"#,
        r#"char field[1]; SPrintf(field,"x");"#,
        r#"char field[1]; ReadBytes(field,0,1);"#,
        r#"const int n=1; local int x=RegExSearch("a","a",n);"#,
        r#"local int x=Strncmp("aa","a",-1);"#,
        r#"local string s=SubStr("xx",0,-2);"#,
        r#"local string s=FileNameGetPath();"#,
    ] {
        assert!(run(&format!("{s} ubyte end;"), b"ab").is_err(), "{s}");
    }
}

#[test]
fn guid_locals_and_byte_buffers_round_trip_without_truncating_after_zero() {
    check(
        r#"
        local string text="{FEDCBA98-7654-3210-8000-0123456789AB}";
        local GUID id;
        Assert(StringToGUID(text,id)==0 && GUIDToString(id)==text);
        Assert(StringToGUID("{+1DCBA98-7654-3210-8000-0123456789AB}",id)<0);
        Assert(StringToGUID("FEDCBA98-7654-3210-8000-0123456789AB",id)<0);
        Assert(GUIDToString(id)==text);
        local ubyte b[16];
        Assert(StringToGUID(text,b)==0 && b[0]==0x98 && b[4]==0x54 && b[6]==0x10 && b[15]==0xAB);
        Assert(GUIDToString(b)==text);
        BigEndian();
        Assert(StringToGUID(text,b)==0 && b[0]==0xFE && b[4]==0x76 && b[6]==0x32);
        Assert(GUIDToString(id)==GUIDToString(b));
        local int ok=StringToGUID("bad",b)<0 && GUIDToString(b)==text;
    "#,
    );
}

#[test]
fn enum_constants_aliases_and_named_flags_use_the_same_text_as_the_tree() {
    let report = run(
        r#"
        typedef enum <ubyte> { Empty=0, Red=1, Blue=2, Green=4 } Colors <edit=flags>;
        typedef Colors Palette;
        Palette swatch;
        local Colors other=Blue;
        Assert(EnumToString(other)=="Blue" && EnumToString(Red)=="Red");
        Assert(EnumToString(swatch)=="");
        Assert(EnumFlagsToString(swatch)=="Red | Green | 0x80");
        Assert(EnumStringToFlags(EnumFlagsToString(swatch))==swatch);
        Assert(EnumStringToFlags(" Blue| Red | Blue ")==3);
        other=Empty;
        Assert(EnumFlagsToString(other)=="Empty");
        other=EnumStringToFlags("Red|Green");
        Assert(EnumFlagsToString(other)=="Red | Green");
    "#,
        &[0x85],
    )
    .unwrap();
    assert_eq!(report.root.children[0].value, "Red | Green | 0x80");
}

#[test]
fn conversions_reject_undeclared_flags_bad_types_and_wrong_buffer_sizes() {
    for s in [
        r#"local int x=EnumStringToFlags("Unknown");"#,
        r#"local int x=5; local string test=EnumToString(x);"#,
        r#"local int x; StringToGUID("bad", x);"#,
        r#"local GUID x; local string s=EnumToString(x);"#,
        r#"local ubyte a[15]; StringToGUID("bad",a);"#,
        r#"local ubyte a[17]; local string s=GUIDToString(a);"#,
        r#"GUID id; StringToGUID("bad",id);"#,
    ] {
        assert!(
            run(&format!("{s} ubyte sentinel;"), &[0; 32]).is_err(),
            "{s}"
        );
    }
}

#[test]
fn conversions_use_exact_code_units_and_strict_editor_encodings() {
    check(
        r#"
        Assert(ConvertASCIIToEBCDIC('A')==0xC1 && ConvertEBCDICToASCII(0xF7)=='7');
        local int i;
        for (i=0;i<256;i++) {
            Assert(ConvertEBCDICToASCII(ConvertASCIIToEBCDIC(i))==i);
        }
        local string ansi=ConvertString("Été €", CHARSET_UTF8, CHARSET_ANSI);
        Assert(ansi=="\xC9t\xE9 \x80" && ConvertString(ansi,CHARSET_ANSI,CHARSET_UTF8)=="Été €");
        Assert(ConvertString("\xC1\xF7",CHARSET_EBCDIC,CHARSET_ASCII)=="A7");
        Assert(ConvertString("市",CHARSET_UTF8,CHARSET_JAPANESE)=="\x8E\x73");
        local int ok=ConvertString("\xC7\xD1",CHARSET_KOREAN_W,CHARSET_UTF8)=="한";
    "#,
    );
}

#[test]
fn unicode_tools_take_a_character_count_and_preserve_zeroes_and_the_tail() {
    run(
        r#"
        ubyte raw[3];
        local ubyte b[7];
        local ushort w[4];
        local char s[4]="----";
        Memset(b,0xF0,7);
        ConvertASCIIToUNICODE(3,raw,b);
        Assert(b[0]==65 && b[1]==0 && b[2]==0 && b[4]==66 && b[5]==0 && b[6]==0xF0);
        ConvertUNICODEToASCII(3,b,s);
        Assert(s[0]==65 && s[1]==0 && s[2]==66 && s[3]==45);
        ConvertASCIIToUNICODE(3,s,b,true);
        Assert(b[0]==0 && b[1]==65 && b[4]==0 && b[5]==66 && b[6]==0xF0);
        ConvertUNICODEToASCII(3,b,s,true);
        ConvertASCIIToUNICODEW(3,s,w);
        Assert(w[0]==65 && w[1]==0 && w[2]==66 && w[3]==0);
        ConvertUNICODEToASCIIW(3,w,b);
        Assert(b[0]==65 && b[1]==0 && b[2]==66 && b[6]==0xF0);
    "#,
        b"A\0B",
    )
    .unwrap();
}

#[test]
fn conversions_never_guess_unknown_charsets_truncate_or_write_to_a_field() {
    for s in [
        r#"local string s=ConvertString("\xff",CHARSET_UTF8,CHARSET_ANSI);"#,
        r#"local string s=ConvertString("é",CHARSET_UTF8,CHARSET_ASCII);"#,
        r#"local string s=ConvertString("a",CHARSET_UNICODE,CHARSET_UTF8);"#,
        r#"local string s=ConvertString("a",1000000,CHARSET_UTF8);"#,
        r#"local char b[1]; ConvertASCIIToUNICODE(1,"a",b);"#,
        r#"local char b[2]; ConvertUNICODEToASCII(1,"\0\1",b);"#,
        r#"local ushort w[4]; ConvertASCIIToUNICODEW(3,"a",w);"#,
        r#"char b[4]; ConvertASCIIToUNICODE(1,"a",b);"#,
    ] {
        assert!(
            run(&format!("{s} ubyte sentinel;"), &[0; 32]).is_err(),
            "{s}"
        );
    }
}

#[test]
fn station_scansets_check_the_whole_row_before_date_and_flag_conversion() {
    let source = include_str!("../../../examples/models/releve.bt");
    let r = run(
        source,
        include_bytes!("../../../examples/models/releve.txt"),
    )
    .unwrap();
    assert_eq!(
        r.variables.output.text,
        "Lyon Centre · 21.5 °C\nRelevé UTC · 29/02/2024 à 12:34:56\nOptions · Actif | Interieur\n"
    );
    assert!(run(source, b"Station;2023-02-29;01:02:03;1.0;01").is_err());
    assert!(run(source, b"Station;2023-02-28;01:02:03;").is_err());
}

#[test]
fn scanf_literals_ranges_suppression_and_signed_mixed_numeric_fields() {
    check(
        r#"
        local int a;
        local int b;
        local int c;
        local double d;
        local char letter;
        local string suffix;
        local int n=SScanf("  -010, 0x7f:021 1.25e+2% a      tail", "%i, %x:%o %lf%% %c %s",a,b,c,d,letter,suffix);
        Assert(n==6 && a==-8 && b==127 && c==17 && d==125.0 && letter=='a' && suffix=="tail");
        Assert(SScanf("ab27-42","%*[a-z]%2d%d",a,b)==2 && a==27 && b==-42);
        Assert(SScanf("]Aa,3","%[]A-Za-z],%u",suffix,c)==2 && suffix=="]Aa" && c==3);
        local int ok=SScanf("0.5","%f",d)==1 && d==0.5;
    "#,
    );
}

#[test]
fn scanf_keeps_prior_matches_and_snapshots_overlapping_input() {
    check(
        r#"
        local string input="avant après";
        local int number=7;
        local int later=19;
        Assert(SScanf(input,"%s %s",input,input)==2 && input=="après");
        Assert(SScanf("5,?", "%d,%d",number,later)==1 && number==5 && later==19);
        Assert(SScanf("","%d",number)==0 && number==5);
        Assert(SScanf("X","Y%d",number)==0 && number==5);
        local char chars[4]="----";
        Assert(SScanf(" ab","%2c",chars)==1 && chars==" a--");
        local int ok=SScanf("z","%2c",chars)==0 && chars==" a--";
    "#,
    );
}

#[test]
fn scanf_rejects_bad_formats_invalid_references_and_short_buffers() {
    for s in [
        r#"local int x; SScanf("7","%n",x);"#,
        r#"local int x; SScanf("7","%0d",x);"#,
        r#"local int x; SScanf("7","%9999999999999999999999999999d",x);"#,
        r#"local int x; SScanf("7","%[a-b",x);"#,
        r#"local int x; SScanf("7","%[z-a]",x);"#,
        r#"local int x; SScanf("7.5","%f",x);"#,
        r#"local const int x=4; SScanf("7","%d",x);"#,
        r#"local char b[2]; SScanf("abcd","%s",b);"#,
        r#"local char b[2]; SScanf("abcd","%3c",b);"#,
        r#"SScanf("7","%d");"#,
        r#"ubyte x; SScanf("7","%d",x);"#,
    ] {
        assert!(
            run(&format!("{s} ubyte sentinel;"), &[0; 32]).is_err(),
            "{s}"
        );
    }
}

#[test]
fn utf8_and_utf16_arguments_preserve_surrogate_pairs_up_to_the_terminator() {
    check(
        r#"
        local wstring wide=StringToWString("ü🐈\0z");
        Assert(WStrlen(wide)==3 && wide[1]==0xD83D && wide[2]==0xDC08);
        local int ok=WStringToString(wide)=="ü🐈";
    "#,
    );
}
