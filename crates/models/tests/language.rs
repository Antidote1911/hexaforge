use hexaforge_core::{Access, Document, Snapshot};
use hexaforge_models::{
    Report,
    language::{
        self,
        Language::{self, Pattern, Template},
        Request,
    },
};
use std::time::Duration;

fn run(lang: Language, code: &str, bytes: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(bytes.to_vec()),
        Request::new(lang, 0..bytes.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn bmp_profiles_produce_the_same_editable_ranges() {
    let mut b = vec![0; 58];
    b[..2].copy_from_slice(b"BM");
    b[2] = 58;
    b[10] = 54;
    b[14] = 40;
    b[18] = 1;
    b[22] = 1;
    b[26] = 1;
    b[28] = 24;
    let mut docs = Vec::new();
    for (profile, code) in [
        (Template, include_str!("../../../examples/models/bitmap.bt")),
        (
            Pattern,
            include_str!("../../../examples/models/bitmap.hexpat"),
        ),
    ] {
        let mut bytes = vec![9; 17];
        bytes.extend(&b);
        let mut doc = Document::from_bytes(bytes, Access::Resizable);
        let inspect = |doc: &Document| {
            language::evaluate(
                code,
                doc.snapshot(),
                Request::new(profile, 17..doc.len()),
                &mut |_, _| true,
            )
            .unwrap()
        };
        let report = inspect(&doc);
        assert_eq!(report.root.children.len(), 2);
        let width = report.root.at(36).unwrap();
        assert_eq!(width.path, "image.largeur");
        assert_eq!(width.range, 35..39);
        assert_eq!(width.value, "1");
        assert_eq!(report.root.at(17).unwrap().value, "\"BM\"");
        let change = width.kind.unwrap().encode("512", 4, width.big).unwrap();
        doc.replace(width.range.clone(), change, "Test").unwrap();
        assert_eq!(inspect(&doc).root.at(35).unwrap().value, "512");
        assert_eq!(doc.snapshot().slice(35..39).unwrap(), [0, 2, 0, 0]);
        docs.push(doc.snapshot().slice(0..doc.len()).unwrap());
        doc.undo().unwrap();
        assert_eq!(doc.snapshot().slice(17..doc.len()).unwrap(), b);
    }
    assert_eq!(docs[0], docs[1]);
}

#[test]
fn arrays_nested_fields_unions_strings_and_endian_overrides() {
    let code = r#"
    #pragma endian big
    enum Type : u8 { Vide, Releve = 7 };
    using Taille = u16;
    struct Header { Type tag; Taille nombre; };
    union Pair { u16 mot; u8 octets[2]; };
    Header entete @ 0;
    le Pair echantillons[entete.nombre] @ $;
    char nom[] @ $;
    float reel @ $;
    "#;
    let r = run(Pattern, code, b"\x07\0\x02\x01\x02\x03\x04A\0\x3F\x80\0\0").unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].children[0].value, "Releve (7)");
    assert!(f[0].children[1].big);
    assert_eq!(f[1].children[0].children[0].value, "513");
    assert_eq!(
        f[1].children[1].children[1].children[1].path,
        "echantillons[1].octets[1]"
    );
    assert_eq!(f[1].children[1].children[1].children[1].value, "4");
    assert_eq!(f[2].value, "\"A\"");
    assert_eq!(f[2].range, 7..9);
    assert_eq!(f[3].value, "1.0");
    assert_eq!(f[3].range, 9..13);
}

#[test]
fn template_seek_signed_enum_and_terminated_string() {
    let r=run(Template,"typedef enum <int8> { NEG = -1, ZERO } E; E tag; FSeek(3); BigEndian(); ushort n; string s;",b"\xFF\x42\x43\x12\x34XY\0").unwrap();
    assert_eq!(r.root.children[0].value, "NEG (-1)");
    let n = &r.root.children[1];
    assert_eq!(n.value, "4660");
    assert_eq!(n.kind.unwrap().encode("1", 2, n.big).unwrap(), [0, 1]);
    assert_eq!(r.root.children[2].value, "\"XY\"");
    assert_eq!(r.root.children[2].range, 5..8);
}

