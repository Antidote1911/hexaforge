use super::*;
use std::io::Write;
use zip::{ZipWriter, write::SimpleFileOptions};

pub(super) fn roots(dir: &Path) -> Roots {
    Roots {
        profile: dir.join("profile"),
        other: vec![],
    }
}
fn save_zip(path: &Path, files: &[(&str, &[u8])]) -> io::Result<()> {
    let mut zip = ZipWriter::new(fs::File::create(path)?);
    for &(name, bytes) in files {
        zip.start_file(name, SimpleFileOptions::default())?;
        zip.write_all(bytes)?;
    }
    zip.finish()?;
    Ok(())
}
pub(super) fn packet(
    path: &Path,
    version: &str,
    bytes: &[u8],
    expected: &[u8],
) -> io::Result<Source> {
    let manifest = serde_json::json!({"format":1,"resources":[{
        "kind":"model","filename":"exemple.hexpat","sha256":digest(expected,Algorithm::Sha256)?,
        "info":{"version":version,"authors":"Anaïs","category":"Test","permissions":["Lire la sélection"]}
    }]});
    save_zip(
        path,
        &[
            ("catalogue.json", manifest.to_string().as_bytes()),
            ("files/models/exemple.hexpat", bytes),
        ],
    )?;
    Ok(Source::File(path.into()))
}
pub(super) fn apply(r: &Roots, e: &Entry, action: Action) -> io::Result<()> {
    let before = Local::inspect(r, e);
    store::apply(r, e, 0, &before, action, None)
}

#[test]
fn the_builtin_list_filters_and_installs_only_its_declared_file() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let data = Contents::load(Source::BuiltIn, roots(dir.path()), &mut |_, _| true)?;
    let filter = Filters {
        author: "HexaForge".into(),
        query: "*.BMP".into(),
        kind: Some(Kind::Model),
        category: "Image".into(),
        ..Filters::default()
    };
    let hits = filter.apply(&data.rows);
    assert_eq!(hits.len(), 2);
    let entry = &data.rows[hits[0]].entry;
    assert_eq!(entry.key.filename, "bitmap.bt");
    for r in &data.rows {
        r.entry.releases[0].read(r.entry.key.kind)?;
    }
    apply(&data.roots, entry, Action::Install)?;
    assert_eq!(
        fs::read(data.roots.profile.join("models/bitmap.bt"))?,
        include_bytes!("../../../../examples/models/bitmap.bt")
    );
    assert_eq!(fs::read_dir(data.roots.profile.join("models"))?.count(), 1);
    assert_eq!(Local::inspect(&data.roots, entry).status, Status::Installed);
    Ok(())
}

#[test]
fn local_pack_updates_restores_uninstalls_and_recovers_without_touching_siblings() -> io::Result<()>
{
    let dir = tempfile::tempdir()?;
    let roots = roots(dir.path());
    let p = dir.path().join("paquet.hfpkg");
    let a = packet(&p, "1.9", b"old", b"old")?.load()?.remove(0);
    assert_eq!(a.releases[0].info.permissions, ["Lire la sélection"]);
    apply(&roots, &a, Action::Install)?;
    let dest = roots.profile.join(a.key.relative());
    let other = dest.with_file_name("original.bt");
    fs::write(&other, "préserver")?;
    let b = packet(&p, "1.10", b"new", b"new")?.load()?.remove(0);
    assert_eq!(Local::inspect(&roots, &b).status, Status::Update);
    apply(&roots, &b, Action::Update)?;
    assert_eq!(fs::read(&dest)?, b"new");
    assert_eq!(Local::inspect(&roots, &a).status, Status::Installed);
    apply(&roots, &b, Action::Restore)?;
    assert_eq!(fs::read(&dest)?, b"old");
    apply(&roots, &b, Action::Restore)?;
    assert_eq!(fs::read(&dest)?, b"new");
    apply(&roots, &b, Action::Remove)?;
    assert!(!dest.exists());
    assert_eq!(Local::inspect(&roots, &b).status, Status::Removed);
    apply(&roots, &b, Action::Restore)?;
    assert_eq!(fs::read(dest)?, b"new");
    assert_eq!(fs::read_to_string(other)?, "préserver");
    Ok(())
}

