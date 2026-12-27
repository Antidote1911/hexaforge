use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str) -> Result<Report, language::Error> {
    let source = Snapshot::bytes((0..32).collect());
    language::evaluate(
        code,
        &source,
        Request::new(Language::Pattern, 9..25),
        &mut |_, _| true,
    )
}

#[test]
fn computed_fields_are_relative_to_their_own_section_and_files_are_snapshots() {
    let report = run(include_str!("../../../examples/models/sections.hexpat")).unwrap();
    assert_eq!(report.root.children.len(), 1);
    assert_eq!(report.root.children[0].range, 9..25);
    let s = &report.variables.sections;
    assert_eq!(s.files.len(), 3);
    let preview = &s.computed[&1];
    assert_eq!(&preview.data[..4], b"HF01");
    assert_eq!(preview.fields.len(), 1);
    assert_eq!(preview.fields[0].range, 0..16);
    assert_eq!(preview.fields[0].children[1].children[0].integer, Some(13));
    let raw = &s.files["source/paquet.bin"];
    assert_eq!(raw.section, 0);
    assert_eq!(raw.range, 9..25);
    assert_eq!(raw.data, (9..25).collect::<Vec<_>>());
    assert_eq!(s.files["export/donnees.bin"].section, 1);
    assert_eq!(s.files["export/donnees.bin"].range, 4..16);
    assert_eq!(s.files["export/apercu.bin"].data, preview.data);
}

#[test]
fn sections_support_offsets_gaps_overlap_and_references_to_earlier_fields() {
    let report = run(r#"
        u8 main[4] @ 0;
        auto id = builtin::std::mem::create_section("test");
        builtin::std::mem::set_section_size(id, 8);
        builtin::std::mem::copy_value_to_section(main, id, 1);
        builtin::std::mem::copy_to_section(id, 1, id, 2, 4);
        u8 data[builtin::std::mem::get_section_size(id)] @ 0 in id;
        u8 suite @ $;
        builtin::hex::core::add_virtual_file("sous/d.bin", data[3]);
    "#)
    .unwrap();
    let s = &report.variables.sections;
    assert_eq!(s.computed[&1].data, [0, 9, 9, 10, 11, 12, 0, 0]);
    assert_eq!(s.files["sous/d.bin"].data, [10]);
    assert_eq!(report.root.children[1].range, 13..14);
}

#[test]
fn a_section_can_be_the_only_output_and_can_be_deleted_before_placement() {
    let r = run(r#"auto id = builtin::std::mem::create_section("calcul");
        builtin::std::mem::copy_value_to_section("ABC\n",id,0);
        char message[4] @ 0 in id;"#)
    .unwrap();
    assert!(r.root.children.is_empty());
    assert_eq!(r.variables.sections.computed[&1].data, b"ABC\n");
    let r = run(r#"auto id = builtin::std::mem::create_section("calcul");
        builtin::std::mem::delete_section(id); u8 n @ 0;"#)
    .unwrap();
    assert!(r.variables.sections.is_empty());
}

#[test]
fn invalid_ranges_paths_and_mutating_the_primary_section_are_rejected() {
    let prefix = r#"u8 header[2] @ 0; auto id = builtin::std::mem::create_section("test");"#;
    for stmt in [
        "builtin::std::mem::set_section_size(0, 4);",
        "builtin::std::mem::set_section_size(id, 8388609);",
        "builtin::std::mem::copy_to_section(0, 14, id, 0, 3);",
        "builtin::std::mem::copy_to_section(0, 0, id, 0xFFFFFFFFFFFFFFFF, 2);",
        "builtin::std::mem::copy_to_section(0, 0, id, 0, 0xFFFFFFFFFFFFFFFF);",
        "builtin::std::mem::copy_value_to_section(header, 0, 0);",
        "u8 n @ 0 in id;",
        "u8 n @ 0 in 18;",
        "builtin::std::mem::set_section_size(id,2); u8 n @ 0 in id; builtin::std::mem::delete_section(id);",
        r#"builtin::hex::core::add_virtual_file("../test", header);"#,
        r#"builtin::hex::core::add_virtual_file("/nom", header);"#,
        r#"builtin::hex::core::add_virtual_file("test", header); builtin::hex::core::add_virtual_file("test/a", header);"#,
        r#"builtin::hex::core::add_virtual_file("a/b", header); builtin::hex::core::add_virtual_file("a", header);"#,
        r#"builtin::hex::core::add_virtual_file("x", absent);"#,
    ] {
        let result = run(&format!("{prefix}\n{stmt}"));
        assert_eq!(result.unwrap_err().line, 2, "{stmt}");
    }
}
