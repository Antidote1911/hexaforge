use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{
        self, Language, Request,
        include::{self, Issue, Sources},
    },
};

fn run(code: &str) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(vec![2, 16, 32, 127]),
        Request::new(Language::Template, 0..4),
        &mut |_, _| true,
    )
}
fn prepare(code: &str, files: &Sources) -> Result<include::Expanded, Issue> {
    include::prepare(code, files, Language::Template)
}

#[test]
fn conditional_example_skips_an_unavailable_header_and_keeps_locations() {
    let report = run(include_str!("../../../examples/models/conditions.bt")).unwrap();
    let f = &report.root.children;
    assert_eq!(f.len(), 3);
    assert_eq!(f[1].range, 1..3);
    assert_eq!(f[2].integer, Some(127));
    assert_eq!(f[2].line, Some(15));
    assert_eq!(
        report.variables.warnings,
        ["Ligne 12 · Le format court est activé pour cet exemple."]
    );
}

#[test]
fn constants_are_whole_words_outside_comments_and_literals() {
    let code = r#"
#define X 1
#define COUNT (X+1)
#define EMPTY
/* π
#error "not active"
*/
#ifdef EMPTY
local string label = "X /* COUNT */";
local char task='X';
ubyte X1[COUNT];
#endif
#undef EMPTY
#ifndef EMPTY
  #ifdef MISSING
    #include <no>
  #else
    ubyte after;
  #endif
#endif
"#;
    let r = run(code).unwrap();
    assert_eq!(
        r.variables.locals[0].text.as_deref(),
        Some("\"X /* COUNT */\"")
    );
    assert_eq!(r.variables.locals[1].value, 88);
    assert_eq!(r.root.children[0].path, "X1");
    assert_eq!(r.root.children[0].range, 0..2);
    assert_eq!(r.root.children[1].range, 2..3);
}

#[test]
fn nested_header_guards_share_definitions_and_map_warnings_and_errors() {
    let root = "#define DIR \"dir/a.bt\"\n#include DIR\n#include DIR\nWord count;\n";
    let mut files = Sources::new();
    let Issue::Include(first) = prepare(root, &files).unwrap_err() else {
        panic!()
    };
    assert_eq!(first.root_line, 2);
    files.insert(
        first.file,
        "#ifndef A\n#define A\n#include <b.bt>\n#endif\n".into(),
    );
    let Issue::Include(second) = prepare(root, &files).unwrap_err() else {
        panic!()
    };
    assert_eq!(second.file, std::path::Path::new("dir/b.bt"));
    assert_eq!(second.line, 3);
    files.insert(
        second.file,
        "#include <a.bt>\n#define Word ushort\n#warning \"in header\"\n".into(),
    );
    let source = prepare(root, &files).unwrap();
    assert_eq!(
        source.warnings,
        ["dir/b.bt · Ligne 3 · in header".replace('/', std::path::MAIN_SEPARATOR_STR)]
    );
    let report = language::evaluate_prepared(
        &source,
        &Snapshot::bytes(vec![1, 2]),
        Request::new(Language::Template, 0..2),
        &mut |_, _| true,
        None,
    )
    .unwrap();
    let f = &report.root.children[0];
    assert_eq!(f.integer, Some(513));
    assert_eq!(
        report.variables.sources.location(f.line.unwrap()),
        (None, 4)
    );
    files.insert("dir/b.bt".into(), "// info\n#error \"bad data\"".into());
    let Issue::Invalid(err) = prepare(root, &files).unwrap_err() else {
        panic!()
    };
    assert_eq!(err.line, 2);
    assert_eq!(err.included, Some(("dir/b.bt".into(), 2)));
    assert!(err.message.contains("bad data"));
}

#[test]
fn explicit_environment_distinguishes_scripts_templates_and_patterns() {
    let code = "#ifdef _010_SCRIPT\nscript\n#else\ntemplate\n#endif";
    let empty = Sources::new();
    assert_eq!(
        include::prepare_script(code, &empty).unwrap().code.trim(),
        "script"
    );
    assert_eq!(prepare(code, &empty).unwrap().code.trim(), "template");
    assert_eq!(
        include::prepare(code, &empty, Language::Pattern)
            .unwrap()
            .code,
        code
    );
    for (flag, present) in [
        ("_010EDITOR", true),
        ("_010_WIN", cfg!(windows)),
        ("_010_LINUX", cfg!(target_os = "linux")),
        ("_010_MAC", cfg!(target_os = "macos")),
        ("_010_64BIT", cfg!(target_pointer_width = "64")),
    ] {
        let src = format!("#ifdef {flag}\ntrue\n#else\nfalse\n#endif");
        assert_eq!(
            prepare(&src, &empty).unwrap().code.trim(),
            present.to_string()
        );
    }
}

