use super::*;
use serde_json::{Value, json};
use std::fs;

fn init(version: &str) -> Value {
    json!({"jsonrpc":"2.0","id":"init","method":"initialize","params":{
        "clientInfo":{"name":"Atelier","version":"1.0"},"capabilities":{},"protocolVersion":version
    }})
}

fn handshake() -> Vec<Value> {
    vec![
        init("2025-06-18"),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
    ]
}

fn call(id: u32, name: &str, args: Value) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":name,"arguments":args}})
}

fn invoke(args: &[&str], messages: Vec<Value>) -> (Vec<Value>, String) {
    let mut buffer = vec![];
    for m in messages {
        writeln!(buffer, "{m}").unwrap();
    }
    let out = run(args, &buffer);
    let diagnostics = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{diagnostics}");
    let rows = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    (rows, diagnostics)
}

#[test]
fn handshake_and_inventory_do_not_share_any_file_implicitly() {
    let mut messages = vec![
        json!({"jsonrpc":"2.0","id":0,"method":"tools/list"}),
        init("unknown"),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        call(3, "list_open_data_sources", json!({})),
        call(4, "read_data", json!({"address":0,"size":1})),
        call(5, "open_file", json!({"file_path":"Cargo.toml"})),
    ];
    messages.push(json!({"jsonrpc":"2.0","id":"_","method":"ping"}));
    let (r, log) = invoke(&["--mcp"], messages);
    assert_eq!(r.len(), 8);
    assert_eq!(r[0]["error"]["code"], -32002);
    assert_eq!(r[1]["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(r[2]["error"]["code"], -32002);
    let tools = r[3]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 7);
    for name in [
        "open_file",
        "list_open_data_sources",
        "select_data_source",
        "read_data",
        "execute_pattern_code",
        "get_pattern_console_content",
        "get_patterns",
    ] {
        assert!(
            tools
                .iter()
                .any(|t| t["name"] == name && t["inputSchema"]["type"] == "object"),
            "{name}"
        );
    }
    assert_eq!(
        r[4]["result"]["structuredContent"]["data_sources"],
        json!([])
    );
    assert_eq!(r[5]["result"]["isError"], true);
    assert_eq!(r[6]["result"]["isError"], true);
    assert_eq!(r[7]["result"], json!({}));
    assert!(log.contains("Atelier 1.0") && log.contains("2025-11-25"));
}

#[test]
fn per_source_execution_console_and_reports_are_bounded_by_explicit_shares() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("lecture seule.bin");
    let b = dir.path().join("capteur été.hfm");
    fs::write(&a, b"ABCD").unwrap();
    fs::write(&b, [72, 70, 1, 215, 0]).unwrap();
    let mut m = handshake();
    let run_pattern =
        |id, source: &str| call(id, "execute_pattern_code", json!({"source_code":source}));
    let code = "u8 version @ 2; le u16 mesure @ 3; builtin::std::print(\"valeur {}\", mesure);";
    m.extend([
        call(1, "list_open_data_sources", json!({})),
        run_pattern(2, code),
        call(3, "open_file", json!({"file_path":b})),
        call(4, "read_data", json!({"address":3,"size":10})),
        run_pattern(5, code),
        call(6, "get_patterns", json!({})),
        call(7, "get_pattern_console_content", json!({})),
        call(8, "select_data_source", json!({"handle":1})),
        call(9, "get_patterns", json!({})),
        call(10, "select_data_source", json!({"handle":2})),
        call(11, "get_patterns", json!({})),
        run_pattern(12, "#include \"absent.pat\"\nu8 champ @ 0;"),
        call(13, "get_patterns", json!({})),
        call(14, "get_pattern_console_content", json!({})),
        call(15, "open_file", json!({"file_path":"dossier-caché.bin"})),
        call(16, "read_data", json!({"address":1,"size":65537})),
        call(17, "read_data", json!({"address":5,"size":1})),
        call(18, "select_data_source", json!({"handle":0})),
    ]);
    let (r, log) = invoke(
        &[
            "--mcp",
            "--share-read",
            a.to_str().unwrap(),
            "--share-read",
            b.to_str().unwrap(),
            "--allow-patterns",
            b.to_str().unwrap(),
        ],
        m,
    );
    assert_eq!(r.len(), 19);
    assert!(!log.contains("capteur") && !log.contains("mesure") && log.contains("2025-06-18"));
    let data = |i: usize| &r[i]["result"]["structuredContent"];
    assert_eq!(data(1)["data_sources"][0]["can_execute_patterns"], false);
    assert_eq!(data(1)["data_sources"][1]["can_execute_patterns"], true);
    for i in [2, 9, 13, 15, 16, 18] {
        assert_eq!(r[i]["result"]["isError"], true, "{}", r[i]);
    }
    assert_eq!(data(3)["handle"], 2);
    assert_eq!(data(4), &json!({"handle":2,"data":"1wA=","data_size":2}));
    assert_eq!(data(5)["result_code"], 0, "{}", r[7]);
    assert_eq!(data(6)["patterns"], json!({"version":1,"mesure":215}));
    assert!(data(7)["content"].as_str().unwrap().contains("valeur 215"));
    assert_eq!(data(8)["selected_handle"], 1);
    assert_eq!(data(6), data(11));
    assert_eq!(data(12)["result_code"], 1);
    assert!(data(14)["content"].as_str().unwrap().contains("absent.pat"));
    assert_eq!(data(17)["data_size"], 0);
    assert_eq!(fs::read(&a).unwrap(), b"ABCD");
    assert_eq!(fs::read(&b).unwrap(), [72, 70, 1, 215, 0]);
}

#[test]
fn invalid_options_and_arguments_fail_before_operations() {
    for args in [
        vec!["--mcp", "--allow-patterns", "Cargo.toml"],
        vec!["--mcp", "--share-read"],
        vec!["--mcp", "--share-read", "."],
        vec![
            "--mcp",
            "--share-read",
            "Cargo.toml",
            "--share-read",
            "Cargo.toml",
        ],
    ] {
        assert!(!run(&args, &[]).status.success());
    }
    let mut m = handshake();
    m.extend([
        call(1, "read_data", json!({"address":-1,"size":4})),
        call(
            2,
            "read_data",
            json!({"address":0,"size":4,"file":"Cargo.toml"}),
        ),
        call(3, "bad", json!({})),
        json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"read_data"}}),
        json!({"jsonrpc":"2.0","id":4,"method":"unknown"}),
    ]);
    let (r, _) = invoke(&["--mcp"], m);
    assert_eq!(r.len(), 5);
    for v in &r[1..4] {
        assert_eq!(v["error"]["code"], -32602);
    }
    assert_eq!(r[4]["error"]["code"], -32601);
}

#[test]
fn malformed_or_oversize_frames_do_not_desynchronize_the_next_line() {
    let mut input = b"{} broken\n".to_vec();
    input.extend(vec![b'x'; (2 << 20) + 99]);
    input.extend_from_slice(b"\n{\"id\":12,\"jsonrpc\":\"2.0\",\"method\":\"ping\"}\n");
    let out = run(&["--mcp"], &input);
    assert!(out.status.success());
    let lines = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0]["error"]["code"], -32700);
    assert_eq!(lines[1]["error"]["code"], -32600);
    assert_eq!(lines[2]["result"], json!({}));
}
