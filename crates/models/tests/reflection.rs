use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str) -> Result<Report, language::Error> {
    let source = Snapshot::bytes(
        [
            &[255][..],
            include_bytes!("../../../examples/catalogue/thermo.hfm"),
            &[254],
        ]
        .concat(),
    );
    language::evaluate(
        code,
        &source,
        Request::new(Language::Pattern, 1..6),
        &mut |_, _| true,
    )
}

#[test]
fn example_promotes_the_member_without_changing_original_identity() {
    let r = run(include_str!("../../../examples/models/thermometre.hexpat")).unwrap();
    let [sensor, temp] = r.root.children.as_slice() else {
        panic!()
    };
    assert_eq!(sensor.label(), "Capteur · SerieA (1)");
    assert_eq!(sensor.path, "capteur");
    let original = &sensor.children[2];
    assert_eq!(original.label(), "dixiemes");
    assert_eq!(original.comment, "Dixièmes de degré Celsius");
    assert_eq!(original.path, "capteur.dixiemes");
    assert_eq!(temp.path, "dixiemes");
    assert_eq!(temp.label(), "Température · 21.5 °C");
    assert_eq!(temp.comment, "Copie du champ capteur.dixiemes");
    assert_eq!(temp.color, [117, 210, 150]);
    assert_eq!(temp.range, 4..6);
    assert_eq!(temp.range, original.range);
    assert_eq!(temp.integer, Some(215));
    assert_eq!(
        r.variables.output.text,
        "Température · 21.5 °C\nChamps du relevé · 3\n"
    );
}

#[test]
fn declared_attributes_remain_distinct_from_runtime_edits() {
    let r = run(r#"
        u8 id @ 0 [[name("Lot"), comment("Original"), color("aB1122")]];
        builtin::std::core::set_display_name(id, "Public");
        builtin::std::core::set_pattern_comment(id, "Changé");
        builtin::std::print("{} {} {}",
            builtin::std::core::has_attribute(id,"name"),
            builtin::std::core::has_attribute(id,"hidden"),
            builtin::std::core::get_attribute_argument(id,"name",0));
        builtin::std::print("[{}][{}][{}]",
            builtin::std::core::get_attribute_argument(id,"comment",0),
            builtin::std::core::get_attribute_argument(id,"color",0),
            builtin::std::core::get_attribute_argument(id,"absent",0));
    "#)
    .unwrap();
    let id = &r.root.children[0];
    assert_eq!(id.label(), "Public");
    assert_eq!(id.comment, "Changé");
    assert_eq!(id.color, [171, 17, 34]);
    assert_eq!(r.variables.output.text, "1 0 Lot\n[Original][aB1122][]\n");
}

#[test]
fn array_index_nesting_and_members_follow_the_active_record() {
    let r=run(r#"
        struct Point {
            u8 x;
            u8 y;
            builtin::std::core::set_display_name(this,builtin::std::format("N° {}",builtin::std::core::array_index()));
            builtin::std::print("{} {} {}",builtin::std::core::member_count(this), builtin::std::core::has_member(this,"x"), builtin::std::core::has_member(this,"z"));
        };
        Point table[2] @ 0;
        builtin::std::print("{} {} {}",builtin::std::core::array_index(),builtin::std::core::member_count(table),builtin::std::core::has_member(table,"[1]"));
        builtin::std::print("{} {}",builtin::std::core::has_member(table[1],"y"), builtin::std::core::formatted_value(table[1].y));
    "#).unwrap();
    assert_eq!(r.variables.output.text, "2 1 0\n2 1 0\n0 2 1\n1 215\n");
    let children = &r.root.children[0].children;
    assert_eq!(children[0].label(), "N° 0");
    assert_eq!(children[1].label(), "N° 1");
}

#[test]
fn enum_membership_and_indirect_model_functions() {
    let r=run(r#"
        enum Id : u8 { OK = 72 };
        Id a @ 0;
        Id b @ 1;
        u8 c @ 2;
        fn triple(u8 n) { return 3 * n; };
        str f = "triple";
        builtin::std::print("{} {} {}",builtin::std::core::is_valid_enum(a),builtin::std::core::is_valid_enum(b),builtin::std::core::is_valid_enum(c));
        builtin::std::print("{}",builtin::std::core::execute_function(f,c));
    "#).unwrap();
    assert_eq!(r.variables.output.text, "1 0 0\n3\n");
}

#[test]
fn failed_read_restores_display_palette_order_and_copied_fields() {
    let r = run(r#"
        #pragma endian little
        struct Header { u8 a; };
        Header h @ 0;
        builtin::std::core::set_pattern_palette_colors(0x030201,0xF6060504);
        try {
            builtin::std::core::set_pattern_comment(h,"Transient");
            builtin::std::core::set_endian(1);
            builtin::std::core::insert_pattern(h.a);
            u8 tentative @ 2;
            u64 overrun @ 0;
        } catch { builtin::std::core::insert_pattern(h.a); }
        u16 x @ 0;
        u16 y @ 0;
        builtin::std::core::reset_pattern_palette();
        u16 z @ 0;
        fn big() { builtin::std::core::set_endian(1); };
        big();
        u16 b @ 0;
        builtin::std::print("{} {} {} {}",a,x,b,builtin::std::core::get_endian());
    "#)
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f.len(), 6);
    assert!(f[0].comment.is_empty());
    assert_eq!(f[2].color, [1, 2, 3]);
    assert_eq!(f[3].color, [4, 5, 6]);
    assert_eq!(f[4].color, [1, 2, 3]);
    assert_eq!(r.variables.output.text, "72 17992 18502 1\n");
}

#[test]
fn sections_and_inserted_groups_keep_their_own_names() {
    let r = run(r#"
        struct Values { u8 a; u8 b; };
        struct Packet { Values pair; u8 seq; };
        Packet p @ 0;
        builtin::std::core::insert_pattern(p.pair);
        builtin::std::core::set_display_name(pair.b,"Y");
        auto id=builtin::std::mem::create_section("Mémoire");
        builtin::std::mem::copy_value_to_section(pair,id,0);
        u8 clone @ 1 in id;
        builtin::std::core::set_display_name(clone,"B");
        builtin::std::print("{} {} {}",pair.a,pair.b,builtin::std::core::member_count(pair));
    "#)
    .unwrap();
    assert_eq!(r.variables.output.text, "72 70 2\n");
    assert_eq!(r.root.children[1].children[1].label(), "Y");
    assert_eq!(r.root.children[0].children[0].children[1].label(), "b");
    assert_eq!(r.variables.sections.computed[&1].fields[0].label(), "B");
}

#[test]
fn unavailable_members_invalid_arguments_and_conflicts_are_diagnostics() {
    for call in [
        "set_endian(3)",
        "insert_pattern(a)",
        "member_count(inconnu)",
        "set_pattern_palette_colors()",
        "set_pattern_color(a,0x100000000)",
        "get_attribute_argument(a,\"name\",1)",
        "execute_function(\"absent\")",
        "get_endian(1)",
    ] {
        let code = format!("u8 a @ 0 [[name(\"OK\")]]; auto result=builtin::std::core::{call};");
        assert!(run(&code).is_err(), "{call}");
    }
    assert!(run("u8 a @ 0; builtin::std::core::insert_pattern(a);").is_err());
    assert!(
        run("struct S {u8 a;}; S h @ 0; u8 a @ 1; builtin::std::core::insert_pattern(h.a);")
            .is_err()
    );
}
