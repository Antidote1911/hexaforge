use hexaforge_core::Snapshot;
use hexaforge_models::language::{EditorState, Language, Request, include, script};
use std::sync::Arc;

fn run(
    script: &str,
    template: Option<&str>,
    before: bool,
    readonly: bool,
) -> Result<script::Outcome, String> {
    let source = Snapshot::bytes(vec![0xff, 5, 0, 9, 0, 0xee]);
    let files = include::Sources::new();
    let code = include::prepare_script(script, &files).unwrap();
    let template = template.map(|t| include::prepare(t, &files, Language::Template).unwrap());
    let mut request = Request::new(Language::Template, 1..5);
    request.editor = Arc::new(EditorState {
        template: "/model/pair.bt".into(),
        arguments: vec!["7".into(), "météo".into()],
        read_only: readonly,
        ..Default::default()
    });
    let outcome = script::run(
        script::Input {
            filename: "/scripts/editer.1sc",
            script: &code,
            template: template.as_ref(),
            run_before: before,
        },
        &source,
        request,
        &mut |_, _| true,
    );
    assert_eq!(source.slice(0..6).unwrap(), [0xff, 5, 0, 9, 0, 0xee]);
    outcome.map_err(|e| e.to_string())
}

#[test]
fn script_arguments_are_local_and_top_level_return_stops_execution() {
    let result = run(
        r#"
        int x = Atoi(GetArg(0)), sum = 0;
        for(int i = 0; i < x; i++) sum += i;
        Assert(GetNumArgs()==2 && GetScriptName()=="editer.1sc");
        Assert(GetScriptFileNameW()==L"/scripts/editer.1sc");
        Assert(GetScriptFileName()=="/scripts/editer.1sc" && GetScriptNameW()==L"editer.1sc");
        Printf("%s = %d", GetArg(1),sum);
        return sum;
        WriteUByte(0,255);
    "#,
        None,
        false,
        true,
    )
    .unwrap();
    assert_eq!(result.output.text, "météo = 21");
    assert_eq!(result.code, 21);
    assert!(result.changes.is_empty());
    assert!(result.locals.iter().any(|v| v.path == "x" && v.value == 7));
}

const TEMPLATE: &str = "LittleEndian(); struct Pair { ushort first; ushort second; } p;";
#[test]
fn a_script_can_launch_an_approved_template_and_swap_two_mapped_fields() {
    let result = run(
        r#"
        RunTemplate("pair.bt");
        int temp = p.first;
        p.first = p.second;
        p.second = temp;
        Assert(ReadUShort(0) == 9 && p.second == 5);
        Assert(sizeof(p.first)==2 && startof(p.second)==2);
        return p.first;
    "#,
        Some(TEMPLATE),
        false,
        false,
    )
    .unwrap();
    assert_eq!(result.template_runs, 1);
    assert_eq!(result.code, 9);
    assert_eq!(
        result.snapshot.slice(0..6).unwrap(),
        [0xff, 9, 0, 5, 0, 0xee]
    );
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| c.after.clone())
            .collect::<Vec<_>>(),
        vec![1..5]
    );
    assert!(result.changes.iter().all(|c| c.before == c.after));
}

#[test]
fn changes_are_visible_to_other_reads_and_reruns_on_the_same_snapshot() {
    let out = run(
        r#"
        p.first += 3;
        WriteUByte(1,1);
        Assert(p.first==264);
        RunTemplate("",1);
        Assert(p.first==264);
        BigEndian();
        WriteUShort(2,258);
        return p.second;
    "#,
        Some(TEMPLATE),
        true,
        false,
    )
    .unwrap();
    assert_eq!(out.code, 513);
    assert_eq!(out.template_runs, 2);
    assert_eq!(out.snapshot.slice(0..6).unwrap(), [0xff, 8, 1, 1, 2, 0xee]);
}

