use super::{ok, run};
use std::fs;

fn file(dir: &tempfile::TempDir, name: &str, data: impl AsRef<[u8]>) -> String {
    let path = dir.path().join(name);
    fs::write(&path, data).unwrap();
    path.to_str().unwrap().to_owned()
}

fn fails(args: &[&str]) -> String {
    let mut batch = vec!["--batch"];
    batch.extend(args);
    let output = run(&batch, &[]);
    assert_eq!(output.status.code(), Some(2), "{args:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn template_arguments_script_and_compare_see_the_same_memory_revision() {
    let dir = tempfile::tempdir().unwrap();
    let data = file(&dir, "paire simple.bin", [5, 0, 9, 0]);
    let template = file(
        &dir,
        "paire.bt",
        include_str!("../../../../examples/models/paire.bt"),
    );
    let script = file(
        &dir,
        "permuter.1sc",
        include_str!("../../../../examples/scripts/permuter.1sc"),
    );
    let expected = file(&dir, "référence.bin", [9, 0, 5, 0]);
    let dest = dir.path().join("copie.bin");
    let out = String::from_utf8(ok(
        &[
            "--no-ui",
            "--batch",
            &data,
            "--template",
            &template,
            "--script",
            &script,
            "--arg",
            "Lot d’été",
            "--exit-if",
            "zero",
            "--compare",
            &expected,
            "--require-equal",
            "--save-as",
            dest.to_str().unwrap(),
            "--close",
            "--exit-no-errors",
        ],
        &[],
    ))
    .unwrap();
    assert!(out.contains("Lot d’été : gauche = 9, droite = 5") && out.contains("code 9"));
    assert_eq!(fs::read(&data).unwrap(), [5, 0, 9, 0]);
    assert_eq!(fs::read(dest).unwrap(), [9, 0, 5, 0]);
    let result = ok(
        &[
            "--batch",
            &data,
            "--script",
            &script,
            "--with-template",
            &template,
            "--arg",
            "été",
            "--compare-files",
            &data,
            &expected,
            "--require-equal",
            "--exit-if",
            "nonzero",
            "--open",
            "absent",
        ],
        &[],
    );
    assert!(String::from_utf8(result).unwrap().contains("0 différences"));
    assert_eq!(fs::read(&data).unwrap(), [5, 0, 9, 0]);
    assert!(fails(&[&data, "--script", &script, "--save"]).contains("RunTemplate"));
    let args = file(
        &dir,
        "arguments.bt",
        r#"Assert(GetNumArgs()==2); Printf("%s = %s\n",GetArg(0),GetArg(1));"#,
    );
    let out = ok(
        &[
            "--batch",
            &data,
            &format!("-template:{args}:(mesure,12)"),
            &format!("-template:{template}"),
            &format!("-script:{script}:(test)"),
            &format!("-compare:{data}::{expected}"),
            "--require-equal",
            "--discard",
            "-exitnoerrors",
        ],
        &[],
    );
    assert!(String::from_utf8(out).unwrap().contains("mesure = 12"));
}

#[test]
fn multi_file_replacements_do_not_overlap_and_save_only_when_requested() {
    let dir = tempfile::tempdir().unwrap();
    let a = file(&dir, "a", b"aaAAAaaaaa");
    let b = file(&dir, "b", b"\r\naaaa\r\n");
    ok(
        &[
            "--batch",
            &a,
            &b,
            "--replace",
            "aa",
            "Z",
            "--all-files",
            "--replace-hex",
            "0D0A",
            "0A",
            "--use",
            "1",
            "--replace",
            "AAA",
            "",
            "--save-all",
            "--close",
            "--close",
        ],
        &[],
    );
    assert_eq!(fs::read(&a).unwrap(), b"ZZZa");
    assert_eq!(fs::read(&b).unwrap(), b"\nZZ\n");
    ok(&["--batch", &a, "--replace", "Z", "X", "--discard"], &[]);
    assert_eq!(fs::read(&a).unwrap(), b"ZZZa");
    ok(
        &[
            "--batch",
            &a,
            "--replace",
            "Z",
            "X",
            "--save",
            "--exit-if",
            "unchanged",
            "--open",
            "absent",
        ],
        &[],
    );
    assert_eq!(fs::read(&a).unwrap(), b"XXXa");
}

#[test]
fn early_errors_fail_closed_before_saving_and_save_as_does_not_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let a = file(&dir, "original", [1, 2, 3]);
    let b = file(&dir, "autre", [1, 2, 4]);
    let stop = file(&dir, "stop.1sc", "WriteUByte(0,42); Exit(-5);");
    assert!(fails(&[&a, "--script", &stop, "--save"]).contains("-5"));
    for tail in [
        vec!["--save", "--unknown"],
        vec!["--save", "--replace-hex", "0", "00"],
        vec!["--close"],
        vec!["--save-as", &b],
        vec!["--compare", &b, "--require-equal", "--save"],
        vec!["--exit-if", "zero", "--save"],
        vec!["--require-equal", "--save"],
        vec![
            "--read-only",
            &b,
            "--replace-hex",
            "02",
            "03",
            "--all-files",
            "--save-all",
        ],
        vec!["--open", &a, "--save"],
        vec![],
    ] {
        let mut args = vec![a.as_str(), "--replace-hex", "01", "11"];
        args.extend(tail);
        fails(&args);
        assert_eq!(fs::read(&a).unwrap(), [1, 2, 3]);
        assert_eq!(fs::read(&b).unwrap(), [1, 2, 4]);
    }
    ok(
        &[
            "--batch",
            &a,
            "--compare",
            &b,
            "--exit-if",
            "different",
            "--open",
            "absent",
        ],
        &[],
    );
    ok(
        &[
            "--batch",
            &a,
            "--compare",
            &a,
            "--exit-if",
            "equal",
            "--open",
            "absent",
        ],
        &[],
    );
}

