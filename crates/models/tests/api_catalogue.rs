//! Runtime contract for the whole offline index, including deliberate refusals.
use hexaforge_core::Snapshot;
use hexaforge_models::language::{
    self, Language, Request,
    api::{self, FUNCTIONS, Group},
    include, script,
};

#[test]
fn the_five_groups_partition_every_documented_name() {
    let mut total = 0;
    for (group, expected) in [
        (Group::Interface, [108, 4, 63]),
        (Group::Io, [60, 21, 0]),
        (Group::Math, [16, 0, 0]),
        (Group::Strings, [87, 0, 0]),
        (Group::Tools, [21, 4, 8]),
    ] {
        let mut counts = [0; 3];
        for entry in FUNCTIONS.iter().filter(|e| e.group == group) {
            let categories = [
                entry.profile(),
                api::script_profile(entry.name),
                api::restriction(entry.name),
            ];
            assert_eq!(categories.iter().flatten().count(), 1, "{}", entry.name);
            counts[categories.iter().position(Option::is_some).unwrap()] += 1;
            total += 1;
        }
        assert_eq!(counts, expected, "{}", group.label());
    }
    assert_eq!(total, 392);
}

#[test]
fn every_unavailable_call_stops_before_argument_side_effects() {
    let data = Snapshot::bytes(vec![0x42]);
    for e in FUNCTIONS.iter() {
        let reason = api::restriction(e.name);
        if reason.is_none() && api::script_profile(e.name).is_none() {
            continue;
        }
        let input = format!(r#"{}(Printf("effet")); ubyte sentinel;"#, e.name);
        let request = Request::new(Language::Template, 0..1);
        let failure =
            language::evaluate(&input, &data, request.clone(), &mut |_, _| true).unwrap_err();
        let check = |error: language::Error, expected: &str| {
            assert_eq!(error.line, 1, "{}", e.name);
            assert!(
                error.message.contains(e.name) && error.message.contains(expected),
                "{error}"
            );
            assert!(error.output.is_none_or(|o| o.text.is_empty()), "{}", e.name);
        };
        check(failure, reason.unwrap_or("réservée aux scripts"));
        if let Some(reason) = reason {
            let code = include::prepare_script(&input, &include::Sources::new()).unwrap();
            let output = script::run(
                script::Input {
                    filename: "catalogue.1sc",
                    script: &code,
                    template: None,
                    run_before: false,
                },
                &data,
                request,
                &mut |_, _| true,
            );
            check(output.err().expect(e.name), reason);
        }
    }
}

#[test]
fn a_reference_only_name_does_not_mask_a_user_function() {
    language::evaluate(
        "int Beautify(int n) { return n+1; } Assert(Beautify(1)==2); ubyte sentinel;",
        &Snapshot::bytes(vec![0x42]),
        Request::new(Language::Template, 0..1),
        &mut |_, _| true,
    )
    .unwrap();
}

fn run_example(src: &str, script_mode: bool) -> Result<(), language::Error> {
    use std::sync::Arc;
    let mut bytes = [0u8; 24];
    bytes[..8].copy_from_slice(b"ab\n\0A\0\0\0");
    bytes[16] = 0x90;
    let snapshot = Snapshot::bytes(bytes.to_vec());
    let mut req = Request::new(Language::Template, 0..24);
    let editor = Arc::make_mut(&mut req.editor);
    editor.read_only = false;
    editor.resizable = true;
    editor.propose_output = true;
    editor.template = "index.bt".into();
    editor.arguments = vec!["demo".into()];
    editor.document = "data.bin".into();
    editor.file_count = 2;
    Arc::make_mut(&mut req.resources).listing = Some(
        [
            ("data.bin".into(), language::EntryKind::File),
            ("old.tmp".into(), language::EntryKind::File),
        ]
        .into(),
    );
    if script_mode {
        let files = include::Sources::new();
        let code = include::prepare_script(src, &files).unwrap();
        let template = include::prepare("ubyte tag;", &files, Language::Template).unwrap();
        let result = script::run(
            script::Input {
                filename: "index.1sc",
                script: &code,
                template: Some(&template),
                run_before: false,
            },
            &snapshot,
            req,
            &mut |_, _| true,
        )?;
        assert_eq!(result.code, 7);
        assert_eq!(result.template_runs, 1);
        assert!(!result.changes.is_empty());
    } else {
        language::evaluate(src, &snapshot, req, &mut |_, _| true)?;
    }
    assert_eq!(snapshot.slice(0..24).unwrap(), bytes);
    Ok(())
}

#[test]
fn every_available_name_is_exercised_by_an_executable_example() {
    use std::collections::BTreeSet;
    let mut covered = BTreeSet::new();
    let calls = regex::Regex::new(r"\b([A-Za-z]\w*)\s*\(").unwrap();
    for (name, src, script) in [
        ("interface", include_str!("010/interface.bt"), false),
        ("io", include_str!("010/io.bt"), false),
        ("math", include_str!("010/math.bt"), false),
        ("strings", include_str!("010/strings.bt"), false),
        ("tools", include_str!("010/tools.bt"), false),
        ("script", include_str!("010/script.1sc"), true),
    ] {
        run_example(src, script).unwrap_or_else(|e| panic!("{name} · {e}"));
        for c in calls.captures_iter(src) {
            let function = c.get(1).unwrap().as_str();
            let entry = api::find(function).unwrap_or_else(|| panic!("{name} · {function}"));
            assert!(
                entry.profile().is_some() || script && api::script_profile(function).is_some(),
                "{function}"
            );
            if covered.insert(entry.name) {
                // A spelling in a comment, a string or a short-circuited branch
                // would leave the example successful. Check that the first call
                // is actually reached, on its own source line.
                let at = c.get(1).unwrap().range();
                let line = src[..at.start].bytes().filter(|&b| b == b'\n').count() + 1;
                let mut probe = src.to_owned();
                probe.replace_range(at, "MissingCatalogueFunction");
                let failure = run_example(&probe, script).expect_err(function);
                assert_eq!(failure.line, line, "{name} · {function} · {failure}");
            }
        }
    }
    let missing: Vec<_> = FUNCTIONS
        .iter()
        .filter(|e| api::restriction(e.name).is_none() && !covered.contains(e.name))
        .map(|e| e.name)
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}
