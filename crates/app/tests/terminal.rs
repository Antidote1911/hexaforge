use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: &[u8]) -> Output {
    let home = tempfile::tempdir().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_hexaforge"))
        .args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", home.path())
        .env("XDG_DATA_HOME", home.path())
        .env("XDG_RUNTIME_DIR", home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(!home.path().join("hexaforge").exists());
    result
}

fn ok(args: &[&str], input: &[u8]) -> Vec<u8> {
    let result = run(args, input);
    assert!(
        result.status.success(),
        "{args:?} — {}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn commands_do_not_need_a_display_or_create_a_profile() {
    assert_eq!(ok(&["--calc", "(1 Kio - 0x10) / 4"], &[]), b"252\n");
    assert_eq!(
        ok(&["--demangle", "_ZN7atelier5totalEii"], &[]),
        b"atelier::total(int, int)\n"
    );
    let list = String::from_utf8(ok(&["--hash-list"], &[])).unwrap();
    assert!(list.lines().any(|s| s == "SHA-256"));
    assert!(!list.contains("HMAC"));
    for args in [
        vec!["--calc", "1/0"],
        vec!["--magic", "other", "example"],
        vec!["--encode", "xx", "a"],
        vec!["--decode", "hex", "abc"],
        vec!["--decode", "base64", "@@"],
        vec!["--demangle", "not a function"],
        vec!["--hexdump", "abc", "0"],
        vec!["--calc", "5", "extra"],
        vec!["--scaling", "NaN"],
        vec!["--file-info", "absent/fiche.bin"],
        vec!["--pattern-file", "absent/modèle.hexpat"],
        vec!["--language", "inconnue"],
        vec!["--file-info", "premier", "--new"],
        vec!["--save-editor", "gist", "../exemple"],
        vec!["--save-editor", "file", "modele", "--single-instance"],
        vec!["--save-file", "donnees.sav"],
        vec!["--save-editor", "modele", "--file-info", "donnees.sav"],
        vec!["--no-ui", "--save-editor", "file", "modele"],
    ] {
        let result = run(&args, &[]);
        assert_eq!(result.status.code(), Some(2), "{args:?}");
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn binary_pipelines_preserve_every_byte_without_adding_a_newline() {
    let bytes: Vec<u8> = (0..=255).cycle().take(65539).collect();
    for codec in ["hex", "base64"] {
        let encoded = ok(&["--encode", codec, "-"], &bytes);
        assert_eq!(ok(&["--decode", codec, "-"], &encoded), bytes);
    }
    assert_eq!(ok(&["--encode", "hex", "été"], &[]), b"C3A974C3A9\n");
    assert_eq!(
        ok(&["--decode", "hex", "00 FF 0A 00"], &[]),
        [0, 255, 10, 0]
    );
    assert_eq!(ok(&["--encode", "base64", "abc"], &[]), b"YWJj\n");
}

#[test]
fn file_commands_use_checked_offsets_and_leave_the_source_intact() {
    let root = tempfile::tempdir().unwrap();
    let file = root.path().join("données été.bin");
    let path = file.to_str().unwrap();
    std::fs::write(&file, b"abc").unwrap();
    let hash = ok(&["--hash", "sha256", path], &[]);
    assert_eq!(
        hash,
        b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"
    );
    let row = String::from_utf8(ok(&["--hexdump", path, "0x1", "2"], &[])).unwrap();
    assert!(row.starts_with("00000001  62 63") && row.ends_with("|bc|\n"));
    assert!(ok(&["--hexdump", path, "3", "0"], &[]).is_empty());
    for begin in ["4", "18446744073709551615"] {
        assert_eq!(
            run(&["--hexdump", path, begin, "2"], &[]).status.code(),
            Some(2)
        );
    }
    assert_eq!(std::fs::read(path).unwrap(), b"abc");
    std::fs::write(path, b"\x89PNG\r\n\x1a\n").unwrap();
    assert_eq!(ok(&["--magic", "mime", path], &[]), b"image/png\n");
    assert!(ok(&["--identify", path], &[]).ends_with(b"image/png\n"));
}

#[test]
fn diagnostics_and_ui_checks_run_without_display_or_user_settings() {
    let v = ok(&["--version-long"], b"");
    assert_eq!(v, ok(&["--version", "--long"], b""));
    let short = String::from_utf8(ok(&["--version"], b"")).unwrap();
    assert!(v.starts_with(short.trim().as_bytes()));
    let full = String::from_utf8(v).unwrap();
    for field in ["Cible", "Tree-sitter", "--ui-test"] {
        assert!(full.contains(field));
    }
    let test = String::from_utf8(ok(&["--ui-test"], b"")).unwrap();
    assert_eq!(test.lines().filter(|s| s.starts_with("OK")).count(), 3);
    assert!(test.contains("Tree-sitter C++"));
    assert!(test.contains("Sélection décodée"));
    for params in [
        &["--list-extensions"][..],
        &["--ui-test", "extra"],
        &["--validate-extension", "."],
        &["--log-level", "nonsense"],
    ] {
        assert_eq!(run(params, b"").status.code(), Some(2));
    }
}

#[test]
fn extension_inventory_only_lists_supported_library_filenames_without_loading() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_str().unwrap();
    assert!(ok(&["--list-extensions", dir], b"").is_empty());
    let file = libloading::library_filename("tree-sitter-cpp");
    std::fs::write(tmp.path().join(&file), b"pas une grammaire").unwrap();
    std::fs::write(
        tmp.path()
            .join(libloading::library_filename("tree-sitter-inconnu")),
        [],
    )
    .unwrap();
    let lines = String::from_utf8(ok(&["--list-extensions", dir], b"")).unwrap();
    assert_eq!(lines.lines().count(), 1);
    assert!(lines.starts_with("cpp\tC / C++\t") && lines.contains(file.to_str().unwrap()));
    for key in ["cpp", "inconnu", "../cpp"] {
        let reply = run(&["--validate-extension", dir, key], b"");
        assert_eq!(reply.status.code(), Some(2));
        assert!(reply.stdout.is_empty());
    }
}

#[test]
fn explicit_headless_mode_never_falls_back_to_starting_the_editor() {
    assert_eq!(ok(&["--no-ui", "--calc", "3+5"], b""), b"8\n");
    assert_eq!(
        ok(&["--headless", "--version"], b""),
        ok(&["--version"], b"")
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fichier de test.txt");
    std::fs::write(&path, b"ABC DEF\n").unwrap();
    let name = path.to_str().unwrap();
    let info = String::from_utf8(ok(&["--no-ui", "--file-info", name], b"")).unwrap();
    assert!(info.contains("8 octets") && info.contains(name));
    for args in [
        &["--no-ui", name][..],
        &["--no-ui", "--wayland"],
        &["--reset-layout", name],
        &["--safe-mode", "--single-instance"],
        &["--no-warnings", "--file-info", name],
    ] {
        assert_eq!(run(args, b"").status.code(), Some(2));
    }
}

#[test]
fn pattern_static_information_and_docs_never_execute_expressions() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    let path = dir.join("exemple.hexpat");
    let code = r#"#pragma author Station
/// Valeurs du relais.
struct Releve {
    /// Mesure sur huit bits.
    u8 mesure [[name("Mesure")]];
};
fn ajouter(u32 a, u32 b) { return a + b; };
Releve capteur @ 0;
builtin::std::error("ne pas exécuter");"#;
    std::fs::write(&path, code).unwrap();
    let p = path.to_str().unwrap();
    let v: serde_json::Value = serde_json::from_slice(&ok(
        &["--no-ui", "--pl", "info", "-f", "json", "-p", p],
        &[],
    ))
    .unwrap();
    assert_eq!(v["metadata"][0][1], "Station");
    assert_eq!(
        v["symbols"][0]["members"][0]["documentation"],
        "Mesure sur huit bits."
    );
    assert_eq!(v["symbols"][1]["signature"], "fn ajouter(u32 a, u32 b)");
    assert_eq!(v["symbols"][1]["line"], 7);
    let docs = dir.join("exemple.md");
    let dest = docs.to_str().unwrap();
    assert!(ok(&["--pl", "docs", p, dest], &[]).is_empty());
    let first = std::fs::read_to_string(&docs).unwrap();
    assert!(first.contains("Mesure sur huit bits") && first.contains("Valeurs du relais"));
    assert!(
        !String::from_utf8(ok(&["--pl", "docs", "-n", p], &[]))
            .unwrap()
            .contains("huit bits")
    );
    assert!(!run(&["--pl", "docs", p, dest, "-n"], &[]).status.success());
    assert_eq!(first, std::fs::read_to_string(docs).unwrap());
    std::fs::write(dir.join("autre.pat"), "u32 valeur @ 0;").unwrap();
    let result: serde_json::Value = serde_json::from_slice(&ok(
        &["--pl", "info", "-P", dir.to_str().unwrap(), "-f", "json"],
        &[],
    ))
    .unwrap();
    assert_eq!(result.as_array().unwrap().len(), 2);
    assert_eq!(result[0]["file"], "autre.pat");
}

#[test]
fn headless_pattern_console_fields_and_metadata_are_independent() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("mesures.hexpat");
    let file = dir.path().join("série.json");
    std::fs::write(
        &model,
        include_str!("../../../examples/models/mesures-json.hexpat"),
    )
    .unwrap();
    let bytes = include_bytes!("../../../examples/models/mesures.json");
    std::fs::write(&file, bytes).unwrap();
    let (p, i) = (model.to_str().unwrap(), file.to_str().unwrap());
    assert_eq!(
        ok(&["--pl", "run", p, i], &[]),
        "série.json · Étage · série 7\nTroisième mesure = 550\n".as_bytes()
    );
    let data: serde_json::Value =
        serde_json::from_slice(&ok(&["--pl", "format", p, i, "-v", "-f", "json"], &[])).unwrap();
    assert_eq!(
        data["station"],
        serde_json::from_slice::<serde_json::Value>(bytes).unwrap()
    );
    assert!(data.get("brut").is_none());
    let meta: serde_json::Value = serde_json::from_slice(&ok(
        &[
            "--pl", "format", "-p", p, "-i", i, "-b", "0x200", "-m", "-f", "json",
        ],
        &[],
    ))
    .unwrap();
    assert_eq!(meta[0]["address"], "0x200");
    assert_eq!(meta[0]["offset"], 0);
    for (name, header) in [
        ("html", "<!doctype html>"),
        ("xml", "<?xml"),
        ("yaml", "---"),
        ("csv", "path,"),
        ("default", "station ="),
    ] {
        assert!(ok(&["--pl", "format", p, i, "-f", name], &[]).starts_with(header.as_bytes()));
    }
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
}

#[test]
fn headless_pattern_rejects_bad_options_and_does_not_publish_partial_data() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("entree.hexpat");
    let result = dir.path().join("sortie.json");
    let (p, o) = (path.to_str().unwrap(), result.to_str().unwrap());
    std::fs::write(
        &path,
        r#"u32 n in = 3; builtin::std::print("{} = {}", builtin::std::env("nom"), n);"#,
    )
    .unwrap();
    assert_eq!(
        ok(
            &["--pl", "run", p, "--env", "nom=étage", "--in", "n=4"],
            &[]
        ),
        "étage = 4\n".as_bytes()
    );
    for tail in [
        vec!["run", p, "--env", "bad"],
        vec!["run", p, "--in", "n=1", "--in", "n=3"],
        vec!["format", p, "-f", "nonsense"],
        vec!["info", p, "-P", "."],
        vec!["docs", p, "-i", p],
        vec!["run", p, "--dangerous"],
        vec!["run", p, "--base", "abc"],
        vec!["run", p, "-p", p],
    ] {
        let mut args = vec!["--pl"];
        args.extend(tail);
        assert!(!run(&args, &[]).status.success(), "{args:?}");
    }
    std::fs::write(&path, "u32 valeur @ 0;").unwrap();
    assert!(!run(&["--pl", "format", p, "-o", o], &[]).status.success());
    assert!(!result.exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn pattern_static_info_keeps_all_branches_and_arrays_distinct_from_attributes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.hexpat");
    let p = path.to_str().unwrap();
    std::fs::write(
        &path,
        r#"struct Etat { u8 code; if (code > 0) { u16 valeur; } else { u8 valeur; } };
        u32 pos = 0;
        u8 liste[0] @ pos [[name("Vide")]];"#,
    )
    .unwrap();
    let info: serde_json::Value =
        serde_json::from_slice(&ok(&["--pl", "info", p, "-f", "json"], &[])).unwrap();
    assert_eq!(info["symbols"][0]["members"].as_array().unwrap().len(), 3);
    let result: serde_json::Value =
        serde_json::from_slice(&ok(&["--pl", "format", p, "-f", "json"], &[])).unwrap();
    assert_eq!(result["liste"], serde_json::json!([]));
}

#[path = "terminal/batch.rs"]
mod batch;
#[path = "terminal/mcp.rs"]
mod mcp;

#[test]
fn explicit_pattern_imports_are_scoped_and_wide_values_stay_exact() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("modules.hexpat");
    let file = dir.path().join("pointeurs.bin");
    let module = dir.path().join("modules/station.pat");
    std::fs::create_dir(dir.path().join("modules")).unwrap();
    std::fs::write(
        &model,
        include_str!("../../../examples/models/modules.hexpat"),
    )
    .unwrap();
    std::fs::write(
        &file,
        include_bytes!("../../../examples/models/pointeurs.bin"),
    )
    .unwrap();
    std::fs::write(
        &module,
        include_str!("../../../examples/models/modules/station.pat"),
    )
    .unwrap();
    let (p, i, root) = (
        model.to_str().unwrap(),
        file.to_str().unwrap(),
        dir.path().to_str().unwrap(),
    );
    for mode in ["info", "run", "format", "docs"] {
        let denied = run(&["--pl", mode, p], &[]);
        assert!(!denied.status.success());
        assert!(String::from_utf8_lossy(&denied.stderr).contains("-I"));
    }
    let v: serde_json::Value = serde_json::from_slice(&ok(
        &["--pl", "format", p, i, "-I", root, "-f", "json"],
        &[],
    ))
    .unwrap();
    assert_eq!(v["site"]["identifiant"], "50043200165872315159983722667");
    assert_eq!(v["releve"]["valeurs"], serde_json::json!([-37, 12, 105]));
    let docs = String::from_utf8(ok(&["--pl", "docs", p, "--include-dir", root], &[])).unwrap();
    assert!(docs.contains(r"Meteo\:\:Site"));
    assert!(docs.contains(r"station\.pat · Ligne 3"));
    std::fs::write(&module, "\n\nusing Mot = ;").unwrap();
    let bad = run(&["--pl", "run", p, i, "-I", root], &[]);
    assert!(!bad.status.success());
    assert!(String::from_utf8_lossy(&bad.stderr).contains("station.pat · ligne 3"));
    std::fs::write(&model, "u128 n @ 0;").unwrap();
    std::fs::write(&file, [255; 16]).unwrap();
    let data: serde_json::Value =
        serde_json::from_slice(&ok(&["--pl", "format", p, i, "-f", "json"], &[])).unwrap();
    assert_eq!(data["n"], u128::MAX.to_string());
}

#[test]
fn explicit_resource_inputs_are_frozen_and_binary_output_is_published_once() {
    let dir = tempfile::tempdir().unwrap();
    let local = dir.path().join("entrée.bin");
    let reply = dir.path().join("réponse.bin");
    let model = dir.path().join("fichiers.hexpat");
    let out = dir.path().join("sortie.bin");
    std::fs::write(&local, [0, 255, 1]).unwrap();
    std::fs::write(&reply, [255, 0, 9]).unwrap();
    std::fs::write(
        &model,
        r#"
        auto f=builtin::std::file::open("entree",2);
        builtin::std::file::seek(f,1);
        auto s=builtin::hex::http::get("https://example.invalid/reponse?v=1");
        builtin::std::file::write(f,s);
        builtin::std::print("Taille {}",builtin::std::file::size(f));
    "#,
    )
    .unwrap();
    let mut args = vec![
        "--pl",
        "run",
        model.to_str().unwrap(),
        "--file",
        "entree",
        local.to_str().unwrap(),
        "--response",
        "https://example.invalid/reponse?v=1",
        reply.to_str().unwrap(),
    ];
    assert_eq!(ok(&args, &[]), b"Taille 4\n");
    args.extend(["--extract", "entree"]);
    assert_eq!(ok(&args, &[]), [0, 255, 0, 9]);
    args.extend(["-o", out.to_str().unwrap()]);
    assert!(ok(&args, &[]).is_empty());
    assert_eq!(std::fs::read(&out).unwrap(), [0, 255, 0, 9]);
    std::fs::write(&out, b"conserver").unwrap();
    assert_eq!(run(&args, &[]).status.code(), Some(2));
    assert_eq!(std::fs::read(&out).unwrap(), b"conserver");
    assert_eq!(std::fs::read(&local).unwrap(), [0, 255, 1]);
    assert_eq!(std::fs::read(&reply).unwrap(), [255, 0, 9]);
}

#[test]
fn missing_and_ungranted_resources_never_produce_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("test.hexpat");
    let output = dir.path().join("absent.bin");
    let args = [
        "--pl",
        "run",
        model.to_str().unwrap(),
        "-o",
        output.to_str().unwrap(),
    ];
    for code in [
        r#"auto web=builtin::hex::http::get("https://example.invalid/ungranted");"#,
        r#"auto f=builtin::std::file::open("test.hexpat",1);"#,
        r#"auto f=builtin::std::file::open("memoire",3); builtin::std::file::write(f,"texte"); builtin::std::error("arrêt");"#,
    ] {
        std::fs::write(&model, code).unwrap();
        assert_eq!(run(&args, &[]).status.code(), Some(2));
        assert!(!output.exists());
    }
    std::fs::write(&model, r#"builtin::std::print("OK");"#).unwrap();
    for extra in [
        vec!["--extract", "absent"],
        vec!["--file", "../essai", model.to_str().unwrap()],
        vec!["--fetch", "http://example.invalid/"],
        vec!["--response", "https://example.invalid/x", "."],
    ] {
        assert_eq!(
            run(&[&args[..], &extra].concat(), &[]).status.code(),
            Some(2)
        );
        assert!(!output.exists());
    }
}

#[test]
fn native_inspection_lists_only_active_declarations_and_never_runs_the_script() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("mesures.1SC");
    std::fs::write(
        &source,
        r#"#ifdef _010_SCRIPT
#link "aucune-bibliotheque"
int noter(int &n, double gain=2.0);
#endlink
#else
#error "mauvaise branche"
#endif
Printf("effet de bord");
Assert(false);
noter(0);
"#,
    )
    .unwrap();
    let path = source.to_str().unwrap();
    let out = ok(&["--no-ui", "--inspect-native", path], &[]);
    let v: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(v["os"], std::env::consts::OS);
    assert_eq!(v["arch"], std::env::consts::ARCH);
    assert_eq!(v["execution"], false);
    assert_eq!(v["functions"][0]["symbol"], "noter");
    assert_eq!(v["functions"][0]["line"], 3);
    assert_eq!(v["functions"][0]["parameters"][0], "int &n");
    assert_eq!(v["functions"][0]["parameters"][1], "double gain = …");
    for bad in [
        "#link \"introuvable\"\nint x();",
        "#include \"local.bt\"",
        "int f() {",
    ] {
        std::fs::write(&source, bad).unwrap();
        let err = run(&["--inspect-native", path], &[]);
        assert!(!err.status.success());
        assert!(err.stdout.is_empty());
    }
}