#[test]
fn wrong_digest_swapped_package_changed_file_and_corrupt_backup_are_rejected() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let r = roots(dir.path());
    let p = dir.path().join("test.zip");
    let wrong = packet(&p, "1", b"wrong", b"ok")?.load()?.remove(0);
    assert!(apply(&r, &wrong, Action::Install).is_err());
    assert!(!r.profile.exists());
    let first = packet(&p, "1", b"first", b"first")?.load()?.remove(0);
    let second = packet(&p, "2", b"second", b"second")?.load()?.remove(0);
    assert!(apply(&r, &first, Action::Install).is_err());
    packet(&p, "1", b"first", b"first")?;
    apply(&r, &first, Action::Install)?;
    let prev = Local::inspect(&r, &second);
    let dest = r.profile.join(first.key.relative());
    fs::write(&dest, "personnel")?;
    packet(&p, "2", b"second", b"second")?;
    assert!(store::apply(&r, &second, 0, &prev, Action::Update, None).is_err());
    assert_eq!(Local::inspect(&r, &second).status, Status::Modified);
    assert!(apply(&r, &second, Action::Remove).is_err());
    assert_eq!(fs::read(&dest)?, b"personnel");
    fs::write(&dest, "first")?;
    apply(&r, &second, Action::Update)?;
    fs::write(
        r.profile
            .join("catalogue/models/exemple.hexpat")
            .join(digest(b"first", Algorithm::Sha256)?),
        "changed",
    )?;
    assert!(apply(&r, &second, Action::Restore).is_err());
    assert_eq!(fs::read(&dest)?, b"second");
    Ok(())
}

#[test]
fn malformed_names_foreign_files_and_system_resources_are_never_managed() -> io::Result<()> {
    for name in [
        "..",
        "../a.bt",
        "a.bt/x.bt",
        "a\\b.bt",
        "C:a.bt",
        "con.bt",
        "COM1.bt",
        ".bt",
        "boot.exe",
    ] {
        assert!(
            Key {
                filename: name.into(),
                kind: Kind::Model
            }
            .check()
            .is_err(),
            "{name}"
        );
    }
    let dir = tempfile::tempdir()?;
    let mut roots = roots(dir.path());
    let entry = Source::BuiltIn.load()?.remove(0);
    let sys = dir.path().join("system");
    fs::create_dir_all(sys.join("models"))?;
    fs::write(sys.join(entry.key.relative()), b"system")?;
    roots.other.push((sys, true));
    assert_eq!(Local::inspect(&roots, &entry).status, Status::System);
    assert!(apply(&roots, &entry, Action::Install).is_err());
    fs::create_dir_all(roots.profile.join("models"))?;
    let file = roots.profile.join(entry.key.relative());
    fs::write(&file, b"local")?;
    assert_eq!(Local::inspect(&roots, &entry).status, Status::Local);
    assert!(apply(&roots, &entry, Action::Remove).is_err());
    assert_eq!(fs::read(file)?, b"local");
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_link_to_an_unrelated_folder_cannot_receive_an_installation() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let roots = roots(dir.path());
    let entry = Source::BuiltIn.load()?.remove(0);
    fs::create_dir_all(&roots.profile)?;
    std::os::unix::fs::symlink(dir.path(), roots.profile.join("models"))?;
    assert!(apply(&roots, &entry, Action::Install).is_err());
    assert!(!dir.path().join(&entry.key.filename).exists());
    Ok(())
}

