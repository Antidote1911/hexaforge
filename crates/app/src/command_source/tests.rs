use super::*;
#[cfg(target_os = "linux")]
use std::path::Path;

fn draft(program: String) -> Draft {
    Draft {
        name: "Station d’essai".into(),
        program,
        commands: [
            "size",
            "read {address} {size}",
            "write {address} {size}",
            "resize {size}",
            "save",
        ]
        .map(String::from),
    }
}

fn local() -> Draft {
    draft(format!(
        "\"{}\"",
        std::env::current_exe().unwrap().display()
    ))
}

#[test]
fn size_and_change_boundaries_are_exact() {
    assert_eq!(parse_size(b" 042\r\n").unwrap(), 42);
    assert_eq!(parse_size(b"0").unwrap(), 0);
    for text in [
        "",
        "-2",
        "12.5",
        "10 20",
        "67108865",
        "18446744073709551616",
        "1\0",
        "nan",
    ] {
        assert!(parse_size(text.as_bytes()).is_err());
    }
    assert_eq!(changed(b"ABC", b"ABC"), None);
    assert_eq!(changed(b"ABC", b"A0C"), Some(1..2));
    assert_eq!(changed(b"ABC", b"ABC\0\0"), Some(3..5));
    assert_eq!(changed(b"ABC", b"AB"), None);
    assert_eq!(changed(b"ABC", b"XY"), Some(0..2));
}

#[test]
fn commands_define_independent_capabilities_and_validate_arguments_before_running() {
    let mut d = local();
    assert_eq!(d.prepare().unwrap().access(), Access::Resizable);
    d.commands[3].clear();
    assert_eq!(d.prepare().unwrap().access(), Access::FixedSize);
    d.commands[2].clear();
    assert!(d.prepare().is_err());
    d.commands[4].clear();
    assert_eq!(d.prepare().unwrap().access(), Access::ReadOnly);
    for (index, bad) in [
        (0, ""),
        (0, "size {size}"),
        (1, "read"),
        (1, "read {size} {adress}"),
        (2, "write {address} {size} {file}"),
        (3, "resize {address}"),
        (4, "save {path}"),
    ] {
        let mut d = local();
        d.commands[index] = bad.into();
        assert!(d.prepare().is_err(), "{bad}");
    }
    let mut d = local();
    d.name = "a\u{202e}b".into();
    assert!(d.prepare().is_err());
}

#[test]
fn confirmation_is_bound_to_the_source_tab_and_revision() -> io::Result<()> {
    let mut tab = Tab {
        provider: Some(Arc::new(local().prepare()?)),
        doc: Document::from_bytes(vec![1], Access::Resizable),
        ..Default::default()
    };
    let mut tool = Tool::default();
    assert!(tool.review_write(&tab).is_err());
    tab.doc.replace(0..1, vec![2], "Test")?;
    tool.review_write(&tab)?;
    assert!(tool.execute(&mut Tab::default()).is_err());
    tool.review_write(&tab)?;
    tab.doc.replace(0..1, vec![3], "Test")?;
    assert!(tool.execute(&mut tab).is_err());
    tool.review_write(&tab)?;
    tab.doc.set_locked(true);
    assert!(tool.execute(&mut tab).is_err());
    assert!(tab.save.is_none());
    Ok(())
}

#[test]
fn checkpoint_allows_more_edits_and_undo_but_rejects_another_snapshot() -> io::Result<()> {
    let mut doc = Document::from_bytes(vec![1, 2], Access::Resizable);
    doc.replace(0..1, vec![3], "Test")?;
    let submitted = doc.snapshot().clone();
    let revision = doc.revision();
    doc.replace(1..2, vec![4], "Test")?;
    assert!(
        doc.finish_publication(revision, doc.snapshot().clone())
            .is_err()
    );
    doc.finish_publication(revision, submitted)?;
    assert!(doc.dirty());
    doc.undo();
    assert!(!doc.dirty());
    doc.undo();
    assert!(doc.dirty());
    assert_eq!(doc.snapshot().slice(0..2)?, [1, 2]);
    assert_eq!(doc.saved().slice(0..2)?, [3, 2]);
    Ok(())
}

