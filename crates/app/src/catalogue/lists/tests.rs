use super::*;

fn make(name: &str, version: &str, contents: Option<&[u8]>) -> Record {
    Record {
        key: Key {
            filename: name.into(),
            kind: if name.ends_with(".1sc") {
                Kind::Script
            } else {
                Kind::Model
            },
        },
        info: Info {
            version: version.into(),
            authors: "François".into(),
            ..Info::default()
        },
        file: contents.map(|bytes| Attached {
            sha256: digest(bytes, Algorithm::Sha256).unwrap(),
            base64: STANDARD.encode(bytes),
        }),
    }
}
fn write_list(path: &Path, records: Vec<Record>) -> io::Result<()> {
    fs::write(path, Collection { format: 1, records }.encode()?)
}

#[test]
fn the_two_duplicate_policies_are_independent_and_backups_contain_original_bytes() -> io::Result<()>
{
    for replace_records in [false, true] {
        for replace_files in [false, true] {
            let folder = tempfile::tempdir()?;
            let dir = folder.path();
            let index = dir.join(INDEX);
            let input = dir.join("in.hflist");
            let local = dir.join("test.bt");
            write_list(&index, vec![make("test.bt", "1", None)])?;
            fs::write(&local, b"personal\r\n")?;
            write_list(&input, vec![make("test.bt", "2", Some(b"next"))])?;
            let preview = Preview::import(
                &input,
                dir,
                Policy {
                    replace_records,
                    replace_files,
                    discard_files: false,
                },
                &mut |_, _| true,
            )?;
            assert_eq!(
                preview.writes.len(),
                usize::from(replace_records) + usize::from(replace_files)
            );
            assert_eq!(fs::read(&local)?, b"personal\r\n");
            let before = fs::read(&index)?;
            preview.apply(&BTreeSet::new())?;
            let list = Collection::decode(&fs::read(&index)?)?;
            assert_eq!(
                list.records[0].info.version,
                if replace_records { "2" } else { "1" }
            );
            assert_eq!(
                fs::read(&local)?,
                if replace_files {
                    &b"next"[..]
                } else {
                    b"personal\r\n"
                }
            );
            if replace_records || replace_files {
                let backup = fs::read_dir(dir)?
                    .flatten()
                    .map(|e| e.path())
                    .find(|p| p.is_dir())
                    .unwrap();
                if replace_records {
                    assert_eq!(fs::read(backup.join(INDEX))?, before);
                }
                if replace_files {
                    assert_eq!(fs::read(backup.join("test.bt"))?, b"personal\r\n");
                }
            }
        }
    }
    Ok(())
}

#[test]
fn lists_round_trip_the_filtered_records_with_or_without_the_saved_local_copy() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let roots = Roots {
        profile: root.join("profile"),
        other: vec![],
    };
    let p = root.join("in.hflist");
    write_list(
        &p,
        vec![
            make("alpha.bt", "1", Some(b"initial")),
            make("beta.1sc", "3", Some(b"script")),
        ],
    )?;
    fs::create_dir_all(roots.profile.join("models"))?;
    fs::write(roots.profile.join("models/alpha.bt"), b"local")?;
    let data = Contents::load(Source::File(p.clone()), roots, &mut |_, _| true)?;
    let ids = Filters {
        query: "alpha".into(),
        ..Default::default()
    }
    .apply(&data.rows);
    assert_eq!(ids.len(), 1);
    for attach in [false, true] {
        let out = root.join(format!("export-{attach}.hflist"));
        let preview = Preview::export(&data, &ids, attach, &out, &mut |_, _| true)?;
        assert!(!out.exists());
        preview.apply(&BTreeSet::new())?;
        let loaded = Source::File(out.clone()).load()?;
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].releases[0].info.authors, "François");
        assert_eq!(loaded[0].releases[0].available(), attach);
        if attach {
            assert_eq!(loaded[0].releases[0].read(Kind::Model)?, b"local");
        }
        assert!(Preview::export(&data, &ids, attach, &out, &mut |_, _| true).is_err());
    }
    let import = Preview::import(
        &p,
        root,
        Policy {
            discard_files: true,
            ..Policy::default()
        },
        &mut |_, _| true,
    )?;
    assert_eq!(import.writes.len(), 1);
    import.apply(&BTreeSet::new())?;
    assert!(!root.join("beta.1sc").exists());
    assert_eq!(catalogue(&root.join(INDEX))?.len(), 2);
    Ok(())
}

#[test]
fn a_stale_preview_or_an_open_file_blocks_the_whole_transaction_before_the_first_write()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let p = root.join("in.hflist");
    write_list(
        &p,
        vec![
            make("alpha.bt", "1", Some(b"initial")),
            make("beta.1sc", "3", Some(b"script")),
        ],
    )?;
    let prepare = || Preview::import(&p, root, Policy::default(), &mut |_, _| true);
    let beta = root.canonicalize()?.join("beta.1sc");
    assert!(prepare()?.apply(&BTreeSet::from([beta.clone()])).is_err());
    let preview = prepare()?;
    fs::write(&beta, "late")?;
    assert!(preview.apply(&BTreeSet::new()).is_err());
    assert!(!root.join("alpha.bt").exists());
    assert!(!root.join(INDEX).exists());
    assert_eq!(fs::read(beta)?, b"late");
    assert!(Preview::import(&p, root, Policy::default(), &mut |_, _| false).is_err());
    Ok(())
}

#[test]
fn invalid_lists_reject_traversal_duplicates_altered_attachments_and_executable_names()
-> io::Result<()> {
    let mut broken = make("alpha.bt", "1", Some(b"file"));
    broken.file.as_mut().unwrap().base64 = STANDARD.encode(b"altered");
    for records in [
        vec![broken],
        vec![make("..\\alpha.bt", "1", None)],
        vec![make("../alpha.bt", "1", None)],
        vec![make("file.exe", "1", None)],
        vec![make("A.bt", "1", None), make("a.bt", "2", None)],
    ] {
        let bytes = Collection { format: 1, records }.encode()?;
        assert!(Collection::decode(&bytes).is_err());
    }
    Ok(())
}
