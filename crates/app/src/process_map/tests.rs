use super::*;
use hexaforge_core::Cell;
use std::fs;

const STATION: &[u8] = include_bytes!("../../../../examples/sources/station.hfproc");

fn sample() -> Capture {
    decode(
        Process::Capture("station.hfproc".into()),
        STATION,
        &mut |_, _| true,
    )
    .unwrap()
}

fn message(header: &serde_json::Value, payload: &[u8]) -> Vec<u8> {
    let mut bytes = serde_json::to_vec(header).unwrap();
    bytes.push(b'\n');
    bytes.extend_from_slice(payload);
    bytes
}

#[test]
fn station_keeps_holes_permissions_and_addresses_separate() -> io::Result<()> {
    let capture = sample();
    let map = &capture.map;
    assert_eq!((map.pid(), map.count(), map.readable()), (4102, 6, 59));
    assert_eq!(map.translate(0x100002000, false), Some(0x2b));
    assert_eq!(map.translate(0x39, true), Some(0x10000200e));
    assert_eq!(map.translate(0x3a, true), None);
    assert_eq!(map.translate(0x10000200f, false), None);
    assert_eq!(map.translate(0x401000 - 1, false), None);
    assert_eq!(map.translate(88, true), None);
    let mut tab = capture.tab();
    assert_eq!(tab.doc.len(), 88);
    assert!(tab.source_path().is_none() && !tab.doc.can_lock());
    assert_eq!(tab.doc.snapshot().slice(43..58)?, b"21.5\n20.8\n19.4\n");
    for (pos, reason) in [
        (23, Unavailable::Gap),
        (59, Unavailable::Denied),
        (76, Unavailable::ReadError),
    ] {
        assert_eq!(
            tab.doc.snapshot().inspect(pos..pos + 1)?,
            [Cell::Unavailable(reason)]
        );
        assert!(tab.doc.snapshot().slice(pos..pos + 1).is_err());
    }
    tab.doc.set_locked(false);
    assert!(tab.doc.replace(43..44, vec![0], "Écriture").is_err());
    assert!(tab.doc.save_plan("station.bin").is_err());
    assert!(!tab.doc.dirty() && !tab.doc.capabilities().editable());
    Ok(())
}

#[test]
fn contiguous_regions_remain_adjacent_and_zero_is_data() -> io::Result<()> {
    let h = serde_json::json!({"format":FORMAT,"pid":1,"name":"A","system":"test","architecture":"x86_64","regions":[
        {"address":0,"size":1,"rights":"r--","kind":"module","state":"data","name":"zero"},
        {"address":1,"size":2,"rights":"rw-","kind":"heap","state":"data","name":"other"}
    ]});
    let c = decode(Process::Pid(1), &message(&h, &[0, 1, 2]), &mut |_, _| true)?;
    assert_eq!(c.doc.snapshot().slice(0..3)?, [0, 1, 2]);
    assert_eq!(c.map.translate(1, true), Some(1));
    assert!(!c.doc.capabilities().save_as);
    Ok(())
}

#[test]
fn range_is_inclusive_and_clipped_in_both_coordinate_systems() -> io::Result<()> {
    let c = sample();
    let mut f = Filter {
        kind: Some(Kind::Heap),
        module: "CAPT".into(),
        ..Default::default()
    };
    assert_eq!(f.pieces(&c.map)?.len(), 2);
    f.readable = true;
    f.start = "0x100002001".into();
    f.end = "0x100002004".into();
    let want = [Piece {
        index: 2,
        local: 44..48,
        address: 0x100002001,
    }];
    assert_eq!(f.pieces(&c.map)?, want);
    f.local = true;
    f.start = "44".into();
    f.end = "47".into();
    assert_eq!(f.pieces(&c.map)?, want);
    f.end = "43".into();
    assert!(f.pieces(&c.map).is_err());
    f.end = "invalid".into();
    assert!(f.pieces(&c.map).is_err());
    f.start = "0".into();
    f.end = "42".into();
    assert!(f.pieces(&c.map)?.is_empty());
    Ok(())
}

#[test]
fn exports_keep_only_readable_intersections_and_never_fill_gaps() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let c = sample();
    let rows = Filter {
        start: "0x100002001".into(),
        end: "0x7fff0000fe00".into(),
        ..Default::default()
    }
    .pieces(&c.map)?;
    assert_eq!(rows.len(), 4);
    let raw = dir.path().join("data.bin");
    let file = dir.path().join("data.hfproc");
    for (path, flat) in [(&raw, true), (&file, false)] {
        assert_eq!(
            export(&c.map, c.doc.snapshot(), &rows, path, flat, &mut |_, _| {
                true
            })?,
            15
        );
        assert!(
            export(&c.map, c.doc.snapshot(), &rows, path, flat, &mut |_, _| {
                true
            })
            .is_err()
        );
    }
    assert_eq!(fs::read(raw)?, b"1.5\n20.8\n19.4\nO");
    let copy = transport::load(Process::Capture(file), &mut |_, _| true)?;
    assert_eq!(copy.map.count(), 2);
    assert_eq!(copy.map.readable(), 15);
    assert_eq!(copy.map.translate(0, true), Some(0x100002001));
    assert_eq!(copy.map.translate(15, true), Some(0x7fff0000fe00));
    assert_eq!(copy.doc.snapshot().slice(15..16)?, b"O");
    assert_eq!(copy.map.header.regions[0].module, "capteur");
    let empty = dir.path().join("empty.bin");
    assert!(
        export(
            &c.map,
            c.doc.snapshot(),
            &rows[1..3],
            &empty,
            true,
            &mut |_, _| true
        )
        .is_err()
    );
    assert!(!empty.exists());
    assert!(
        export(
            &c.map,
            c.doc.snapshot(),
            &rows,
            &empty,
            true,
            &mut |n, _| n == 0
        )
        .is_err()
    );
    assert_eq!(dir.path().read_dir()?.count(), 2);
    Ok(())
}

