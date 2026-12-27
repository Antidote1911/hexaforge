use super::*;
use hexaforge_core::Snapshot;
use hexaforge_models::language::{Language, Request, evaluate};

#[test]
fn filter_local_values_type_and_field_locations() {
    let report = evaluate(
        "typedef ushort Word;\nlocal int delta = -4;\nWord ptr[2];",
        &Snapshot::bytes(vec![0x10, 0, 0xF0, 0]),
        Request::new(Language::Template, 0..4),
        &mut |_, _| true,
    )
    .unwrap();
    let mut viewer = Viewer::default();
    let rows = viewer.rows(&report);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].value(Format::Hex), "-0x4");
    assert_eq!(rows[0].line(), Some(2));
    assert_eq!(rows[1].definition(&report), Some(1));
    assert_eq!(rows[2].line(), Some(3));
    assert_eq!(rows[2].value(Format::Binary), "0b10000");
    assert_eq!(rows[3].cell(3, Base(0x100), Format::Hex, &report), "0x102");
    viewer.scope = Scope::Local;
    assert_eq!(viewer.rows(&report).len(), 1);
    viewer.scope = Scope::Fields;
    viewer.query = "0xf0".into();
    viewer.format = Format::Hex;
    let rows = viewer.rows(&report);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path(), "ptr[1]");
}

#[test]
fn address_and_sector_targets_are_checked_in_physical_space() {
    let mut t = Tab::default();
    t.doc.replace(0..0, vec![0; 64], "Test").unwrap();
    t.base = Base(0x100);
    t.nav.sector_default = 16;
    let mut local = LocalValue {
        binding: hexaforge_models::language::Binding::Local,
        path: "n".into(),
        value: 0x101,
        text: None,
        ty: "int".into(),
        line: 1,
        fixed: false,
    };
    assert_eq!(Row::Local(&local).destination(&t, false), Some(1));
    assert_eq!(Row::Local(&local).destination(&t, true), None);
    local.value = 3;
    assert_eq!(Row::Local(&local).destination(&t, true), Some(48));
    assert_eq!(Row::Local(&local).destination(&t, false), None);
    for value in [-1, 4, u64::MAX as i128] {
        local.value = value;
        assert_eq!(Row::Local(&local).destination(&t, true), None);
    }
}