#[test]
fn packed_and_padded_bitfields_cross_bytes_in_both_orders() {
    for (big, data) in [(false, [0x21, 0xf3]), (true, [0x13, 0x2f])] {
        let pattern = format!(
            "bitfield Flags {{ a:4; b:8; signed c:4; }}; {} Flags flags @ 0;",
            if big { "be" } else { "le" }
        );
        let template = format!(
            "{} typedef struct {{ ushort a:4; ushort b:8; short c:4; }} Flags; Flags flags;",
            if big {
                "BigEndian();"
            } else {
                "LittleEndian();"
            }
        );
        for (lang, code) in [(Pattern, pattern), (Template, template)] {
            let report = run(lang, &code, &data).unwrap();
            let flags = &report.root.children[0];
            assert_eq!(flags.range, 0..2);
            assert_eq!(flags.children[0].value, "1");
            assert_eq!(flags.children[1].bits(), 4..12);
            assert_eq!(flags.children[1].range, 0..2);
            assert_eq!(flags.children[1].value, "50");
            assert_eq!(flags.children[2].value, "-1");
        }
    }
}

#[test]
fn invalid_scripts_and_bounds_have_source_diagnostics() {
    for (lang, code, line) in [
        (Template, "// Entête\nuint taille;", 2),
        (Pattern, "u8 x @ 0;\nchar nom[] @ $;", 2),
        (Template, "ushort x;\nwhile(true) {}", 2),
        (Pattern, "u8 x @ 0;\n#include <other>", 2),
        (Pattern, "u16 m;", 1),
        (Template, "u16 m @ 0;", 1),
        (Pattern, "u8 n @ 0xFFFFFFFFFFFFFFFF;", 1),
        (Template, "typedef A A; A x;", 1),
        (Pattern, "struct R { R sous; }; R r @ 0;", 1),
        (Template, "uint x[0xffffffffffffffff];", 1),
        (Template, "/* fin", 1),
        (Pattern, "u8 a @ 0;\n u8 a @ 1;", 2),
        (Template, "ushort a:17;", 1),
        (Pattern, "bitfield Bad { a:0; }; Bad bad @ 0;", 1),
    ] {
        let err = run(lang, code, &[1, 2]).unwrap_err();
        assert_eq!(err.line, line, "{code} — {err}");
    }
}

#[test]
fn enforced_budgets_and_interruptions_never_publish_partial_results() {
    let src = Snapshot::repeated(vec![3], 100_000).unwrap();
    let run = |request| {
        language::evaluate("ubyte a[5000];", &src, request, &mut |_, _| true).unwrap_err()
    };
    let mut request = Request::new(Template, 0..src.len());
    request.limits.fields = 32;
    assert!(run(request.clone()).message.contains("champs"));
    request.limits = Default::default();
    request.limits.memory = 10000;
    assert!(run(request.clone()).message.contains("mémoire"));
    request.limits = Default::default();
    request.limits.time = Duration::ZERO;
    assert!(run(request.clone()).message.contains("Temps"));
    request.limits = Default::default();
    request.limits.value_bytes = 8;
    assert!(
        language::evaluate("char t[9];", &src, request.clone(), &mut |_, _| true)
            .unwrap_err()
            .message
            .contains("longue")
    );
    let e = language::evaluate("ubyte a[5000];", &src, request, &mut |n, _| n < 500).unwrap_err();
    assert!(e.message.contains("interrompue"));
}

#[test]
fn equivalent_loops_helpers_and_conditional_members_read_only_bound_fields() {
    let source = [3, 1, 32, 2, 0x34, 0x12, 1, 127];
    for (lang, code) in [
        (
            Template,
            include_str!("../../../examples/models/mesures.bt"),
        ),
        (
            Pattern,
            include_str!("../../../examples/models/mesures.hexpat"),
        ),
    ] {
        let report = run(lang, code, &source).unwrap();
        let root = &report.root;
        assert_eq!(root.children.len(), 4);
        for (index, range, value) in [(0, 2..3, "32"), (1, 4..6, "4660"), (2, 7..8, "127")] {
            let item = &root.children[index + 1].children[1];
            assert_eq!(item.path, format!("mesure[{index}].valeur"));
            assert_eq!(item.range, range);
            assert_eq!(item.value, value);
        }
        let mut too_short = source;
        too_short[0] = 4;
        assert!(
            run(lang, code, &too_short)
                .unwrap_err()
                .message
                .contains("tronquée")
        );
    }
}

