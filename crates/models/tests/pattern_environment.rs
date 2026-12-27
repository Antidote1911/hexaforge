use hexaforge_core::Snapshot;
use hexaforge_models::language::{self, EnvValue::*, Environment, Language, Request};

const EXAMPLE: &str = include_str!("../../../examples/models/environnement.hexpat");

fn run(code: &str, values: Environment) -> Result<hexaforge_models::Report, language::Error> {
    let mut request = Request::new(Language::Pattern, 0..4);
    request.environment = values.into();
    language::evaluate(
        code,
        &Snapshot::bytes(vec![0x31, 0x32, 0x33, 0x34]),
        request,
        &mut |_, _| true,
    )
}

#[test]
fn the_guide_example_keeps_output_before_an_error() {
    let mut vars = Environment::from([
        ("lot".into(), Text("A".into())),
        ("nombre".into(), Integer(3)),
    ]);
    let report = run(EXAMPLE, vars.clone()).unwrap();
    assert_eq!(report.root.children[0].range, 0..3);
    assert_eq!(report.variables.output.text, "Lot A · 3 mesures\n");
    vars.insert("nombre".into(), Integer(20));
    let err = run(EXAMPLE, vars).unwrap_err();
    assert_eq!(err.line, 5);
    assert_eq!(err.message, "Limite de 16 mesures dépassée");
    assert_eq!(err.output.unwrap().text, "Lot A · 20 mesures\n");
}

#[test]
fn typed_inputs_and_missing_values_are_independent_of_the_process() {
    let vars = Environment::from([("ok".into(), Boolean(true)), ("gain".into(), Float(1.25))]);
    let report = run(r#"
        if (builtin::std::env("ok")) {
            builtin::std::print("{{{:X}}} {} {}", 42, builtin::std::env("gain"), builtin::std::env("ok"));
        }
        builtin::std::warning(builtin::std::format("lot {}", 9));
        builtin::std::print("<{}>", builtin::std::env("HOME"));
    "#,vars).unwrap();
    let output = report.variables.output;
    assert_eq!(output.text, "{2A} 1.25 true\n<>\n");
    assert_eq!(output.warnings.len(), 2);
    assert_eq!(output.warnings[0], "lot 9");
    assert!(output.warnings[1].contains("HOME"));
}

#[test]
fn invalid_inputs_and_formats_are_rejected_without_truncating_sizes() {
    let code = r#"u8 header[builtin::std::env("n")] @ 0;"#;
    for v in [
        Float(1.5),
        Float(f64::INFINITY),
        Text("123".into()),
        Text("x".repeat(1025)),
    ] {
        assert!(run(code, Environment::from([("n".into(), v)])).is_err());
    }
    for format in ["{", "}", "{}", "{:99999999}"] {
        assert!(
            run(
                &format!("builtin::std::print(\"{format}\");"),
                Environment::new()
            )
            .is_err()
        );
    }
    assert!(
        run(
            code,
            (0..65).map(|i| (format!("n{i}"), Integer(i))).collect()
        )
        .is_err()
    );
}

fn with_inputs(
    code: &str,
    inputs: Environment,
) -> Result<hexaforge_models::Report, language::Error> {
    let mut request = Request::new(Language::Pattern, 0..32);
    request.environment = Environment::from([("nombre".into(), Integer(12))]).into();
    request.inputs = inputs.into();
    language::evaluate(code, &Snapshot::bytes(vec![0; 32]), request, &mut |_, _| {
        true
    })
}

#[test]
fn the_graph_only_receives_outputs_and_the_input_overrides_its_default() {
    let code = include_str!("../../../examples/models/parametres.hexpat");
    for (inputs, bytes) in [
        (Environment::new(), 16u64),
        (Environment::from([("nombre".into(), Integer(7))]), 14),
    ] {
        let r = with_inputs(code, inputs).unwrap();
        assert_eq!(r.root.children[0].range, 0..bytes);
        assert_eq!(
            r.variables.output_bytes("longueur").unwrap(),
            bytes.to_le_bytes()
        );
        assert_eq!(r.variables.output_bytes("nombre"), None);
        assert_eq!(r.variables.output_bytes("mesures"), None);
        assert_eq!(r.variables.locals[0].binding, language::Binding::Input);
    }
}

#[test]
fn output_only_models_keep_signed_values_aliases_and_shadowing_separate() {
    let code = r#"using Octet = char;
        bool ok in; bool valid out; valid = ok;
        Octet marker out; marker = 258;
        s16 total out; total = -5; if (ok) { u8 total = 22; }
        u32 nombre in = 1 / 0;
        u32 private = nombre;
    "#;
    let r = with_inputs(
        code,
        Environment::from([("ok".into(), Boolean(true)), ("nombre".into(), Integer(3))]),
    )
    .unwrap();
    assert!(r.root.children.is_empty());
    assert_eq!(
        r.variables.output_bytes("total").unwrap(),
        (-5i64).to_le_bytes()
    );
    assert_eq!(r.variables.output_bytes("marker").unwrap(), [2]);
    assert_eq!(r.variables.output_bytes("valid").unwrap(), [1]);
    assert_eq!(r.variables.output_bytes("private"), None);
}

#[test]
fn invalid_parameters_fail_locally_and_never_change_field_placement() {
    for code in [
        "u8 n out = 2;",
        "u8 n in; u8 n out;",
        "u8 n out; u8 n @ 0;",
        "if (1) { u8 n out; } u8 c @ 0;",
        "struct T { u8 n in; }; T t @ 0;",
        "auto n out;",
        "double n out;",
    ] {
        assert!(with_inputs(code, Environment::new()).is_err(), "{code}");
    }
    let code = "u8 n in; u8 p out; p = n;";
    assert_eq!(
        with_inputs(code, Environment::new())
            .unwrap()
            .variables
            .output_bytes("p")
            .unwrap(),
        [0; 8]
    );
    let e = with_inputs(code, Environment::from([("n".into(), Text("3".into()))])).unwrap_err();
    assert!(e.message.contains("« n »"));
    assert!(
        language::evaluate(
            "u8 n out;",
            &Snapshot::bytes(vec![0]),
            Request::new(Language::Template, 0..1),
            &mut |_, _| true
        )
        .is_err()
    );
}