#[test]
fn compatibility_syntax_handles_hex_text_boundaries_and_relative_comparison_ranges() {
    let dir = tempfile::tempdir().unwrap();
    let a = file(&dir, "a", b"notebook NOTE Note note\r\n");
    let b = file(&dir, "b", b".notebook note");
    let dest = dir.path().join("result");
    ok(
        &[
            "--batch",
            &format!(r"-compare:{a}::{b}::\i\sb1\za13\zb13"),
            "--require-equal",
            &a,
            r"-replace:note:lot\w",
            r"-replace:0D0A,h:0A,h",
            &format!("-save:{}", dest.display()),
            "-close",
            "-exit",
        ],
        &[],
    );
    assert_eq!(fs::read(&dest).unwrap(), b"notebook lot lot lot\n");
    let a = file(&dir, "texte", b"a:b A:B ab");
    ok(&["--batch", &a, r"-replace:a\:b:x\m\p", "-saveall"], &[]);
    assert_eq!(fs::read(&a).unwrap(), b"x\0\0 A:B ab");
}

#[test]
fn pattern_and_explicit_read_only_inputs_work_without_profile_or_screen() {
    let dir = tempfile::tempdir().unwrap();
    let data = file(
        &dir,
        "station.sav",
        include_bytes!("../../../../examples/models/station.sav"),
    );
    let template = file(
        &dir,
        "modele.hexpat",
        include_str!("../../../../examples/models/sauvegarde.hexpat"),
    );
    let text = ok(
        &[
            "--batch",
            "--read-only",
            &data,
            "--template",
            &template,
            "--close",
        ],
        &[],
    );
    assert!(
        String::from_utf8(text)
            .unwrap()
            .contains("Niveau 7 · 420 cristaux")
    );
    let bad = file(&dir, "ecrire.1sc", "WriteUByte(0,12);");
    fails(&["--read-only", &data, "--script", &bad, "--save"]);
    assert_eq!(fs::read(data).unwrap()[0], 7);
}