#[cfg(target_os = "linux")]
fn fixture(root: &Path) -> io::Result<Draft> {
    let program = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/sources/station.py")
        .canonicalize()?;
    Ok(draft(format!(
        "python3 \"{}\" \"{}\"",
        program.display(),
        root.display()
    )))
}

#[cfg(target_os = "linux")]
#[test]
fn external_binary_round_trip_resize_conflict_and_recheck() -> io::Result<()> {
    let dir = tempfile::Builder::new()
        .prefix("hf station été ")
        .tempdir()?;
    let file = dir.path().join("station.hfm");
    let mut original: Vec<_> = (0..BLOCK + 15).map(|n| n as u8).collect();
    std::fs::write(&file, &original)?;
    let mut d = fixture(dir.path())?;
    let plan = Arc::new(d.prepare()?);
    let doc = plan.load(&mut |_, _| true)?;
    assert_eq!(doc.snapshot().slice(0..doc.len())?, original);
    let mut tab = Tab {
        doc,
        provider: Some(plan.clone()),
        ..Default::default()
    };
    let mut tool = Tool::default();
    let replacement = vec![0xff; BLOCK as usize + 33];
    tab.doc
        .replace(0..BLOCK + 15, replacement.clone(), "Test")?;
    tool.review_write(&tab)?;
    assert_eq!(std::fs::read(&file)?, original);
    tool.execute(&mut tab)?;
    let crate::documents::Completion::Published { revision, data } =
        tab.save.take().unwrap().join()?
    else {
        panic!()
    };
    tab.doc.finish_publication(revision, data)?;
    assert!(!tab.doc.dirty());
    assert_eq!(std::fs::read(&file)?, replacement);
    original.truncate(3);
    let short = Snapshot::bytes(original.clone());
    plan.publish(tab.doc.saved(), &short, &mut |_, _| true)?;
    assert_eq!(std::fs::read(&file)?, original);
    std::fs::write(&file, b"NEW")?;
    assert!(
        plan.publish(&short, &Snapshot::default(), &mut |_, _| true)
            .is_err()
    );
    assert_eq!(std::fs::read(&file)?, b"NEW");
    let current = Snapshot::bytes(b"NEW".to_vec());
    d.commands[2] = "read {address} {size}".into();
    assert!(
        d.prepare()?
            .publish(&current, &short, &mut |_, _| true)
            .is_err()
    );
    assert_eq!(std::fs::read(&file)?, b"NEW");
    plan.publish(&current, &Snapshot::default(), &mut |_, _| true)?;
    assert!(plan.load(&mut |_, _| true)?.is_empty());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn short_reads_excess_output_status_and_cancel_never_create_a_document() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let file = root.path().join("station.hfm");
    std::fs::write(&file, b"abcd")?;
    let d = fixture(root.path())?;
    let plan = d.prepare()?;
    assert!(plan.read.run(0, 4, vec![], 3, &mut || true).is_err());
    assert!(plan.read.run(5, 1, vec![], 1, &mut || true).is_err());
    let mut d = d;
    d.program.clear();
    d.commands[0] = "python3 -c \"print(4)\"".into();
    d.commands[1] = "python3 -c \"print(1)\" {address} {size}".into();
    d.commands[2..].fill(String::new());
    let partial = d.prepare()?;
    let error = partial.load(&mut |_, _| true).err().unwrap();
    assert!(error.to_string().contains("incomplète"));
    let pause = Call::parse("python3 -c \"import time; time.sleep(20)\"", false, false)?;
    let mut n = 0;
    let err = pause
        .run(0, 0, vec![], 16, &mut || {
            n += 1;
            n < 4
        })
        .unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    Ok(())
}

#[cfg(target_os = "linux")]
mod fixed {
    use super::*;
    use std::{
        io::BufRead,
        process::{Command, Stdio},
    };