#[test]
fn a_batch_retains_each_failure_skips_open_documents_and_stops_before_the_next_file()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut data = Contents::load(Source::BuiltIn, roots(dir.path()), &mut |_, _| true)?;
    let path = |i: usize| data.roots.profile.join(data.rows[i].entry.key.relative());
    let paths = [path(0), path(1), path(2), path(3)];
    data.rows[0].entry.releases[0].digest = "0".repeat(64);
    let plan = Plan {
        merged: None,
        action: Action::Install,
        items: (0..4).map(|id| (id, 0)).collect(),
    };
    let mut ticks = vec![];
    let result = plan.apply(&data, &BTreeSet::from([paths[1].clone()]), &mut |i, n| {
        ticks.push((i, n));
        i < 3
    });
    assert_eq!(ticks, [(0, 4), (1, 4), (2, 4), (3, 4)]);
    assert_eq!(result.changes, 1);
    assert!(result.canceled);
    assert_eq!(result.errors.len(), 2);
    assert_eq!(paths.map(|p| p.exists()), [false, false, true, false]);
    Ok(())
}

#[test]
fn legacy_xml_orders_versions_by_id_honors_deletions_and_never_uses_a_delta_as_source()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let xml = dir.path().join("010Repository.xml");
    let hash = digest(b"u8 first;", Algorithm::Sha1)?;
    let fields =
        format!("<filename>A.bt</filename><hash>{hash}</hash><authors>Ana &amp; Ben</authors>");
    fs::write(
        &xml,
        format!(
            r#"<?xml version="1.0"?>
        <update>12</update>
        <template><id>6</id>{fields}<version>2</version><date>2024-01-02</date>
        <comment>Suite</comment><updatesversion>1</updatesversion><requiresversion>15</requiresversion>
        <filemask>*.a</filemask><idbytes>AB CD</idbytes></template>
        <template><id>2</id>{fields}<version>1</version></template>
        <script><id>3</id><filename>B.1sc</filename><version>1</version><hash>{hash}</hash></script>
        <delete><id>4</id><filename>B.1sc</filename><version>All</version></delete>
        <script><id>5</id><filename>C.1sc</filename><version>2</version><date>2026-03-04</date><hash>{hash}</hash></script>"#
        ),
    )?;
    let src = Source::File(xml.clone());
    let index = src.load()?;
    assert_eq!(index.len(), 2);
    assert!(!index[0].releases[1].available());
    save_zip(
        &xml.with_extension("zip"),
        &[("A.v1.bt", b"u8 first;"), ("C.v2.1sc", b"u8 first;")],
    )?;
    let data = Contents::load(src, roots(dir.path()), &mut |_, _| true)?;
    let entry = &data.rows[0].entry;
    assert_eq!(entry.releases.len(), 2);
    let rel = &entry.releases[0];
    assert_eq!(rel.info.version, "2");
    assert_eq!(rel.info.authors, "Ana & Ben");
    assert_eq!(rel.info.requires, "15");
    assert_eq!(rel.info.masks, "*.a");
    assert_eq!(rel.info.signature, "AB CD");
    assert!(matches!(rel.payload, Payload::Delta(_)));
    assert!(apply(&data.roots, entry, Action::Install).is_err());
    store::apply(
        &data.roots,
        entry,
        1,
        &data.rows[0].local,
        Action::Install,
        None,
    )?;
    assert_eq!(
        fs::read(data.roots.profile.join("models/A.bt"))?,
        b"u8 first;"
    );
    assert_eq!(Filters::default().apply(&data.rows), [0, 1]);
    assert_eq!(
        (Filters {
            dated: true,
            ..Default::default()
        })
        .apply(&data.rows),
        [1, 0]
    );
    assert_eq!(data.rows[1].entry.key.kind, Kind::Script);
    Ok(())
}

