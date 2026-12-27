use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes((1..=64).collect()),
        Request::new(Language::Pattern, 0..64),
        &mut |_, _| true,
    )
}

#[test]
fn scoped_types_calls_and_constants_use_the_nearest_namespace() {
    let report = run(r#"
        namespace Base {
            using Mot = u16;
            struct Station { Mot id; };
            enum Mode : u8 { ete = 3, hiver };
            fn calcul(u16 n) { return n + Mode::hiver; };
            namespace Sous {
                struct Entete { Station debut; u8 suite; };
                fn taille() { return calcul(sizeof(Entete)); }
            }
        }
        namespace Autre { struct Station { u8 id; }; }
        using Courte = Autre::Station;
        Base::Sous::Entete a @ 0;
        Courte b @ $;
        builtin::std::print("{} {} {} {} {}", a.debut.id, b.id, sizeof(a), sizeof(Courte), Base::Sous::taille());
    "#).unwrap();
    assert_eq!(report.variables.output.text, "513 4 3 1 7\n");
    assert_eq!(report.root.children[0].range, 0..3);
    assert_eq!(report.root.children[1].range, 3..4);
}

#[test]
fn qualified_names_and_reopened_blocks_are_visible_but_do_not_leak() {
    let report = run(r#"
        namespace A::B { const u8 count = 3; }
        namespace A::B { struct L { u8 a[count]; }; }
        A::B::L series @ 0;
        builtin::std::print("{}", A::B::count);
    "#)
    .unwrap();
    assert_eq!(report.variables.output.text, "3\n");
    assert_eq!(report.root.children[0].range, 0..3);
    assert!(run("namespace A { using T = u16; } T wrong @ 0;").is_err());
    assert!(run("namespace A { using T = u16; ").is_err());
    assert!(run("namespace A { using T = u16; using T = u8; }").is_err());
}

#[test]
fn template_types_and_constant_expressions_are_lexically_bound() {
    let report = run(r#"
        namespace Base {
            using Mot = u16;
            struct Serie<T, auto Count> { T data[Count]; };
            using Paire<T> = Serie<T, 2>;
            struct Bloc<T, auto N> { Serie<T, N+1> suite; Mot crc; };
        }
        using Mot = u8;
        Base::Bloc<Mot, 2> a @ 0;
        Base::Paire<Base::Paire<u8>> b @ $;
        Base::Serie<u16, 2> c @ $;
        builtin::std::print("{} {} {} {} {}", a.suite.data[1], a.crc, b.data[1].data[0], sizeof(c), sizeof(Base::Paire<u8>));
    "#).unwrap();
    assert_eq!(report.variables.output.text, "2 1284 8 4 2\n");
    assert_eq!(report.root.children[0].range, 0..5);
    assert_eq!(report.root.children[1].range, 5..9);
    assert_eq!(report.root.children[2].range, 9..13);
}

#[test]
fn template_errors_and_excessive_instantiations_are_bounded() {
    for s in [
        "using Bad<T,T> = T; u8 x @ 0;",
        "struct S<auto N> { u8 data[N]; }; S<u16> d @ 0;",
        "struct S<T> { T item; }; S<u16,u8> d @ 0;",
        "struct S<T> { T item; }; S<5> d @ 0;",
        "struct S<T> { T item; }; S d @ 0;",
        "using Q<auto N> = Q<N+1>; Q<0> d @ 0;",
        "using R<T> = R<T>; R<u8> d @ 0;",
        "using A<T> = T; using A = u16; u8 d @ 0;",
    ] {
        assert!(run(s).is_err(), "{s}");
    }
}

#[test]
fn imported_types_have_local_aliases_and_report_the_original_line() {
    use language::include::{self, Sources};
    let mut files = Sources::new();
    files.insert(
        "station/mesure.pat".into(),
        "import types;\nstruct M { Mot valeur; };\n".into(),
    );
    files.insert(
        "station/types.pat".into(),
        "#pragma once\nusing Mot = u16;\n".into(),
    );
    let code = "// début\nimport station.mesure as A;\nimport station.mesure as A;\nimport \"station/mesure.pat\" as B;\nA::M a @ 0; B::M b @ $;";
    let expanded = include::prepare(code, &files, Language::Pattern).unwrap();
    let result = run(&expanded.code).unwrap();
    assert_eq!(result.root.children[1].range, 2..4);
    assert_eq!(expanded.root_line(result.root.children[0].line.unwrap()), 5);
    files.insert("station/types.pat".into(), "\nusing Mot = ;".into());
    let expanded = include::prepare(code, &files, Language::Pattern).unwrap();
    let e = expanded.diagnostic(run(&expanded.code).unwrap_err());
    assert_eq!(e.line, 2);
    assert_eq!(e.included, Some(("station/types.pat".into(), 2)));
}

#[test]
fn imports_only_use_approved_relative_files() {
    use language::include::{self, Issue, Sources};
    let mut files = Sources::new();
    for s in [
        "import \"../secret.pat\";",
        "import \"/outside.pat\";",
        "import t as x::;",
        "import ..a;",
        "import t; a();",
    ] {
        assert!(
            matches!(
                include::prepare(s, &files, Language::Pattern),
                Err(Issue::Invalid(_))
            ),
            "{s}"
        );
    }
    let missing = include::prepare(
        "/* import hidden; */\nimport libs.foo;",
        &files,
        Language::Pattern,
    )
    .unwrap_err();
    assert!(
        matches!(missing,Issue::Include(m) if m.file == std::path::Path::new("libs/foo.pat") && m.root_line == 2)
    );
    files.insert("a.pat".into(), "import b;".into());
    files.insert("b.pat".into(), "import a;".into());
    assert!(matches!(
        include::prepare("import a;", &files, Language::Pattern),
        Err(Issue::Invalid(_))
    ));
}

#[test]
fn sizeof_pointer_members_only_counts_the_address_slot() {
    let report = run(r#"
        struct Table { u16 *values[7] : u8; u8 tag; };
        Table table @ 0;
        builtin::std::print("{} {} {}", sizeof(Table), sizeof(table), sizeof(table.values));
    "#)
    .unwrap();
    assert_eq!(report.variables.output.text, "2 2 14\n");
}

#[test]
fn module_default_namespace_is_replaced_by_an_explicit_alias() {
    use language::include::{self, Sources};
    let mut files = Sources::new();
    files.insert(
        "station.pat".into(),
        "namespace auto Default { using Word = u16; }".into(),
    );
    let code = "import station;\nimport station as Our;\nDefault::Word a @ 0; Our::Word b @ $;";
    let expanded = include::prepare(code, &files, Language::Pattern).unwrap();
    assert_eq!(
        run(&expanded.code).unwrap().root.children[1].integer,
        Some(1027)
    );
}
