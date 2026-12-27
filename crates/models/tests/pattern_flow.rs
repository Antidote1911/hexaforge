use hexaforge_core::Snapshot;
use hexaforge_models::{
    Report,
    language::{self, Language, Request},
};

fn run(code: &str, data: &[u8]) -> Result<Report, language::Error> {
    language::evaluate(
        code,
        &Snapshot::bytes(data.to_vec()),
        Request::new(Language::Pattern, 0..data.len() as u64),
        &mut |_, _| true,
    )
}

#[test]
fn match_uses_all_columns_and_inclusive_bounds_in_a_structure() {
    let code = include_str!("../../../examples/models/choix.hexpat");
    for (tag, version, name, size) in [
        (1, 0, "compteur", 2),
        (2, 1, "compteur", 4),
        (1, 3, "compteur", 4),
        (3, 0, "indicateur", 1),
        (5, 9, "indicateur", 1),
        (2, 4, "reserve", 1),
    ] {
        let r = run(code, &[tag, version, 1, 2, 3, 4]).unwrap();
        let children = &r.root.children[0].children;
        assert_eq!(children.len(), 3);
        assert_eq!(children[2].name, name);
        assert_eq!(children[2].range, 2..2 + size);
    }
}

#[test]
fn a_match_evaluates_the_subject_once_and_propagates_control_flow() {
    let code = r#"
    u32 count out;
    fn next() {count += 1; return count;};
    fn select(auto k){
        match(k){
            (_): return 42;
            (0): return 100;
            ((0 | 1) | 2): {return 200;}
            (3 ... 5): return 300;
        }
    };
    u32 total out;
    match(next()){
        (0): total = 90;
        (1): total = select(2) + select(3) + select(6);
    }
    match(18){(4):total=0;}
    "#;
    let r = run(code, &[0]).unwrap();
    assert_eq!(
        r.variables.output_bytes("count").unwrap(),
        1u64.to_le_bytes()
    );
    assert_eq!(
        r.variables.output_bytes("total").unwrap(),
        542u64.to_le_bytes()
    );
}

#[test]
fn ambiguous_matches_report_both_lines_and_bad_shapes_are_rejected() {
    let err = run(
        "u8 a @ 0; match(a) {\n(1 ... 5): u8 x @ 1;\n(3 ... 7): u8 y @ 1;\n}",
        &[4, 0],
    )
    .unwrap_err();
    assert_eq!(err.line, 3);
    assert!(err.message.contains("2 et 3"), "{err}");
    for code in [
        "match(1,2) { (_): u8 a @ 0; }",
        "match(1) { (_,1): u8 a @ 0; }",
        "match(1) { (_): u8 a @ 0; (_): u8 b @ 0; }",
        "match(1) { (1 | ): u8 a @ 0; }",
    ] {
        assert!(run(code, &[0]).is_err(), "{code}");
    }
}

#[test]
fn an_optional_read_restores_position_field_names_and_partial_values() {
    let code = include_str!("../../../examples/models/lecture-optionnelle.hexpat");
    let r = run(code, &[1, 2, 3]).unwrap();
    let m = &r.root.children[0];
    assert_eq!(m.children.len(), 2);
    assert_eq!(m.children[1].range, 1..3);
    assert_eq!(m.children[1].integer, Some(0x302));
    assert_eq!(m.range, 0..3);
    let r = run(code, &[1, 2, 3, 4, 5]).unwrap();
    let m = &r.root.children[0];
    assert_eq!(m.children.len(), 3);
    assert_eq!(m.children[2].integer, Some(0x504));
    let err = run(code, &[1]).unwrap_err();
    assert_eq!(err.line, 8);
}

#[test]
fn nested_handlers_restore_call_context_outputs_locals_and_sections() {
    let code = r#"
    u32 count out; count=7;
    fn fail(auto n){ count=42; return 3 / n; };
    fn recover(auto n) {
        try {
            try {
                auto id=builtin::std::mem::create_section("discard");
                builtin::std::mem::set_section_size(id, 3);
                u8 hidden=3;
                fail(n);
            } catch {
                builtin::std::print("reprise {}",count);
                builtin::std::error("passer au bloc extérieur");
            }
        } catch { return count+n; }
        return 12;
    };
    u32 value out;
    value=recover(0);
    try { u8 invisible @ 90; }
    u8 visible @ 0;
    "#;
    let r = run(code, &[8]).unwrap();
    assert_eq!(
        r.variables.output_bytes("value").unwrap(),
        7u64.to_le_bytes()
    );
    assert_eq!(r.variables.output.text, "reprise 7\n");
    assert_eq!(r.root.children.len(), 1);
    assert!(r.variables.sections.computed.is_empty());
    assert!(
        r.variables
            .locals
            .iter()
            .all(|l| !l.path.contains("hidden"))
    );
}