#[test]
fn comparing_to_disk_sees_unsaved_changes_and_writes_invalidate_a_previous_check() {
    let dir = tempfile::tempdir().unwrap();
    let a = file(&dir, "texte", "ABC");
    let edit = file(&dir, "modif.1sc", "WriteUByte(0,42);");
    for action in [vec!["--script", edit.as_str()], vec!["--replace", "A", "B"]] {
        let mut args = vec![a.as_str(), "--compare", a.as_str()];
        args.extend_from_slice(&action);
        args.extend(["--require-equal", "--save"]);
        assert!(fails(&args).contains("Comparaison préalable"));
        assert_eq!(fs::read(&a).unwrap(), b"ABC");
        let mut args = vec!["--batch", a.as_str()];
        args.extend_from_slice(&action);
        args.extend(["--compare", a.as_str(), "--exit-if", "different", "--save"]);
        ok(&args, &[]);
        assert_eq!(fs::read(&a).unwrap(), b"ABC");
    }
}

#[test]
fn text_view_is_per_document_and_re_detects_encoding_at_the_time_of_the_call() {
    let dir = tempfile::tempdir().unwrap();
    let data = file(
        &dir,
        "capteurs.cpp",
        include_bytes!("../../../../examples/formatting/capteurs.cpp"),
    );
    let other = file(&dir, "utf16.txt", [0xff, 0xfe, b'A', 0, 10, 0, b'B', 0]);
    let example = file(
        &dir,
        "lignes.bt",
        include_str!("../../../../examples/models/lignes.bt"),
    );
    let check = file(
        &dir,
        "check.bt",
        "Printf(\"count=%d size=%d\",TextGetNumLines(),TextGetLineSize(0)); ubyte first;",
    );
    let output = String::from_utf8(ok(
        &[
            "--batch",
            "--read-only",
            &data,
            "--text",
            "--open",
            &other,
            "--template",
            &check,
            "--text",
            "--template",
            &check,
            "--use",
            "1",
            "--template",
            &example,
            "--hex",
            "--template",
            &check,
            "--exit",
        ],
        &[],
    ))
    .unwrap();
    assert_eq!(output.matches("count=-1 size=-1").count(), 2, "{output}");
    assert!(output.contains("count=2 size=4"), "{output}");
    assert!(
        output.contains("struct Capteur") && output.contains("Colonne 8, octet 0x1C"),
        "{output}"
    );
    assert!(fails(&["--text", "--exit"]).contains("Aucun document actif"));
}

#[test]
fn variable_length_script_updates_a_cpp_line_and_new_documents_can_grow() {
    let dir = tempfile::tempdir().unwrap();
    let data = include_str!("../../../../examples/formatting/capteurs.cpp");
    let file_name = file(&dir, "capteurs.cpp", data);
    let code = file(
        &dir,
        "ligne.1sc",
        include_str!("../../../../examples/scripts/ligne.1sc"),
    );
    let dest = dir.path().join("copie.cpp");
    let out = String::from_utf8(ok(
        &[
            "--batch",
            &file_name,
            "--text",
            "--script",
            &code,
            "--save-as",
            dest.to_str().unwrap(),
            "--exit",
        ],
        &[],
    ))
    .unwrap();
    assert!(out.contains("53 → 58 octets"));
    assert_eq!(fs::read_to_string(&file_name).unwrap(), data);
    assert_eq!(
        fs::read_to_string(&dest).unwrap(),
        data.replace(
            "Capteur{uint32_t id;float valeur;bool actif;};",
            "Capteur { uint32_t id; float valeur; bool actif; };"
        )
    );
    let init = file(
        &dir,
        "initialiser.1sc",
        r#"WriteString(0,"HF");InsertBytes(1,2,7);DeleteBytes(2,1);"#,
    );
    let binary = dir.path().join("mesure.dat");
    ok(
        &[
            "--batch",
            "--new",
            "--script",
            &init,
            "--save-as",
            binary.to_str().unwrap(),
            "--exit",
        ],
        &[],
    );
    assert_eq!(fs::read(binary).unwrap(), [72, 7, 70]);
    assert!(
        fails(&[
            "--read-only",
            &file_name,
            "--text",
            "--script",
            &code,
            "--save"
        ])
        .contains("lecture seule")
    );
    assert_eq!(fs::read_to_string(file_name).unwrap(), data);
}