#[test]
fn local_storage_scopes_and_explicit_integer_conversions() {
    let src = r#"
    local int compteur = 1;
    const int facteur = 2;
    int calcul(int valeur) {
        local int compteur = valeur * facteur;
        while (compteur < 8) { compteur += 2; }
        return compteur / 2;
    }
    if ((ubyte)257 == 1 && (byte)255 == -1) {
        local int mesure = calcul(1);
        FSeek(mesure - compteur);
    }
    ushort sortie;
    "#;
    let r = run(Template, src, &[1, 2, 3, 4, 5]).unwrap();
    assert_eq!(r.root.children.len(), 1);
    assert_eq!(r.root.children[0].range, 3..5);
    assert_eq!(r.root.children[0].value, "1284");
    let r = run(
        Pattern,
        "using Tag = u8; const u32 n = 1 + 2 * 3; u8 a @ Tag(258) + (n >> 2);",
        &[2, 4, 6, 8],
    )
    .unwrap();
    assert_eq!(r.root.children[0].value, "8");
}

#[test]
fn expressions_short_circuit_and_preserve_signed_values() {
    let src = "int8 a; if (a < 0 && (1 || 1/0)) { ubyte b[(a == -1) ? 2 : 1/0]; }";
    let r = run(Template, src, &[255, 9, 10]).unwrap();
    assert_eq!(r.root.children[1].range, 1..3);
    let r = run(
        Template,
        "ubyte n; if (n && 1/n) ubyte tail; else ushort full;",
        &[0, 2, 3],
    )
    .unwrap();
    assert_eq!(r.root.children[1].name, "full");
    let r = run(Pattern, "u8 x @ (5 ^ 1) & 7 | 1;", &[0; 6]).unwrap();
    assert_eq!(r.root.children[0].range, 5..6);
}

#[test]
fn break_continue_and_return_only_leave_the_expected_scope() {
    let code = "fn f(s32 x) { for (auto k = 0, k < 10, k += 1) { if (x == k) return k; } return 0; }; for (auto j = 0, j < 20, j += 1) { if (j == 0) continue; if (j > f(3)) break; u8 item @ j; }";
    let r = run(Pattern, code, &[0, 1, 2, 3]).unwrap();
    assert_eq!(r.root.children.len(), 3);
    assert_eq!(r.root.children[2].name, "item[2]");
    assert_eq!(r.root.children[2].value, "3");
    let r = run(
        Template,
        "ubyte flag; if (flag == 0) return; uint trailing;",
        &[0],
    )
    .unwrap();
    assert_eq!(r.root.children.len(), 1);
}
#[test]
fn invalid_local_writes_runaway_code_and_arithmetic_fail_with_line_numbers() {
    for (code, part) in [
        ("uint n;\nn = 5;", "variables locales"),
        ("const int n = 2;\nn += 1;", "Constante"),
        ("uint x;\nwhile(true) {}", "opérations"),
        (
            "int f(int x){return f(x);}\nubyte arr[f(1)];",
            "Imbrication",
        ),
        ("uint n;\nubyte bad[1 / 0];", "Division"),
        ("uint n;\nFSeek(-1);", "hors limites"),
        ("uint n;\nFSeek(1 << 64);", "Décalage"),
        ("uint n;\ncontinue;", "hors d’une boucle"),
        (
            "uint n;\nFSeek(18446744073709551615 * 18446744073709551615);",
            "Dépassement",
        ),
        (
            "uint n;\nint duplicate(int a, int a) { return a; }",
            "double",
        ),
        ("uint n;\nFSeek(Unknown(0));", "inconnue"),
    ] {
        let error = run(Template, code, &[0; 8]).unwrap_err();
        assert!(error.message.contains(part), "{code} — {error}");
        assert!(error.line > 0);
    }
    for source in [
        format!("ubyte f[{}0{}];", "(".repeat(4096), ")".repeat(4096)),
        format!("ubyte f[{}1];", "1+".repeat(20000)),
        format!("{}uint x;{}", "if (true) {".repeat(1500), "}".repeat(1500)),
    ] {
        assert!(run(Template, &source, &[0; 8]).is_err());
    }
}