#[test]
fn invalid_manifests_do_not_create_profile_files() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let p = dir.path().join("invalid.hfpkg");
    let item = serde_json::json!({"kind":"model","filename":"exemple.hexpat","sha256":"0".repeat(64),"info":{"version":"1"}});
    for items in [
        serde_json::json!([item, item]),
        serde_json::json!([{"filename":"../other","kind":"model","info":{},"sha256":"0".repeat(64)}]),
        serde_json::json!([{"filename":"file.exe","kind":"disassembler","info":{"version":"1"},"sha256":"0".repeat(64)}]),
    ] {
        let doc = serde_json::json!({"format":1,"resources":items});
        save_zip(
            &p,
            &[
                ("catalogue.json", doc.to_string().as_bytes()),
                ("files/models/exemple.hexpat", b"x"),
            ],
        )?;
        assert!(Source::File(p.clone()).load().is_err());
    }
    assert!(legacy::parse("<template><id>1</id><id>2</id></template>", None).is_err());
    assert!(legacy::parse("<!DOCTYPE foo><template/>", None).is_err());
    Ok(())
}

#[test]
#[ignore = "Vérification facultative sur le catalogue 010 local de décembre 2026"]
fn local_december_catalogue_contains_440_resources_and_all_complete_versions_are_intact()
-> io::Result<()> {
    let xml = std::env::var_os("HEXAFORGE_TEST_REPOSITORY")
        .ok_or_else(|| invalid("Indiquer HEXAFORGE_TEST_REPOSITORY"))?;
    let entries = Source::File(xml.into()).load()?;
    assert_eq!(entries.len(), 440);
    assert_eq!(
        entries
            .iter()
            .filter(|e| e.key.kind == Kind::Script)
            .count(),
        97
    );
    let mut count = 0;
    for entry in entries {
        for release in entry.releases {
            if release.available() {
                release.read(entry.key.kind)?;
                count += 1;
            }
        }
    }
    // One of the 441 complete files in the original ZIP was withdrawn.
    assert_eq!(count, 440);
    Ok(())
}

#[test]
fn the_two_example_packages_form_a_real_batch_with_rollback_and_failure_reporting() -> io::Result<()>
{
    let dir = tempfile::tempdir()?;
    let roots = roots(dir.path());
    let load = |name: &str| {
        Contents::load(
            Source::File(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../examples/catalogue")
                    .join(name),
            ),
            roots.clone(),
            &mut |_, _| true,
        )
    };
    let first = load("mesures-1.hfpkg")?;
    let mut plan = Plan {
        merged: None,
        action: Action::Install,
        items: vec![(0, 0), (1, 0)],
    };
    assert_eq!(
        plan.apply(&first, &BTreeSet::new(), &mut |_, _| true)
            .changes,
        2
    );
    let mut second = load("mesures-2.hfpkg")?;
    assert!(second.rows.iter().all(|r| r.local.status == Status::Update));
    second.rows[1].entry.releases[0].digest = "0".repeat(64);
    plan.action = Action::Update;
    let summary = plan.apply(&second, &BTreeSet::new(), &mut |_, _| true);
    assert_eq!(summary.changes, 1);
    assert_eq!(summary.errors.len(), 1);
    assert!(summary.errors[0].contains("station.bt"));
    let after = load("mesures-2.hfpkg")?;
    assert_eq!(after.rows[0].local.status, Status::Installed);
    assert_eq!(after.rows[1].local.status, Status::Update);
    for row in &second.rows {
        let path = roots.profile.join(row.entry.key.relative());
        let code = fs::read_to_string(&path)?;
        let lang = hexaforge_models::language::Language::from_path(&path).unwrap();
        let report = hexaforge_models::language::evaluate(
            &code,
            &Snapshot::bytes(vec![0xd7, 0, 0xb7, 1]),
            hexaforge_models::language::Request::new(lang, 0..4),
            &mut |_, _| true,
        )
        .unwrap();
        assert_eq!(report.root.children[0].integer, Some(215));
        if row.entry.key.kind == Kind::Model && path.extension().unwrap() == "hexpat" {
            assert_eq!(report.root.children[1].integer, Some(439));
        } else {
            assert_eq!(report.root.children.len(), 1);
        }
    }
    Ok(())
}

