use super::*;
use hexaforge_core::SourceKind;
use std::fs;

#[test]
fn access_denied_on_open_updates_only_the_selected_device() {
    let task = Job::spawn(|_| Err(io::ErrorKind::PermissionDenied.into()));
    let mut tool = Tool {
        devices: vec![Device::default(), Device::default()],
        open: true,
        inventory: true,
        selected: 1,
        opening: Some(1),
        task: Some(task),
        ..Default::default()
    };
    let ctx = eframe::egui::Context::default();
    let mut message = String::new();
    for _ in 0..200 {
        assert!(tool.finish(&ctx, &mut message).is_none());
        if tool.task.is_none() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(tool.opening.is_none() && tool.show_permissions);
    assert!(!message.is_empty());
    assert!(!tool.devices[0].access.blocked());
    assert_eq!(tool.devices[1].access, inventory::ReadAccess::Denied);
}

#[test]
fn image_ranges_are_relative_to_the_source_and_checked_before_writing() {
    assert_eq!(
        parse_range("0x10", "0b11", 4096, 1 << 20).unwrap(),
        65536..77824
    );
    assert_eq!(parse_range("497", "57", 1, 1024).unwrap(), 497..554);
    for (start, count, unit) in [
        ("1", "0", 1),
        ("2", "1", 512),
        ("0", "3", 512),
        ("0", "1", 0),
        ("0xffffffffffffffff", "1", 1),
        ("0x8000000000000000", "1", 512),
        ("1", "0x8000000000000000", 4096),
    ] {
        assert!(parse_range(start, count, unit, 1024).is_err());
    }
}

#[test]
fn opened_device_is_a_live_tab_with_no_writable_path_or_overridable_access() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("support.img");
    fs::write(&path, [7u8; 8192])?;
    let doc = Document::read_device(fs::File::open(&path)?, 8192, 4096)?;
    let device = Device {
        name: "Démonstration".into(),
        size: 8192,
        log_sec: 4096,
        phy_sec: 4096,
        ..Default::default()
    };
    let task = Job::spawn(move |_| Ok(Finished::Opened(Box::new((device, doc)))));
    let mut tool = Tool {
        open: true,
        task: Some(task),
        ..Default::default()
    };
    let ctx = eframe::egui::Context::default();
    let mut text = String::new();
    let mut tab = (0..200)
        .find_map(|_| {
            std::thread::sleep(Duration::from_millis(2));
            tool.finish(&ctx, &mut text)
        })
        .unwrap();
    assert_eq!(tab.doc.source_kind(), SourceKind::Live);
    assert!(tab.source_path().is_none());
    assert_eq!(tab.title(), "Démonstration");
    crate::grid::LayoutOptions::default().sync(&mut tab);
    assert_eq!(tab.nav.sector_size()?, 4096);
    tab.doc.set_locked(false);
    assert!(!tab.doc.capabilities().editable());
    assert!(tab.doc.save_plan(&path).is_err());
    assert_eq!(tab.doc.snapshot().slice(4000..4110)?, vec![7; 110]);
    let copy = dir.path().join("copie.img");
    tool.write(tab.doc.snapshot().clone(), 0..8192, copy.clone());
    tool.task.take().unwrap().join()?;
    assert_eq!(fs::read(copy)?, fs::read(path)?);
    Ok(())
}

#[test]
fn cli_support_identifier_is_exact_unique_and_never_a_list_index() {
    let a = Device {
        name: "hftest1".into(),
        path: "/dev/hftest1".into(),
        uuid: Some("DEMO-123".into()),
        label: Some("Mesures".into()),
        ..Device::default()
    };
    let b = Device {
        name: "hftest2".into(),
        path: "/dev/hftest2".into(),
        uuid: None,
        ..a.clone()
    };
    let drives = [a.clone(), b];
    for key in ["hftest1", "/dev/hftest1", "UUID=DEMO-123"] {
        assert_eq!(resolve(&drives, key).unwrap(), a);
    }
    for key in [
        "",
        "1",
        "hftest",
        "/dev/hftest3",
        "LABEL=Mesures",
        "UUID=",
        "LABEL=",
    ] {
        assert!(resolve(&drives, key).is_err(), "{key}");
    }
    assert_eq!(resolve(&drives[..1], "LABEL=Mesures").unwrap(), a);
}

#[test]
fn cli_windows_drive_letter_and_disk_number_do_not_mix_partitions() {
    let disk = Device {
        name: "Disk 7".into(),
        kind: "disk".into(),
        path: r"\\.\PhysicalDrive7".into(),
        ..Device::default()
    };
    let part = Device {
        name: "7.1 · F:".into(),
        kind: "part".into(),
        mountpoint: Some("F:\\".into()),
        offset: Some(1024),
        ..disk.clone()
    };
    let drives = [part.clone(), disk.clone()];
    for key in ["f", "F:", "7.1 · F:"] {
        assert_eq!(resolve(&drives, key).unwrap(), part);
    }
    for key in ["7", "Disk 7", &disk.path] {
        assert_eq!(resolve(&drives, key).unwrap(), disk);
    }
    assert!(resolve(&drives, "F::").is_err());
    assert!(resolve(&drives, "0").is_err());
}
