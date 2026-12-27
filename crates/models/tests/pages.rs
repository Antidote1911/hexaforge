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

#[test]
fn billion_regular_records_only_allocate_for_the_requested_page() {
    let count = 1_500_000_000u64;
    let data = Snapshot::repeated(vec![1, 0, 3, 4], 4 * count + 6).unwrap();
    let mut request = Request::new(Language::Template, 4..data.len());
    request.limits.fields = 40;
    request.revision = 42;
    let first = language::evaluate("typedef struct { ushort n; ubyte a; ubyte b; } R; R rows[1500000000]; ubyte tail[rows[1499999999].n];", &data, request, &mut |_,_|true).unwrap();
    let rows = &first.root.children[0];
    assert!(first.has_pages() && rows.children.is_empty());
    assert_eq!(rows.range, 4..4 * count + 4);
    assert_eq!(first.root.children[1].range, 4 * count + 4..4 * count + 5);
    assert_eq!(rows.page.as_ref().unwrap().stride, 4);
    let next = first
        .load_page("rows", count - 3, 32, &mut |_, _| true)
        .unwrap();
    assert_eq!(next.revision, 42);
    let loaded = &next.root.children[0].children;
    assert_eq!(loaded.len(), 3);
    assert_eq!(loaded[2].children[1].path, "rows[1499999999].a");
    assert_eq!(loaded[2].children[1].range, 4 * count + 2..4 * count + 3);
    assert_eq!(loaded[2].children[1].value, "3");
    assert!(first.load_page("rows", 0, 16, &mut |_, _| true).is_err());
    assert!(next.load_page("rows", count, 1, &mut |_, _| true).is_err());
    assert!(next.load_page("rows", 0, 1, &mut |_, _| false).is_err());
    assert!(next.load_page("rows", 0, 0, &mut |_, _| true).is_err());
    assert!(next.load_page("rows", 0, 1025, &mut |_, _| true).is_err());
    assert_eq!(next.root.children[0].children.len(), 3);
}

#[test]
fn sized_structs_decode_on_access_or_demand_and_enforce_the_advertised_span() {
    let first = run("ubyte size; typedef struct { ushort n; ubyte x; } Header <size=(size+1)>; Header h; ubyte tail[h.n];", &[2,2,0,1,7,9]).unwrap();
    let h = &first.root.children[1];
    assert!(h.children.is_empty());
    assert_eq!(h.range, 1..4);
    assert_eq!(first.root.children[2].range, 4..6);
    let next = first.load_page("h", 0, 1, &mut |_, _| true).unwrap();
    assert_eq!(next.root.children[1].children[0].integer, Some(2));
    assert_eq!(next.root.children[1].children[1].path, "h.x");
    let wrong = run(
        "typedef struct { uint x; } S <size=2>; S s; ushort tail;",
        &[0; 4],
    )
    .unwrap();
    assert!(
        wrong
            .load_page("s", 0, 1, &mut |_, _| true)
            .unwrap_err()
            .message
            .contains("tronquée")
    );
    let small = run("typedef struct { ubyte x; } S <size=2>; S s;", &[0; 2]).unwrap();
    assert!(
        small
            .load_page("s", 0, 1, &mut |_, _| true)
            .unwrap_err()
            .message
            .contains("annoncée")
    );
    assert!(run("typedef struct { ushort x; } S <size=8>; S s;", &[1; 4]).is_err());
    assert!(run("typedef struct { ushort x; } S <size=0>; S s;", &[1; 4]).is_err());
}

#[test]
fn duplicate_names_keep_their_exact_paths_and_latest_value() {
    let r = run(
        "ubyte x; ubyte y[x[0]]; ushort x; ubyte z[x+x[0]];",
        &[1, 0, 2, 0, 10, 20, 30],
    )
    .unwrap();
    let f = &r.root.children;
    assert_eq!(f[0].path, "x[0]");
    assert_eq!(f[2].path, "x[1]");
    assert_eq!(f[3].range, 4..7);
    let r = run(
        "typedef struct { ubyte n; } Bloc; Bloc b; Bloc b; ubyte tail[b.n+b[0].n];",
        &[1, 2, 3, 4, 5],
    )
    .unwrap();
    assert_eq!(r.root.children[2].range, 2..5);
}

#[test]
fn variable_elements_are_not_given_the_stride_of_the_first_record() {
    let s = "typedef struct { ubyte len; ubyte values[len]; } Row; Row r[2]";
    let bytes = [1, 4, 3, 5, 6, 7];
    for tail in [";", " <optimize=false>;"] {
        let r = run(&format!("{s}{tail}"), &bytes).unwrap();
        assert_eq!(r.root.children[0].children[1].range, 2..6);
        assert!(r.root.children[0].page.is_none());
    }
    assert!(
        run(&format!("{s} <optimize=true>;"), &bytes)
            .unwrap_err()
            .message
            .contains("variable")
    );
    assert!(run("uint invalid[0xffffffffffffffff] <optimize=true>;", &bytes).is_err());
    assert!(run("ushort invalid[4] <optimize=true>;", &bytes).is_err());
}

#[test]
fn nested_pages_and_overrides_survive_replay() {
    let r = run("typedef struct { ubyte n; ubyte body[3] <optimize=true>; } S <size=4>; S rows[2] <edit=none>;", &[1,2,3,4,5,6,7,8]).unwrap();
    let a = r.load_page("rows", 1, 1, &mut |_, _| true).unwrap();
    let b = a.load_page("rows[1].body", 1, 2, &mut |_, _| true).unwrap();
    let body = &b.root.children[0].children[0].children[1];
    assert_eq!(body.children[0].integer, Some(7));
    assert!(
        body.children
            .iter()
            .all(|f| f.read_only && f.kind.is_none())
    );
    let c = b.load_page("rows", 0, 1, &mut |_, _| true).unwrap();
    assert_eq!(c.root.children[0].children[0].path, "rows[0]");
    assert!(c.load_page("rows[1].body", 0, 1, &mut |_, _| true).is_err());
}

#[test]
fn loading_a_page_does_not_change_outer_variables() {
    let report = run(
        "local int n = 1; typedef struct { n = 2; ubyte x; } S <size=1>; S s; ubyte tail[n];",
        &[3, 4, 5],
    )
    .unwrap();
    assert_eq!(report.root.children[1].range, 1..2);
    assert!(
        report
            .load_page("s", 0, 1, &mut |_, _| true)
            .unwrap_err()
            .message
            .contains("extérieure")
    );
    assert_eq!(report.variables.locals[0].value, 1);
}