#[test]
fn handlers_never_hide_malformed_models_cancellation_or_budget_exhaustion() {
    for s in [
        "try { foo(); } catch {u8 v @ 0;}",
        "try { u8 a @ 0 } catch {u8 v @ 0;}",
    ] {
        assert!(run(s, &[0]).is_err());
    }
    let code = "try { u8 a @ 0; u8 b @ 1; } catch { builtin::std::print(\"fallback\"); }";
    let mut request = Request::new(Language::Pattern, 0..2);
    request.limits.fields = 1;
    let data = Snapshot::bytes(vec![0, 1]);
    let e = language::evaluate(code, &data, request, &mut |_, _| true).unwrap_err();
    assert!(e.message.contains("champs"), "{e}");
    let mut calls = 0;
    let success = language::evaluate(
        code,
        &data,
        Request::new(Language::Pattern, 0..2),
        &mut |_, _| {
            calls += 1;
            true
        },
    )
    .unwrap();
    assert_eq!(success.root.children.len(), 2);
    for stop in 1..=calls {
        let mut i = 0;
        let err = language::evaluate(
            code,
            &data,
            Request::new(Language::Pattern, 0..2),
            &mut |_, _| {
                i += 1;
                i != stop
            },
        )
        .unwrap_err();
        assert!(err.message.contains("interrompue"), "{err}");
    }
}

#[test]
fn a_pack_can_forward_a_template_and_mixed_values_or_be_empty() {
    let report = run(
        include_str!("../../../examples/models/arguments.hexpat"),
        &[0xBC],
    )
    .unwrap();
    assert_eq!(
        report.variables.output.text,
        "Lecture de l’en-tête · code 0xBC\nFin de lecture\n"
    );
    let r = run(
        r#"
        fn f(auto ... values) {builtin::std::print(values);};
        fn relay(str title, auto ... items){
            f("{}", builtin::std::format(title, items));
        };
        relay("lot {} = {:x}", "S", 42);
    "#,
        &[0],
    )
    .unwrap();
    assert_eq!(r.variables.output.text, "lot S = 2a\n");
}

#[test]
fn pack_expressions_are_evaluated_once_and_bound_in_the_callers_scope() {
    let r = run(
        r#"
        u32 count out;
        fn next(){count += 1; return count;};
        fn combine(u8 a, auto b) {return a * 10 + b;};
        fn twice(auto ... ns) {
            try { builtin::std::error("essai"); } catch {builtin::std::print("{} {}", ns);}
            return combine(ns) + combine(ns);
        };
        u32 total out;
        total = twice(256+next(), next());
    "#,
        &[1],
    )
    .unwrap();
    assert_eq!(
        r.variables.output_bytes("count").unwrap(),
        2u64.to_le_bytes()
    );
    assert_eq!(
        r.variables.output_bytes("total").unwrap(),
        24u64.to_le_bytes()
    );
    assert_eq!(r.variables.output.text, "257 2\n");
}

#[test]
fn bad_packs_cannot_bypass_arity_types_or_shadowing() {
    for s in [
        "fn f(u8 ... args){}; f();",
        "fn f(auto ... args, auto more){}; f(1);",
        "fn f(auto a, auto ... args){}; f();",
        "fn f(auto a){}; fn g(auto ... args){f(args);}; g(1,2);",
        r#"fn f(u8 a){}; f("un");"#,
        r#"u8 args @ 0; fn f(auto ... args){return args+1;}; f(2);"#,
        r#"u8 a @ 0; fn f(auto a){return a+1;}; f("texte");"#,
        "fn f(auto ... args){builtin::std::print(args,args);}; f(1,2,3,4,5,6,7,8,9);",
    ] {
        assert!(run(s, &[0]).is_err(), "{s}");
    }
}

#[test]
fn formatting_can_be_a_statement_but_never_an_implicit_numeric_position() {
    let code = r#"
        fn forward(auto fmt, auto ... args) {builtin::std::format(fmt, args);};
        fn warn(auto ... args){builtin::std::warning(args);};
        forward("{} {}", "ok", 1);
        warn("fin");
        u8 v @ 0;
    "#;
    let r = run(code, &[0]).unwrap();
    assert_eq!(r.variables.output.warnings, ["fin"]);
    assert!(run(r#"u8 v @ builtin::std::format("{}", 0);"#, &[0]).is_err());
}

#[test]
fn sizeof_pack_counts_arguments_after_forwarding_and_expansion() {
    let code = r#"
        fn count(auto ... args) { return builtin::std::sizeof_pack(args); };
        fn forward(auto ... args) { return count("a", args, "z"); };
        u8 data @ 0;
        builtin::std::print("{} {} {} {}",builtin::std::sizeof_pack(),count(),count(data,true,""),forward(42,0.5));
    "#;
    assert_eq!(run(code, &[5]).unwrap().variables.output.text, "0 0 3 4\n");
    assert!(run("u8 x @ 0; auto n=builtin::std::sizeof_pack(1/0);", &[5]).is_err());
}
