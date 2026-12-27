use super::*;
use std::fs;

fn sample() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("essai.bin");
    fs::write(&path, b"essai").unwrap();
    (dir, path)
}

#[test]
fn confirmation_requires_exact_name_and_cancel_does_not_write() {
    let (_dir, path) = sample();
    drop(Plan::inspect(&path, false).unwrap());
    for name in ["", "essai", "ESSAI.BIN", "essai.bin ", "autre.bin"] {
        let plan = Plan::inspect(&path, true).unwrap();
        assert!(
            plan.confirm(name, &mut |_, _| panic!("premature write"))
                .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), b"essai");
    }
}

#[test]
fn quick_and_verified_erase_only_the_selected_file() {
    for quick in [false, true] {
        for len in [0, 5, 256 * 1024 + 31] {
            let (dir, path) = sample();
            let other = dir.path().join("autre.bin");
            fs::write(&other, b"autre").unwrap();
            fs::write(&path, vec![0xb7; len]).unwrap();
            #[cfg(target_os = "linux")]
            let mut witness = fs::File::open(&path).unwrap();
            let plan = Plan::inspect(&path, quick).unwrap();
            assert_eq!(plan.size, len as u64);
            let mut reports = vec![];
            plan.confirm("essai.bin", &mut |n, total| {
                reports.push((n, total));
                true
            })
            .unwrap();
            let total = (len as u64 * if quick { 1 } else { 2 }).max(1);
            assert_eq!(reports.last(), Some(&(total, total)));
            assert!(reports.windows(2).all(|p| p[0].0 <= p[1].0));
            assert!(!path.try_exists().unwrap());
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
            assert_eq!(fs::read(&other).unwrap(), b"autre");
            #[cfg(target_os = "linux")]
            {
                use std::io::Read;
                let mut data = Vec::new();
                witness.read_to_end(&mut data).unwrap();
                assert_eq!(data, vec![0; len]);
            }
        }
    }
}

#[test]
fn reject_directory_readonly_hardlink_and_missing() {
    let (dir, path) = sample();
    assert!(Plan::inspect(dir.path(), false).is_err());
    assert!(Plan::inspect(&dir.path().join("absent.bin"), false).is_err());
    assert!(Plan::inspect(Path::new("essai.bin"), true).is_err());
    let original = path.metadata().unwrap().permissions();
    let mut locked = original.clone();
    locked.set_readonly(true);
    fs::set_permissions(&path, locked).unwrap();
    assert!(Plan::inspect(&path, false).is_err());
    fs::set_permissions(&path, original).unwrap();
    fs::hard_link(&path, dir.path().join("alias")).unwrap();
    assert!(Plan::inspect(&path, true).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"essai");
}

#[test]
fn prevent_erasing_an_open_document() {
    let (_dir, path) = sample();
    let tab = Tab {
        doc: crate::Document::open(&path).unwrap(),
        ..Tab::default()
    };
    let mut tool = Tool {
        path: path.display().to_string(),
        ..Tool::default()
    };
    tool.review(&[tab]);
    assert!(tool.review.take().unwrap().join().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"essai");
}

#[test]
fn a_new_tab_at_confirmation_blocks_the_job() {
    let (_dir, path) = sample();
    let mut tool = Tool {
        plan: Some(Plan::inspect(&path, true).unwrap()),
        typed: "essai.bin".into(),
        ..Tool::default()
    };
    let image =
        hexaforge_core::records::parse(":0100000001FE\n:00000001FF\n".as_bytes(), 26, |_, _| true)
            .unwrap();
    let tab = Tab::from_image(path.clone(), image);
    tool.confirm(&[tab]);
    assert!(tool.task.take().unwrap().join().is_err());
    assert_eq!(fs::read(&path).unwrap(), b"essai");
}

#[test]
fn a_second_review_cannot_lock_the_same_file() {
    let (_dir, path) = sample();
    let _plan = Plan::inspect(&path, false).unwrap();
    assert!(Plan::inspect(&path, true).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn reject_symlink_and_late_hardlink() {
    let (dir, path) = sample();
    let link = dir.path().join("sym");
    std::os::unix::fs::symlink(&path, &link).unwrap();
    assert!(Plan::inspect(&link, true).is_err());
    let plan = Plan::inspect(&path, false).unwrap();
    fs::hard_link(&path, dir.path().join("other")).unwrap();
    assert!(
        plan.confirm("essai.bin", &mut |_, _| panic!("write to hard link"))
            .is_err()
    );
    assert_eq!(fs::read(&path).unwrap(), b"essai");
}

#[cfg(target_os = "linux")]
#[test]
fn reject_same_length_replacement_before_or_during_overwrite() {
    for during in [false, true] {
        let (dir, path) = sample();
        let other = dir.path().join("original");
        let plan = Plan::inspect(&path, false).unwrap();
        let replace = || {
            fs::rename(&path, &other).unwrap();
            fs::write(&path, b"autre").unwrap();
        };
        if !during {
            replace();
        }
        let result = plan.confirm("essai.bin", &mut |_, _| {
            assert!(during);
            replace();
            true
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), b"autre");
        assert_eq!(
            fs::read(other).unwrap(),
            if during { &[0; 5] } else { b"essai" }
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
fn failed_verification_keeps_the_file() {
    let (_dir, path) = sample();
    let plan = Plan::inspect(&path, false).unwrap();
    let error = plan
        .confirm("essai.bin", &mut |n, total| {
            if n == total / 2 {
                fs::write(&path, b"autre").unwrap();
            }
            true
        })
        .unwrap_err();
    assert!(error.to_string().contains(tr(
        "La relecture a trouvé des octets non nuls. Le fichier est conservé."
    )));
    assert_eq!(fs::read(&path).unwrap(), b"autre");
}