#[test]
fn malformed_snapshots_fail_before_an_editor_document_exists() {
    use serde_json::{Value, json};
    let newline = STATION.iter().position(|&b| b == b'\n').unwrap();
    let h: Value = serde_json::from_slice(&STATION[..newline]).unwrap();
    let payload = &STATION[newline + 1..];
    let rejected =
        |value: &[u8]| assert!(decode(Process::Pid(4102), value, &mut |_, _| true).is_err());
    for (pointer, value) in [
        ("/format", json!("unknown")),
        ("/pid", json!(0)),
        ("/pid", json!(4103)),
        ("/name", json!("bad\nname")),
        ("/regions", json!([])),
        ("/regions/1/address", json!(0)),
        ("/regions/0/size", json!(0)),
        ("/regions/5/address", json!(u64::MAX)),
        ("/regions/2/rights", json!("---")),
        ("/regions/0/rights", json!("rwx+")),
        ("/regions/1/state", json!("denied")),
        ("/regions/5/size", json!(MAX_LOCAL)),
        ("/regions/5/size", json!(PAYLOAD)),
    ] {
        let mut bad = h.clone();
        *bad.pointer_mut(pointer).unwrap() = value;
        rejected(&message(&bad, payload));
    }
    rejected(&STATION[..STATION.len() - 1]);
    rejected(&[STATION, b"X"].concat());
    rejected(&vec![b'a'; HEADER + 2]);
    assert!(decode(Process::Pid(4102), STATION, &mut |_, _| false).is_err());
}

#[cfg(target_os = "linux")]
#[test]
fn cooperative_socket_checks_owner_directory_and_pid_before_sending() -> io::Result<()> {
    use std::{
        io::Read,
        os::unix::{fs::PermissionsExt, net::UnixListener},
    };
    let dir = tempfile::tempdir()?;
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
    let pid = std::process::id();
    let path = dir.path().join(format!("{pid}.sock"));
    let socket = UnixListener::bind(&path)?;
    let server = std::thread::spawn(move || -> io::Result<()> {
        let (mut client, _) = socket.accept()?;
        let mut request = String::new();
        client.read_to_string(&mut request)?;
        assert_eq!(request, "HFPROC 1\n");
        client.write_all(STATION)
    });
    let bytes = transport::request(dir.path(), pid, &mut |_, _| true)?;
    server.join().unwrap()?;
    assert_eq!(bytes, STATION);
    let other = pid + 1;
    let fake = UnixListener::bind(dir.path().join(format!("{other}.sock")))?;
    let err = transport::request(dir.path(), other, &mut |_, _| true).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
    let (mut client, _) = fake.accept()?;
    assert_eq!(client.read(&mut [0; 16])?, 0);
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755))?;
    assert_eq!(
        transport::request(dir.path(), pid, &mut |_, _| true)
            .unwrap_err()
            .kind(),
        io::ErrorKind::PermissionDenied
    );
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn name_lookup_requires_a_published_local_alias_and_matching_header() -> io::Result<()> {
    use std::{
        io::Read,
        os::unix::{
            fs::{PermissionsExt, symlink},
            net::UnixListener,
        },
    };
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
    let pid = std::process::id();
    let socket = format!("{pid}.sock");
    let listener = UnixListener::bind(dir.join(&socket))?;
    symlink(&socket, dir.join("name-Station 01"))?;
    symlink(&socket, dir.join("name-other"))?;
    symlink("../other/123.sock", dir.join("name-invalid"))?;
    let server = std::thread::spawn(move || -> io::Result<()> {
        for _ in 0..2 {
            let (mut client, _) = listener.accept()?;
            let mut request = String::new();
            client.read_to_string(&mut request)?;
            assert_eq!(request, "HFPROC 1\n");
            let body = std::str::from_utf8(STATION)
                .unwrap()
                .replacen("4102", &pid.to_string(), 1);
            client.write_all(body.as_bytes())?;
        }
        Ok(())
    });
    let by_name = |s: &str| transport::from_dir(dir, Process::Name(s.into()), &mut |_, _| true);
    assert_eq!(by_name("Station 01")?.map.pid(), pid);
    assert!(by_name("other").is_err());
    assert!(by_name("invalid").is_err());
    assert!(by_name("../other").is_err());
    assert!(by_name("absent").is_err());
    server.join().unwrap()
}