    fn exercise(plan: Plan, expected: &[u8]) -> io::Result<()> {
        assert_eq!(plan.access(), Access::FixedSize);
        let mut tab = Tab {
            doc: plan.load(&mut |_, _| true)?,
            provider: Some(Arc::new(plan)),
            ..Default::default()
        };
        let len = expected.len() as u64;
        assert_eq!(tab.doc.snapshot().slice(0..len)?, expected);
        let mut tool = Tool::default();
        assert!(tab.doc.replace(5..5, vec![1], "Insertion").is_err());
        assert!(tab.doc.replace(5..6, vec![], "Suppression").is_err());
        let plan = tab.provider.as_ref().unwrap();
        let short = Snapshot::bytes(expected[1..].to_vec());
        assert!(
            plan.publish(tab.doc.saved(), &short, &mut |_, _| true)
                .is_err()
        );
        let write = plan.write.as_ref().unwrap();
        assert!(write.run(0, 1, vec![1], 0, &mut || true).is_err());
        assert!(write.run(len, 1, vec![1], 0, &mut || true).is_err());
        assert!(write.run(5, 2, vec![1], 0, &mut || true).is_err());
        tab.doc.replace(len - 1..len, vec![0xe1], "Mesure")?;
        tool.review_write(&tab)?;
        assert_eq!(
            plan.load(&mut |_, _| true)?.snapshot().slice(0..len)?,
            expected
        );
        tool.execute(&mut tab)?;
        let crate::documents::Completion::Published { revision, data } =
            tab.save.take().unwrap().join()?
        else {
            panic!()
        };
        tab.doc.finish_publication(revision, data)?;
        assert!(!tab.doc.dirty());
        tab.doc.undo().unwrap();
        assert_eq!(tab.doc.snapshot().slice(0..len)?, expected);
        let external = tab.provider.as_ref().unwrap().load(&mut |_, _| true)?;
        assert_eq!(external.len(), len);
        assert_eq!(external.snapshot().slice(len - 1..len)?, [0xe1]);
        Ok(())
    }

    #[test]
    fn fixed_image_refuses_resize_and_protects_the_header() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path().join("support");
        let script =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sources/station.py");
        let run = |cmd: &[&str]| {
            Command::new("python3")
                .arg(&script)
                .arg(&dir)
                .args(cmd)
                .stderr(Stdio::null())
                .status()
        };
        assert!(run(&["init-fixed"])?.success());
        assert!(!run(&["fixed", "resize", "1"])?.success());
        let mut d = fixture(&dir)?;
        d.program.push_str(" fixed");
        d.commands = ui::fixed_commands();
        let mut original = [0; 512];
        original[..4].copy_from_slice(b"HFIM");
        exercise(d.prepare()?, &original)?;
        original[511] = 0xe1;
        assert_eq!(std::fs::read(dir.join("station.img"))?, original);
        std::fs::write(dir.join("station.img"), [0u8; 512])?;
        assert!(!run(&["fixed", "size"])?.success());
        Ok(())
    }

    #[test]
    fn memory_station_requires_explicit_permission_and_keeps_writes_after_local_undo()
    -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/sources/memoire.py")
            .canonicalize()?;
        for writable in [false, true] {
            let dir = root.path().join(if writable { "rw" } else { "ro" });
            let mut start = Command::new("python3");
            start.arg(&script).arg(&dir).arg("serve");
            if writable {
                start.arg("--write");
            }
            let mut child = start.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
            let mut message = String::new();
            io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut message)?;
            assert!(message.starts_with("Prêt"));
            let mut d = draft(format!(
                "python3 \"{}\" \"{}\"",
                script.display(),
                dir.display()
            ));
            d.commands = ui::fixed_commands();
            let plan = d.prepare()?;
            let mut original = b"HFRM".to_vec();
            original.extend(0..12);
            if writable {
                exercise(plan, &original)?;
            } else {
                let mut doc = plan.load(&mut |_, _| true)?;
                doc.replace(4..5, vec![42], "Test")?;
                let e = plan
                    .publish(doc.saved(), doc.snapshot(), &mut |_, _| true)
                    .unwrap_err();
                assert!(e.to_string().contains("pas annulées"));
                assert_eq!(
                    plan.load(&mut |_, _| true)?.snapshot().slice(0..16)?,
                    original
                );
            }
            drop(child.stdin.take());
            assert!(child.wait()?.success());
            assert!(!dir.join("mesures.sock").exists());
        }
        Ok(())
    }
}
