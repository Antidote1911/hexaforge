use hexaforge_core::Snapshot;
use hexaforge_models::language::{
    self, Language, Request, include,
    native::{Binding, Consent},
};

#[derive(Default)]
struct Gate {
    calls: Vec<Binding>,
    yes: bool,
}

impl Consent for Gate {
    fn allow(&mut self, f: Binding, cancelled: &mut dyn FnMut() -> bool) -> bool {
        assert!(!cancelled());
        self.calls.push(f);
        self.yes
    }
}

fn run(code: &str, gate: Option<&mut Gate>) -> Result<String, language::Error> {
    let source = include::prepare(code, &include::Sources::new(), Language::Template).unwrap();
    let data = Snapshot::bytes(vec![0; 5]);
    let req = Request::new(Language::Template, 0..5);
    language::evaluate_interactive(
        &source,
        &data,
        req,
        &mut |_, _| true,
        None,
        gate.map(|g| g as &mut dyn Consent),
    )
    .map(|report| report.variables.output.text)
}

const CODE: &str = include_str!("../../../examples/models/bibliotheque.bt");

#[test]
#[cfg(target_pointer_width = "64")]
fn fixed_bindings_are_unavailable_without_a_host_and_checked_before_each_call() {
    assert!(run(CODE, None).unwrap_err().message.contains("manuelle"));
    let mut gate = Gate::default();
    assert!(
        run(CODE, Some(&mut gate))
            .unwrap_err()
            .message
            .contains("refusé")
    );
    assert_eq!(gate.calls, [Binding::ZstdVersion]);
    gate.calls.clear();
    gate.yes = true;
    assert_eq!(
        run(CODE, Some(&mut gate)).unwrap(),
        format!(
            "Zstandard {} · 5 octets · borne {} octets\n",
            zstd::zstd_safe::version_number(),
            zstd::compress_bound(5)
        )
    );
    assert_eq!(gate.calls, [Binding::ZstdVersion, Binding::ZstdBound]);
}

#[test]
fn no_library_lookup_or_dialog_for_an_unused_mismatched_or_unrecognized_prototype() {
    let mut gate = Gate {
        yes: true,
        ..Default::default()
    };
    let code = "#link \"zstd\"\nuint ZSTD_versionNumber(void);\n#endlink\nubyte champ;\n";
    run(code, Some(&mut gate)).unwrap();
    run(
        &format!("{code}Assert(function_exists(ZSTD_versionNumber));"),
        Some(&mut gate),
    )
    .unwrap();
    run(
        &format!("{code}Assert(!function_exists(ZSTD_versionNumber));"),
        None,
    )
    .unwrap();
    for variant in [
        code.replace("zstd", "./zstd"),
        code.replace("zstd", "autre"),
        code.replace("uint ", "int "),
        code.replace("(void)", "(int n)"),
        code.replace("ZSTD_versionNumber", "ZSTD_inconnue"),
    ] {
        let name = if variant.contains("inconnue") {
            "ZSTD_inconnue"
        } else {
            "ZSTD_versionNumber"
        };
        let e = run(&format!("{variant}{name}();"), Some(&mut gate)).unwrap_err();
        assert!(e.message.contains("indisponible"), "{e}");
    }
    assert!(run(&format!("{code}ZSTD_versionNumber(0);"), Some(&mut gate)).is_err());
    assert!(gate.calls.is_empty());
}

#[test]
#[cfg(target_pointer_width = "64")]
fn invalid_sizes_and_reference_parameters_cannot_reach_the_native_binding() {
    let mut gate = Gate {
        yes: true,
        ..Default::default()
    };
    let code = "#link \"zstd\"\nuint64 ZSTD_compressBound(uint64 n);\n#endlink\nubyte n;\nZSTD_compressBound(-1);";
    assert!(
        run(code, Some(&mut gate))
            .unwrap_err()
            .message
            .contains("hors limites")
    );
    gate.calls.clear();
    for param in ["&n", "n[]", "n = 0", "n[3]"] {
        let e = run(
            &code.replace("uint64 n", &format!("uint64 {param}")),
            Some(&mut gate),
        )
        .unwrap_err();
        assert!(e.message.contains("indisponible"), "{e}");
    }
    assert!(gate.calls.is_empty());
}