#[test]
fn a_merge_and_two_restores_preserve_uncommitted_text_and_the_original_package_base()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let roots = roots(dir.path());
    let p = dir.path().join("model.hfpkg");
    let a = b"header\r\nA\r\nB\r\n";
    let b = b"header\r\nA\r\nB2\r\n";
    let ours = "local\r\nA\r\nB\r\n";
    let result = "local\r\nA\r\nB2\r\n";
    let first = packet(&p, "1", a, a)?.load()?.remove(0);
    apply(&roots, &first, Action::Install)?;
    let dest = roots.profile.join(first.key.relative());
    fs::write(&dest, ours)?;
    let source = packet(&p, "2", b, b)?;
    let data = Contents::load(source.clone(), roots.clone(), &mut |_, _| true)?;
    let row = &data.rows[0];
    assert_eq!(row.local.status, Status::Modified);
    let review = review::Review::load(&data, 0, 0)?;
    let plan = review.plan(Action::Merge)?;
    assert_eq!(plan.merged.as_deref(), Some(result));
    assert_eq!(
        plan.apply(&data, &BTreeSet::new(), &mut |_, _| true)
            .changes,
        1
    );
    assert_eq!(fs::read_to_string(&dest)?, result);
    let local = Local::inspect(&roots, &row.entry);
    assert_eq!(local.status, Status::Modified);
    let stamp = local.receipt.current.unwrap();
    assert_eq!(stamp.version, "2");
    assert_eq!(stamp.base, Some(digest(b, Algorithm::Sha256)?));
    apply(&roots, &row.entry, Action::Restore)?;
    assert_eq!(fs::read_to_string(&dest)?, ours);
    apply(&roots, &row.entry, Action::Restore)?;
    assert_eq!(fs::read_to_string(&dest)?, result);
    let repo3 = b"header\r\nA3\r\nB2\r\n";
    let data = Contents::load(
        packet(&p, "3", repo3, repo3)?,
        roots.clone(),
        &mut |_, _| true,
    )?;
    let review = review::Review::load(&data, 0, 0)?;
    let plan = review.plan(Action::Merge)?;
    assert_eq!(plan.merged.as_deref(), Some("local\r\nA3\r\nB2\r\n"));
    fs::write(&dest, "late edit")?;
    let report = plan.apply(&data, &BTreeSet::new(), &mut |_, _| true);
    assert_eq!(report.errors.len(), 1);
    assert_eq!(fs::read_to_string(&dest)?, "late edit");
    Ok(())
}

#[test]
fn an_unresolved_conflict_is_never_written_and_an_explicit_replacement_is_reversible()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let roots = roots(dir.path());
    let p = dir.path().join("model.hfpkg");
    let first = packet(&p, "1", b"old", b"old")?.load()?.remove(0);
    apply(&roots, &first, Action::Install)?;
    let dest = roots.profile.join(first.key.relative());
    fs::write(&dest, b"mine")?;
    let data = Contents::load(
        packet(&p, "2", b"theirs", b"theirs")?,
        roots.clone(),
        &mut |_, _| true,
    )?;
    let review = review::Review::load(&data, 0, 0)?;
    assert!(review.plan(Action::Merge).is_err());
    assert_eq!(fs::read(&dest)?, b"mine");
    let plan = review.plan(Action::Replace)?;
    assert_eq!(
        plan.apply(&data, &BTreeSet::new(), &mut |_, _| true)
            .changes,
        1
    );
    assert_eq!(fs::read(&dest)?, b"theirs");
    apply(&roots, &data.rows[0].entry, Action::Restore)?;
    assert_eq!(fs::read(&dest)?, b"mine");
    assert_eq!(
        Local::inspect(&roots, &data.rows[0].entry).status,
        Status::Modified
    );
    Ok(())
}

#[test]
fn a_finished_operation_releases_its_lock_despite_an_inherited_descriptor() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("operation.lock");
    let lock = store::Lock::acquire(&path)?;
    let inherited = lock.0.try_clone()?;
    assert!(store::Lock::acquire(&path).is_err());
    drop(lock);
    store::Lock::acquire(&path)?;
    drop(inherited);
    Ok(())
}