#[test]
fn loops_honor_cancel_without_publishing_a_partial_report() {
    let data = Snapshot::bytes(vec![0; 4]);
    let mut callbacks = 0;
    let error = language::evaluate(
        "uint n; while (true) { }",
        &data,
        Request::new(Template, 0..4),
        &mut |_, _| {
            callbacks += 1;
            callbacks < 10
        },
    )
    .unwrap_err();
    assert!(error.message.contains("interrompue"));
}

#[test]
fn array_and_loop_fields_are_addressable_in_later_expressions() {
    let code = "struct Header { u8 size; }; Header hdr[2] @ 0; for (auto i=0, i < 2, i+=1){ u8 item @ hdr[i].size; } u8 tail @ item[1]+1;";
    let r = run(Pattern, code, &[2, 3, 33, 3, 44]).unwrap();
    assert_eq!(r.root.children.last().unwrap().value, "44");
    assert!(
        run(Pattern, "u8 a[2] @ 0; u8 b @ a[2];", &[1, 2, 3])
            .unwrap_err()
            .message
            .contains("inconnue")
    );
}

#[test]
fn variable_report_tracks_last_assignment_parameters_scopes_and_definitions() {
    let code = "typedef ushort Word;\nlocal int n = 0;\nint twice(\nuint x) {\nlocal int y = x * 2;\nreturn y;\n}\nconst int limit = 3;\nfor (local int i = 0; i < limit; i++) { n += twice(i); }\nWord result;";
    let r = run(Template, code, &[5, 0]).unwrap();
    let local = |name: &str| {
        r.variables
            .locals
            .iter()
            .find(|var| var.path == name)
            .unwrap()
    };
    assert_eq!(local("n").value, 6);
    assert_eq!(local("i").value, 3);
    assert_eq!(local("twice().x").line, 4);
    assert_eq!(local("twice().x").value, 2);
    assert_eq!(local("twice().y").value, 4);
    assert_eq!(r.variables.locals.len(), 5);
    assert!(local("limit").fixed);
    assert_eq!(r.variables.definitions["Word"], 1);
    assert_eq!(r.root.children[0].line, Some(10));
    assert_eq!(r.root.children[0].integer, Some(5));
}

#[test]
fn controls_reorder_channels_preserve_unknown_flags_and_mask_single_bits() {
    use hexaforge_models::{Change, Control};
    let data = [1, 5, 128, 56, 154, 255, 0xF1, 99, 24, 66, 137, 192];
    let report = run(
        Template,
        include_str!("../../../examples/models/controles.bt"),
        &data,
    )
    .unwrap();
    let fields = &report.root.children;
    assert_eq!(fields.len(), 6);
    assert!(matches!(fields[0].control, Some(Control::Check(true))));
    assert_eq!(
        fields[0]
            .encode_change(Change::Check(false), &data[..1])
            .unwrap(),
        [0]
    );
    assert_eq!(fields[1].value, "Lecture | Partage | 0x8000");
    assert_eq!(
        fields[1]
            .encode_change(Change::Flags(2), &data[1..3])
            .unwrap(),
        [2, 128]
    );
    assert_eq!(fields[2].value, "#FF9A38");
    assert_eq!(
        fields[2]
            .encode_change(Change::Color([10, 20, 30, 40]), &data[3..6])
            .unwrap(),
        [30, 20, 10]
    );
    assert_eq!(
        fields[3]
            .encode_change(Change::Check(false), &data[6..7])
            .unwrap(),
        [0xF0]
    );
    assert_eq!(fields[4].range, 7..8);
    assert!(fields[4].read_only && fields[4].kind.is_none());
    assert_eq!(fields[5].value, "#184289C0");
    assert_eq!(
        fields[5]
            .encode_change(Change::Color([10, 20, 30, 40]), &data[8..])
            .unwrap(),
        [10, 20, 30, 40]
    );
}