#[test]
fn failures_or_unknown_names_never_publish_the_working_copy() {
    for s in [
        "RunTemplate(\"other.bt\");",
        "WriteUByte(4,0);",
        "p.first=300000;",
        "WriteUByte(0,3); Assert(0);",
        "p.unknown=2;",
    ] {
        assert!(run(s, Some(TEMPLATE), true, false).is_err(), "{s}");
    }
    assert!(run("RunTemplate();", None, false, false).is_err());
    assert!(run("p.first = 7;", Some(TEMPLATE), true, true).is_err());
    assert!(run("WriteShort(0,0);", None, false, true).is_err());
    let out = run("WriteByte(0,8); WriteByte(0,5);", None, false, false).unwrap();
    assert!(out.changes.is_empty());
}

#[test]
fn exit_leaves_nested_functions_and_clear_output_applies_at_the_call() {
    let out = run(
        r#"
        void stop() { Exit(7); }
        Printf("early");
        RunTemplate("pair.bt",1);
        stop();
        Printf("late");
    "#,
        Some("Printf(\"middle\"); ushort value;"),
        false,
        false,
    )
    .unwrap();
    assert_eq!(out.code, 7);
    assert_eq!(out.output.text, "middle");
}

#[test]
fn assignments_to_array_elements_evaluate_the_subscript_only_once() {
    let result = run(
        r#"
        int calls = 0;
        int index() { calls += 1; return 1; }
        Assert(function_exists(WriteUInt) && function_exists(RunTemplate));
        values[index()] += values[0];
        Assert(calls == 1);
        return values[1];
    "#,
        Some("ushort values[2];"),
        true,
        false,
    )
    .unwrap();
    assert_eq!(result.code, 14);
    assert_eq!(
        result
            .changes
            .iter()
            .map(|c| c.after.clone())
            .collect::<Vec<_>>(),
        vec![3..5]
    );
    assert!(result.changes.iter().all(|c| c.before == c.after));
    assert_eq!(
        result.snapshot.slice(0..6).unwrap(),
        [0xff, 5, 0, 14, 0, 0xee]
    );
}

#[test]
fn script_decoder_preserves_binary_buffers_and_the_position() {
    let source = r#"
        DisasmSetMode(DISASM_X86_64);
        Assert(DisasmGetMode() == DISASM_X86_64);
        char b[7];
        ReadBytes(b, 0, 4);
        Assert(DisasmOpSizeFromBuffer(b) == 5);
        Assert(DisasmOpSizeFromFile(0) == 0);
        Assert(DisasmOpStringFromFile(0) == "");
        Assert(DisasmOpSizeFromBuffer(b, 7) == 0);
        Assert(DisasmOpStringFromBuffer("\x90") == "nop");
        Assert(DisasmOpStringFromBuffer("\x90\xeb\x02",1,4096) == "jmp 0x1004");
        Assert(FTell() == 0);
        Printf("%s",DisasmOpStringFromBuffer(b));
    "#;
    let result = run(source, None, false, true).unwrap();
    assert!(result.output.text.starts_with("add eax,"));
    assert!(result.changes.is_empty());
    for code in [
        r#"return DisasmOpSizeFromBuffer("x",2);"#,
        r#"return DisasmOpSizeFromBuffer(L"x");"#,
    ] {
        assert!(
            run(
                &format!("DisasmSetMode(DISASM_X86_64);{code}"),
                None,
                false,
                true
            )
            .is_err()
        );
    }
}

#[test]
fn template_instruction_text_is_available_to_scripts_until_the_next_write() {
    let template = Some("DisasmSetMode(DISASM_X86_64); Opcode ops[4];");
    let source = r#"
        WriteUInt(0,0x90909090);
        RunTemplate();
        Assert(DisasmNumOps(ops)==4);
        Assert(DisasmOpString(ops[2])=="nop");
    "#;
    run(source, template, false, false).unwrap();
    let stale = format!("{source} WriteUByte(0,1); return DisasmNumOps(ops);");
    assert!(run(&stale, template, false, false).is_err());
}