#[test]
fn native_declarations_are_inert_and_calls_have_explicit_diagnostics() {
    let block = "#link \"missing-library\"\nint readValue(int n, int &status);\nvoid reset(void);\n#endlink\n";
    let r = run(&format!(
        "{block}ubyte v; local int available=function_exists(reset);"
    ))
    .unwrap();
    assert_eq!(r.variables.externals.len(), 2);
    let meta = &r.variables.externals["readValue"];
    assert_eq!(meta.line, 2);
    assert_eq!(meta.result, "int");
    assert_eq!(meta.parameters, ["int n", "int &status"]);
    assert_eq!(&*meta.library, "missing-library");
    assert_eq!(r.variables.locals[0].value, 0);
    let e = run(&format!("{block}ubyte v;\nreset();")).unwrap_err();
    assert_eq!(e.line, 6);
    assert!(e.message.contains("aucune bibliothèque"));
    for code in [
        "#link \"none\"\nint bad(){}\n#endlink\nubyte v;",
        "#link \"none\"\nint bad();",
        "#endlink\nubyte v;",
        "#link \"\"\n#endlink\nubyte v;",
    ] {
        assert!(run(code).is_err(), "{code}");
    }
}

#[test]
fn malformed_branches_cycles_and_oversized_substitutions_are_bounded() {
    for code in [
        "#else",
        "#endif",
        "#ifdef X\nubyte a;",
        "#ifdef X\n#else\n#else\n#endif",
        "#define A B\n#define B A\nA v;",
        "#define f(x) x\nubyte v;",
        "#warning unquoted\nubyte a;",
        "#define BAD value\\",
        "#define 7word 2",
        "#if 0\n#endif",
        "#include \"../bad.bt\"",
    ] {
        assert!(
            matches!(prepare(code, &Sources::new()), Err(Issue::Invalid(_))),
            "{code}"
        );
    }
    let mut deep = "#define T0 0\n".to_owned();
    for i in 0..24 {
        deep += &format!("#define T{} T{i} T{i}\n", i + 1);
    }
    deep.push_str("T24");
    assert!(prepare(&deep, &Sources::new()).is_err());
    let files = Sources::from([("a.bt".into(), "#include <a.bt>".into())]);
    assert!(matches!(
        prepare("#include <a.bt>", &files),
        Err(Issue::Invalid(_))
    ));
}

#[test]
fn warning_and_line_map_survive_page_loading() {
    let r = run("#define N 4\n#warning \"test\"\nubyte v[N] <optimize=true>;").unwrap();
    let next = r.load_page("v", 1, 2, &mut |_, _| true).unwrap();
    assert_eq!(next.variables.warnings, ["Ligne 2 · test"]);
    assert_eq!(
        next.variables
            .sources
            .location(next.root.children[0].children[1].line.unwrap()),
        (None, 3)
    );
}

#[test]
fn native_inspection_keeps_approved_source_locations_and_never_evaluates_expressions() {
    let code = r#"
        #include "types.bt"
        #link "station"
        char[] etat(void);
        int mesure(Serie s, int gain = 1/0);
        #endlink
        Assert(false);
    "#;
    let header = "struct Serie { int n; };\n#link \"capteur\"\nint comparer(const char a[], int b[8]);\n#endlink\n";
    let files = Sources::from([("types.bt".into(), header.into())]);
    let expanded = prepare(code, &files).unwrap();
    let inv = language::native::inspect(&expanded, false).unwrap();
    assert!(!inv.execution);
    assert_eq!(inv.functions.len(), 3);
    let first = &inv.functions[0];
    assert_eq!(
        first.source.as_deref(),
        Some(std::path::Path::new("types.bt"))
    );
    assert_eq!(first.line, 3);
    assert_eq!(first.parameters, ["const char a[]", "int b[8]"]);
    let second = &inv.functions[1];
    assert_eq!(second.line, 4);
    assert_eq!(second.result, "char[]");
    assert!(second.notes.iter().any(|s| s.contains("zéro")));
    let last = &inv.functions[2];
    assert_eq!(last.parameters, ["Serie s", "int gain = …"]);
    assert!(last.notes.iter().any(|s| s.contains("hors du profil")));
}

#[test]
fn native_arrays_do_not_change_interpreted_function_syntax() {
    let code = include_str!("../../../examples/models/prototypes.bt");
    let r = run(code).unwrap();
    assert_eq!(r.variables.externals.len(), 4);
    assert_eq!(
        r.variables.externals["position"].parameters,
        ["int coordonnees[3]"]
    );
    assert!(
        run(&format!("{code}\nposition(0);"))
            .unwrap_err()
            .message
            .contains("aucune bibliothèque")
    );
    for signature in [
        "int bad(int &x[]);",
        "int bad(int x[0]);",
        "int bad(int *x);",
        "int bad(int x[], int x);",
        "int bad(int x[4]=0);",
        "char *bad();",
        "int bad(int x[2][3]);",
    ] {
        let source = format!("#link \"fiction\"\n{signature}\n#endlink\nubyte v;");
        assert!(run(&source).is_err(), "{signature}");
    }
    assert!(run("int f(int x[]) {return 1;} ubyte v;").is_err());
}