#[test]
fn listing_is_granted_for_one_call_only_and_exposes_only_direct_regular_names() {
    let dir = tempfile::tempdir().unwrap();
    let data = file(&dir, "sonde.bin", [1]);
    let list = file(
        &dir,
        "inventaire.1sc",
        include_str!("../../../../examples/scripts/inventaire.1sc"),
    );
    let files = dir.path().join("C++ de juillet");
    fs::create_dir(&files).unwrap();
    fs::create_dir(files.join("suite")).unwrap();
    fs::write(files.join("suite/masqué.cpp"), b"nested").unwrap();
    fs::write(files.join("météo.cpp"), b"abc").unwrap();
    fs::write(files.join("mesures.h"), b"def").unwrap();
    fs::write(files.join("notes.txt"), b"other").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(files.join("notes.txt"), files.join("alias.cpp")).unwrap();
    let folder = files.to_str().unwrap();
    let out = String::from_utf8(ok(
        &[
            "--batch",
            "--read-only",
            &data,
            "--script",
            &list,
            "--list-directory",
            folder,
            "--script",
            &list,
            "--exit",
        ],
        &[],
    ))
    .unwrap();
    assert!(
        out.contains(
            "Fichiers retenus · 2\n  mesures.h\n  météo.cpp\nSous-dossiers · 1\n  suite/\n"
        ),
        "{out}"
    );
    assert!(
        out.contains("Fichiers retenus · 0\nSous-dossiers · 0\n"),
        "{out}"
    );
    assert!(!out.contains("masqué") && !out.contains("alias.cpp") && !out.contains("notes.txt"));
    let model = file(
        &dir,
        "travail.bt",
        r#"
        ubyte tag;
        Assert(MakeDir("dépôt/sous-dossier"));
        Assert(RenameFile("mesures.h","dépôt/mesures.h")==0);
        Assert(DeleteFile("météo.cpp")==0);
        local TFileList names=FindFiles("/","*.cpp;*.h");
        Assert(names.filecount==0 && names.dircount==2);
    "#,
    );
    ok(
        &[
            "--batch",
            "--read-only",
            &data,
            "--template",
            &model,
            "--list-directory",
            folder,
            "--exit",
        ],
        &[],
    );
    assert_eq!(fs::read(files.join("météo.cpp")).unwrap(), b"abc");
    assert_eq!(fs::read(files.join("mesures.h")).unwrap(), b"def");
    assert!(!files.join("dépôt").exists());
    assert!(fails(&["--list-directory", folder]).contains("doit suivre"));
    assert!(
        fails(&[
            "--script",
            &list,
            "--list-directory",
            folder,
            "--list-directory",
            folder
        ])
        .contains("seul dossier")
    );
    assert!(fails(&["--script", &list, "--list-directory", &data]).contains("Dossier ordinaire"));
}

#[test]
fn implicit_directory_contains_only_the_selected_document() {
    let dir = tempfile::tempdir().unwrap();
    let data = file(&dir, "sonde.bin", [1]);
    file(&dir, "voisin.bin", [2]);
    let model = file(
        &dir,
        "controle.bt",
        r#"
        ubyte tag;
        local TFileList active=FindFiles(".","*");
        Assert(active.filecount==1 && active.file[0].filename=="sonde.bin");
        Assert(FileExists("sonde.bin") && !FileExists("voisin.bin"));
        Assert(DeleteFile("sonde.bin")<0 && RenameFile("sonde.bin","b")<0);
    "#,
    );
    ok(&["--batch", &data, "--template", &model, "--exit"], &[]);
}

#[test]
fn scripts_can_distinguish_a_missing_target_from_an_explicit_empty_document() {
    let dir = tempfile::tempdir().unwrap();
    let script = file(&dir, "cible.1sc", "RequiresFile(); RequiresVersion(17,0);");
    assert!(fails(&["--script", &script, "--exit"]).contains("document cible"));
    ok(&["--batch", "--new", "--script", &script, "--exit"], &[]);
}
