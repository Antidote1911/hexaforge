use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(data.to_vec()),
        Request::new(Language::Template, 0..data.len() as u64),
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
fn parameterized_structs_and_local_members_do_not_consume_extra_bytes() {
    let report = run(
        include_str!("../../../examples/models/parametres.bt"),
        &[3, 16, 17, 18, 32, 33, 1],
    )
    .unwrap();
    let f = &report.root.children;
    assert_eq!(f.len(), 4);
    assert_eq!(f[1].range, 1..4);
    assert_eq!(f[2].range, 4..6);
    assert_eq!(f[3].range, 6..7);
    assert_eq!(local(&report, "premier.longueur"), 3);
    assert_eq!(local(&report, "suivant.longueur"), 2);
    assert_eq!(local(&report, "bilan.total"), 6);
    assert_eq!(local(&report, "bilan.limite"), 3);
    assert_eq!(local(&report, "ajouter().total"), 6);
}

#[test]
fn forwarded_references_share_one_location_even_when_passed_twice() {
    let code = "void inc(int &n, int delta=1){ n+=delta; }
        int doubler(int &a, int &b){ inc(a); inc(b,a); return a; }
        local int n=2; local int m=doubler(n,n); ubyte tail[m];";
    let r = run(code, &[0; 6]).unwrap();
    assert_eq!(local(&r, "n"), 6);
    assert_eq!(local(&r, "m"), 6);
    assert_eq!(local(&r, "doubler().a"), 6);
    assert_eq!(local(&r, "doubler().b"), 6);
    assert_eq!(r.root.children[0].range, 0..6);
}

#[test]
fn nested_local_records_are_zero_initialized_and_addressable() {
    let code="struct Stats { ushort count; int errors; }; local Stats stats;
        local struct { int version; local struct { int limit; } bounds; } config;
        config.bounds.limit=3; stats.count=config.bounds.limit; stats.count++; ubyte input[stats.count];";
    let r = run(code, &[1; 4]).unwrap();
    assert_eq!(local(&r, "stats.errors"), 0);
    assert_eq!(local(&r, "stats.count"), 4);
    assert_eq!(local(&r, "config.bounds.limit"), 3);
    assert_eq!(r.root.children.len(), 1);
}

#[test]
fn forward_declarations_recursive_nodes_and_parameterized_unions() {
    let code="struct Node; struct Node { ubyte children; for(local int i=0; i<children; i++){ Node child; } } root;
        union Trailer(int n=2) { ushort value; ubyte bytes[n]; }; Trailer tail(3);";
    let r = run(code, &[2, 1, 0, 0, 5, 6, 7]).unwrap();
    let root = &r.root.children[0];
    assert_eq!(root.range, 0..4);
    assert_eq!(root.children[1].children[1].path, "root.child[0].child[0]");
    assert_eq!(root.children[2].range, 3..4);
    assert_eq!(r.root.children[1].range, 4..7);
    assert!(run("struct Loop { Loop again; } sample;", &[1]).is_err());
    assert!(
        run(
            "struct Loop { Loop again; }; local Loop object; ubyte x;",
            &[1]
        )
        .is_err()
    );
}

#[test]
fn invalid_arguments_references_and_cycles_have_diagnostics() {
    for code in [
        "int f(int x=1, int y){return x;} ubyte v;",
        "int f(int &x=1){return x;} ubyte v;",
        "void f(int &x){x=2;} f(3); ubyte v;",
        "void f(int &x){x=2;} ubyte v; f(v);",
        "void f(int &x){x=2;} const int c=3; f(c); ubyte v;",
        "void f(int &x){x=2;} local ushort s; f(s); ubyte v;",
        "struct Block(int n){ubyte x[n];}; Block b;",
        "struct Block(int n){ubyte x[n];}; Block b(1,2);",
        "struct Missing; ubyte v;",
        "struct Block { ubyte n; }; Block b(1);",
    ] {
        assert!(run(code, &[1; 8]).is_err(), "{code}");
    }
}

#[test]
fn multiple_declarators_type_modifiers_and_inline_instances_follow_file_order() {
    let code = "local int a=1, b=a+1; struct Header { unsigned char x, y; } first, second;
        struct Header third; unsigned short int n, m; signed char end;
        if (b==2) { ubyte item, item; }";
    let r = run(code, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 255, 1, 2]).unwrap();
    let f = &r.root.children;
    assert_eq!(local(&r, "b"), 2);
    assert_eq!(f[1].children[1].path, "second.y");
    assert_eq!(f[2].range, 4..6);
    assert_eq!(f[3].range, 6..8);
    assert_eq!(f[4].integer, Some(0x0A09));
    assert_eq!(f[5].integer, Some(-1));
    assert_eq!(f[6].path, "item[0]");
    assert_eq!(f[7].path, "item[1]");
}

#[test]
fn unbraced_loop_keeps_all_declarators_in_its_body() {
    let r = run(
        "for(local int i=0;i<2;i++) ubyte a,b; ubyte tail;",
        &[1, 2, 3, 4, 5],
    )
    .unwrap();
    let paths = r
        .root
        .children
        .iter()
        .map(|f| f.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["a[0]", "b[0]", "a[1]", "b[1]", "tail"]);
}
