use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str) -> Result<Report, language::Error> {
    let data = Snapshot::bytes(vec![0, 0, 0, 0, 0, 0x42, 7, 0x34, 0x12]);
    language::evaluate(
        code,
        &data,
        Request::new(Language::Template, 5..9),
        &mut |_, _| true,
    )
}
fn local(r: &Report, path: &str) -> i128 {
    r.variables
        .locals
        .iter()
        .find(|v| v.path == path)
        .unwrap_or_else(|| panic!("{path}"))
        .value
}

#[test]
fn parent_and_this_are_references_in_a_shifted_selection() {
    let r = run(include_str!("../../../examples/models/positions.bt")).unwrap();
    assert_eq!(r.root.children[0].range, 5..9);
    assert_eq!(local(&r, "entete.detail.copie"), 66);
    assert_eq!(local(&r, "entete.identifiant"), 66);
    assert_eq!(local(&r, "position"), 2);
    assert_eq!(local(&r, "taille"), 4);
    assert_eq!(local(&r, "present"), 1);
    assert_eq!(local(&r, "disponible"), 1);
}

#[test]
fn introspection_resolves_types_and_does_not_evaluate_missing_names() {
    let r = run("typedef ushort Word;
        struct Point { ubyte x,y; }; union Data { Point p; uint all; };
        local int a=sizeof(Word)+sizeof(double)+sizeof(unsigned short int);
        local int b=sizeof(struct Point)+sizeof(union Data);
        local int root=(this == NULL);
        local int f=function_exists(FTell) + function_exists(FileSize) + function_exists(unknown);
        local int absent=exists(p); Point p;
        local int live=exists(p)+exists(p.x)+exists(p.z)+exists(a);
        local int c=sizeof(live)+sizeof(p.x);
        local int copy=parentof(p.y).x;")
    .unwrap();
    for (name, value) in [
        ("a", 12),
        ("b", 6),
        ("root", 1),
        ("f", 2),
        ("absent", 0),
        ("live", 3),
        ("c", 5),
        ("copy", 66),
    ] {
        assert_eq!(local(&r, name), value, "{name}");
    }
}

#[test]
fn variable_records_have_a_runtime_size_and_an_end_relative_to_start() {
    let r = run(
        "struct Header { ubyte count; if (this.count) { ushort next; }
            local int partial=sizeof(this); } h;
            local int n=sizeof(h); local int offset=startof(parentof(h.next));",
    )
    .unwrap();
    assert_eq!(local(&r, "h.partial"), 3);
    assert_eq!(local(&r, "n"), 3);
    assert_eq!(local(&r, "offset"), 0);
}
#[test]
fn inspecting_a_deferred_tail_does_not_expand_the_array() {
    let data = Snapshot::bytes(vec![42; 200000]);
    let r = language::evaluate(
        "struct Item { ubyte a,b; }; Item rows[100000];
        local int ok=exists(rows[99999].b) && !exists(rows[100000]);
        local int last=startof(rows[99999].b);
        local int stride=sizeof(rows[99999]); local int size=sizeof(rows);",
        &data,
        Request::new(Language::Template, 0..200000),
        &mut |_, _| true,
    )
    .unwrap();
    assert_eq!(local(&r, "ok"), 1);
    assert_eq!(local(&r, "last"), 199999);
    assert_eq!(local(&r, "stride"), 2);
    assert_eq!(local(&r, "size"), 200000);
    assert!(r.root.children[0].children.is_empty());
    let loaded = r.load_page("rows", 0, 3, &mut |_, _| true).unwrap();
    assert_eq!(loaded.root.children[0].children.len(), 3);
    assert_eq!(local(&loaded, "last"), 199999);
}
#[test]
fn invalid_queries_and_unsupported_c_declarators_are_explained() {
    for (code, message) in [
        (
            "ubyte top; local int x=parentof(top).n;",
            "structure parente",
        ),
        (
            "struct V { if(1){ubyte x;} }; local int n=sizeof(V); ubyte q;",
            "variable",
        ),
        ("local int n; local int a=startof(n); ubyte q;", "adresse"),
        ("ubyte *p;", "pointeurs C"),
        ("ubyte p[2][2];", "multidimensionnel"),
        ("int f(int *p){return 1;} ubyte a;", "pointeurs C"),
    ] {
        let error = run(code).unwrap_err().to_string();
        assert!(
            error.to_lowercase().contains(&message.to_lowercase()),
            "{code} gave {error}"
        );
    }
    assert!(run("void set(struct R &r){r.code=8;} struct R{ubyte code;} r; set(r);").is_err());
}

#[test]
fn local_records_and_repeated_fields_respect_scope_and_aliases() {
    let r = run("struct Pair { ubyte a,b; }; local Pair temp; temp.a=3;
        local int n=sizeof(temp)+exists(temp)+parentof(temp.b).a;
        Pair x; Pair x;
        local int latest=startof(x.b); local int first=startof(x[0].b);")
    .unwrap();
    assert_eq!(local(&r, "n"), 6);
    assert_eq!(local(&r, "latest"), 3);
    assert_eq!(local(&r, "first"), 1);
}
