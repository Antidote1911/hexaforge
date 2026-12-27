use hexaforge_core::Snapshot;
use hexaforge_models::{
    Open, Report,
    language::{self, Language, Request},
};

fn run(code: &str) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(vec![0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]),
        Request::new(Language::Template, 3..11),
        &mut |_, _| true,
    )
}
#[test]
fn absolute_and_relative_placements_do_not_consume_the_outer_cursor() {
    let r = run("ubyte tag; struct Block {
        ubyte a; ubyte other <localpos=5>; ubyte absolute <pos=(FileSize()-1)>;
        ubyte b;
    } h; ubyte tail; local int current=FTell();")
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[1].range, 4..6);
    assert_eq!(f[1].children[1].range, 9..10);
    assert_eq!(f[1].children[2].range, 10..11);
    assert_eq!(f[2].range, 6..7);
    assert_eq!(r.variables.locals[0].value, 4);
    assert_eq!(r.root.at(10).unwrap().path, "h.absolute");
    assert_eq!(r.root.at(9).unwrap().path, "h.other");
    assert!(r.root.at(8).unwrap().path != "h");
    for code in [
        "ushort x <pos=7>;",
        "ubyte x <pos=2,localpos=3>;",
        "ubyte x <pos=(-1)>;",
    ] {
        assert!(run(code).is_err(), "{code}");
    }
}
#[test]
fn names_styles_and_hidden_conditions_keep_the_original_identifiers() {
    let r=run(r#"typedef ubyte ID <style=sHeading1,format=hex>;
        struct Info {
            ID version <name="Version du format",comment="Champ principal",fgcolor=0x332211,bgcolor=(this==1?cRed:cBlue)>;
            ID data <format=binary,style=sData>;
            ubyte reserved <hidden=(this==3)>;
        } block <open=suppress,style=sSection1Accent>;
        ubyte marker <format=decimalhex,style=sMarker>;
        ubyte oct <format=octal>;
        local int n=block.version+block.reserved;"#).unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].children.len(), 2);
    assert_eq!(
        f[0].presentation.as_ref().unwrap().open,
        Some(Open::Suppress)
    );
    let v = &f[0].children[0];
    assert_eq!(v.label(), "Version du format");
    assert_eq!(v.path, "block.version");
    assert_eq!(v.comment, "Champ principal");
    assert_eq!(v.value, "0x1");
    assert_eq!(
        v.presentation.as_ref().unwrap().foreground,
        Some([17, 34, 51])
    );
    assert_eq!(v.color, [255, 0, 0]);
    assert_eq!(f[0].children[1].value, "0b10");
    assert_eq!(f[1].value, "4 (0x4)");
    assert_eq!(f[2].value, "0o5");
    assert_eq!(r.variables.locals[0].value, 4);
}

#[test]
fn attribute_functions_read_fields_and_compute_a_bounded_deferred_size() {
    let code = r#"typedef ubyte Index <read=IndexText,comment=Explain,bgcolor=Tint>;
        string IndexText(Index &x){return Str("ID %04X",x);}
        string Explain(Index x){if(x==1)return "Principal";return "Autre";}
        int Tint(Index x){return x==1?cGreen:cBlue;}
        int Pointer(){return FileSize()-1;}
        struct Packet { ubyte length; ubyte body[length]; } <size=PacketSize>;
        int PacketSize(Packet &p){return 1+ReadUByte(startof(p));}
        Index first; Packet data;
        ubyte last <pos=Pointer,read=Str("%d %%",this*10)>;
        ubyte next;
        local int n=FTell();"#;
    let r = run(code).unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].value, "ID 0001");
    assert_eq!(f[0].comment, "Principal");
    assert_eq!(f[0].color, [0, 255, 0]);
    assert!(f[0].read_only && f[0].kind.is_none());
    assert_eq!(f[1].range, 4..7);
    assert_eq!(f[2].value, "80 %");
    assert_eq!(f[2].range, 10..11);
    assert_eq!(f[3].range, 7..8);
    let r = r.load_page("data", 0, 1, &mut |_, _| true).unwrap();
    assert_eq!(r.root.children[1].children[1].range, 5..7);
}
#[test]
fn string_helpers_and_inline_struct_labels_preserve_unformatted_values() {
    let r=run(r#"string Label(string s,int n){return Str("%s%02d",s,n);}
        struct Pair{ubyte a,b;} p <name=Label("Bloc ",this.a),read=Str("%d / %d",this.a,this.b),comment=(this.b>1?"Deux":"Un")>;
        local int i=p.b;"#).unwrap();
    let f = &r.root.children[0];
    assert_eq!(f.label(), "Bloc 01");
    assert_eq!(f.value, "1 / 2");
    assert_eq!(f.comment, "Deux");
    assert_eq!(f.children[1].integer, Some(2));
    assert_eq!(
        r.variables
            .locals
            .iter()
            .find(|l| l.path == "i")
            .unwrap()
            .value,
        2
    );
}

#[test]
fn named_and_inline_writers_only_compute_checked_replacements() {
    let r = run(r#"typedef ushort Scaled <read=Show,write=Store>;
        string Show(Scaled &raw){return Str("%d",raw*2);}
        void Store(Scaled &raw, string text){raw=Atoi(text)/2;}
        BigEndian(); Scaled x;
        byte y <read=Str("%d",this+1),write=(this=Atoi(value)-1)>;"#)
    .unwrap();
    let x = &r.root.children[0];
    assert_eq!(x.value, "516");
    let writer = x.writer().unwrap();
    assert_eq!(writer.encode("1026").unwrap(), [2, 1]);
    assert!(writer.encode("not a number").is_err());
    assert!(writer.encode("131072").is_err());
    assert_eq!(x.integer, Some(258));
    let y = &r.root.children[1];
    assert_eq!(y.value, "4");
    assert_eq!(y.writer().unwrap().encode("-5").unwrap(), [250]);
    assert!(y.writer().unwrap().encode("200").is_err());
}

#[test]
fn errors_in_attribute_code_never_grant_write_access() {
    for s in [
        r#"int bad(ubyte &v){v=3;return v;} ubyte v <bgcolor=bad>;"#,
        "ubyte bad <fgcolor=0x1000000>;",
        "ubyte bad <style=sMissing>;",
        "ubyte bad <write=undocumented>;",
        r#"ubyte bad <read=Str("%n",this)>;"#,
        "ubyte bad <pos=(FileSize()+1)>;",
        "typedef A A; A bad <pos=0>;",
        r#"ubyte bad <read=Str("%d",this),write=missing>;"#,
    ] {
        assert!(run(s).is_err(), "{s}");
    }
    let r = run(r#"ubyte v <read=Str("%d",this),write=(this=ReadUByte(0))>;"#).unwrap();
    assert!(r.root.children[0].writer().unwrap().encode("4").is_err());
}

#[test]
fn the_guide_example_moves_only_the_requested_field() {
    let code = include_str!("../../../examples/models/attributs.bt");
    let bytes = Snapshot::bytes(vec![2, 25, 0, 3, 10, 11, 12, 127]);
    let r = language::evaluate(
        code,
        &bytes,
        Request::new(Language::Template, 0..8),
        &mut |_, _| true,
    )
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].range, 0..3);
    assert_eq!(f[0].value, "Version 2");
    assert_eq!(f[0].children[1].value, "50");
    assert_eq!(
        f[0].children[1].writer().unwrap().encode("120").unwrap(),
        [60, 0]
    );
    assert_eq!(f[1].range, 3..7);
    assert_eq!(f[2].range, 7..8);
    assert_eq!(f[2].color, [0, 255, 0]);
    let r = r.load_page("charge", 0, 1, &mut |_, _| true).unwrap();
    assert_eq!(r.root.children[1].children[1].children.len(), 3);
}

#[test]
fn empty_struct_diagnostics_can_be_disabled_per_declaration() {
    let r = run("struct Empty {}; Empty loud; Empty quiet <warn=false>; ubyte tail;").unwrap();
    assert!(r.root.children[0].diagnostic.is_some());
    assert!(r.root.children[1].diagnostic.is_none());
    assert_eq!(r.root.children[2].range, 3..4);
}

#[test]
fn format_defaults_affect_only_subsequent_integers_and_attributes_take_priority() {
    let report = run(r#"
        typedef ubyte ID <format=decimal>;
        Assert(GetDisplayFormat()==DISPLAY_FORMAT_DECIMAL);
        DisplayFormatHex(); ubyte first;
        Assert(GetDisplayFormat()==DISPLAY_FORMAT_HEX);
        ID second;
        DisplayFormatBinary(); ubyte third;
        Assert(GetDisplayFormat()==DISPLAY_FORMAT_BINARY);
        DisplayFormatOctal(); ubyte fourth;
        Assert(GetDisplayFormat()==DISPLAY_FORMAT_OCTAL);
        DisplayFormatDecimalHex(); ubyte fifth;
        Assert(GetDisplayFormat()==DISPLAY_FORMAT_DECIMAL_HEX);
        DisplayFormatDecimal(); ubyte sixth;
        SetDisplayFormat(DISPLAY_FORMAT_HEX); ubyte seventh <format=binary>;
        ubyte last;
        Assert(first==1 && seventh==7 && last==8);
    "#)
    .unwrap();
    let values = report
        .root
        .children
        .iter()
        .map(|f| f.value.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        values,
        ["0x1", "2", "0b11", "0o4", "5 (0x5)", "6", "0b111", "0x8"]
    );
    assert_eq!(run("ubyte fresh;").unwrap().root.children[0].value, "1");
}

#[test]
fn theme_scale_and_colors_are_per_run_and_palette_values_use_bgr_order() {
    let report = run(r#"
        Assert(ThemeIsDark() && GetStyle()==sNone && GetBackColor()==cNone);
        SetStyle(sHeading1);
        Assert(GetStyle()==sHeading1 && GetStyleBackColor(sHeading1)==GetBackColor());
        Assert(GetStyleForeColor(sHeading1)==GetForeColor() && GetForeColor()==cNone);
        ubyte heading;
        SetColor(0x332211,cRed);
        Assert(GetStyle()==sNone && GetForeColor()==0x332211 && GetBackColor()==cRed);
        ubyte hot;
        ThemeAutoScaleColors(true); ubyte darker;
        SetBackColor(cBlue);
        SetForeColor(cWhite);
        ThemeAutoScaleColors(true,0.25);
        ubyte custom <bgcolor=cGreen>;
        ThemeAutoScaleColors(false);
        ubyte blue;
        SetStyle(sNone);
        ubyte fresh;
    "#)
    .unwrap();
    let f = &report.root.children;
    assert_eq!(f[0].color, [77, 151, 241]);
    assert_eq!(f[1].color, [255, 0, 0]);
    assert_eq!(
        f[1].presentation.as_ref().unwrap().foreground,
        Some([17, 34, 51])
    );
    assert_eq!(f[2].color, [128, 0, 0]);
    assert_eq!(f[3].color, [0, 64, 0]);
    assert_eq!(f[4].color, [0, 0, 255]);
    assert_eq!(
        f[4].presentation.as_ref().unwrap().foreground,
        Some([255, 255, 255])
    );
    assert!(f[5].presentation.is_none());
}

#[test]
fn display_settings_validate_arguments_and_the_documented_example() {
    for s in [
        "SetStyle(777)",
        "SetBackColor(-2)",
        "SetColor(cWhite,0x1000000)",
        "ThemeAutoScaleColors(true,-0.01)",
        "SetDisplayFormat(55)",
        "DisplayFormatHex(1)",
    ] {
        assert!(run(&format!("{s}; ubyte data;")).is_err(), "{s}");
    }
    let report = language::evaluate(
        include_str!("../../../examples/models/presentation.bt"),
        &Snapshot::bytes(include_bytes!("../../../examples/catalogue/thermo.hfm").to_vec()),
        Request::new(Language::Template, 0..5),
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(report.variables.output.text, "Version 1 · 21.5 °C\n");
    assert_eq!(report.root.children[3].value, "215 (0xD7)");
    assert_eq!(report.root.children[3].color, [30, 61, 97]);
}