#[test]
fn controls_respect_big_endian_slices_and_signed_representations() {
    use hexaforge_models::Change;
    let code =
        "BigEndian(); typedef enum <short> { Aucun=0, Haut=0x8000, Bas=1 } Bits <edit=flags>;
        Bits masque; ubyte autres : 2; ubyte choix : 1; uint entier <edit=check>;";
    let report = language::evaluate(
        code,
        &Snapshot::bytes(vec![0, 0x80, 4, 0x91, 0, 0, 0, 0]),
        Request::new(Template, 1..8),
        &mut |_, _| true,
    )
    .unwrap();
    let f = &report.root.children;
    assert_eq!(f[0].value, "Haut | 0x4");
    assert_eq!(
        f[0].encode_change(Change::Flags(1), &[128, 4]).unwrap(),
        [0, 5]
    );
    assert_eq!(
        f[2].encode_change(Change::Check(true), &[0x91]).unwrap(),
        [0xB1]
    );
    assert_eq!(
        f[3].encode_change(Change::Check(true), &[0; 4]).unwrap(),
        [0, 0, 0, 1]
    );
    assert!(f[3].encode_change(Change::Check(true), &[0; 2]).is_err());
    assert!(f[3].encode_change(Change::Flags(1), &[0; 4]).is_err());
}

#[test]
fn hidden_values_still_drive_lengths_and_locks_reach_descendants() {
    use hexaforge_models::Change;
    let report = run(
        Template,
        "typedef ubyte Cache <hidden=true>; typedef Cache Alias;
         Alias n; Alias explicite <hidden=false>;
         typedef struct { ushort v; ubyte choix <edit=check>; } Groupe;
         Groupe liste[n] <edit=none>;",
        &[1, 33, 12, 0, 1],
    )
    .unwrap();
    let f = &report.root.children;
    assert_eq!(f.len(), 2);
    assert_eq!(f[0].path, "explicite");
    assert_eq!(f[0].range, 1..2);
    let g = &f[1].children[0].children;
    assert!(g[0].read_only && g[0].kind.is_none());
    assert!(g[1].encode_change(Change::Check(false), &[1]).is_err());
    let private = run(
        Template,
        "typedef struct { local uint info = 3; ubyte n; } Bloc; Bloc cache <hidden=true>;",
        &[1],
    )
    .unwrap();
    assert!(private.root.children.is_empty() && private.variables.locals.is_empty());
    let report = run(
        Template,
        r##"typedef struct { ubyte r; ubyte g; ubyte b; } RGB
        <edit=color,read=Str("#%02X%02X%02X", r,g,b)>; RGB pixel;"##,
        &[0, 1, 2],
    )
    .unwrap();
    let color = &report.root.children[0];
    assert!(color.read_only && color.children.iter().all(|c| c.kind.is_none()));
    assert!(color.encode_change(Change::Color([0; 4]), &[0; 3]).is_err());
}

#[test]
fn invalid_controls_are_reported_without_evaluating_arbitrary_conversions() {
    for code in [
        "float mauvais <edit=check>;",
        "ubyte multi : 3 <edit=check>;",
        "ubyte mauvais <edit=flags>;",
        "ubyte inconnu <edit=custom>;",
        "ubyte deux <hidden=false,hidden=true>;",
        "ubyte court[2] <edit=color>;",
        "typedef enum <ubyte> { Trop=256 } E <edit=flags>; E options;",
        "ubyte mauvais[3] <edit=color,read=MaFonction()>;",
        r##"typedef struct { ubyte r; ubyte g; ubyte b; } C <edit=color, read=Str("#%02X%02X%02X",r,r,b)>; C c;"##,
        r##"typedef struct { ubyte r; ubyte g; ubyte b; } C <edit=color, read=Str("#%02X%02X%02X",r,g,b),write=SScanf(value,"#%02X%02X%02X",b,g,r)>; C c;"##,
    ] {
        assert_eq!(run(Template, code, &[0; 8]).unwrap_err().line, 1, "{code}");
    }
}
