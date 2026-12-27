use super::*;
#[cfg(unix)]
use std::process::Command;

fn server() -> Endpoint {
    Endpoint {
        host: "station".into(),
        user: "capteur".into(),
        port: "2222".into(),
    }
}

#[test]
fn explicit_hosts_ports_paths_and_offline_mode() {
    let mut tool = Tool {
        endpoint: server(),
        open: true,
        ..Tool::default()
    };
    let request = Action::List(".".into());
    let command = tool.endpoint.command(&request).unwrap();
    let args: Vec<_> = command.get_args().map(|s| s.to_str().unwrap()).collect();
    assert!(args.contains(&"-oBatchMode=yes"));
    assert!(args.contains(&"-oStrictHostKeyChecking=yes"));
    assert!(args.ends_with(&["-l", "capteur", "-p", "2222", "-s", "--", "station", "sftp"]));
    tool.start(request.clone(), false);
    assert!(tool.job.is_none() && !tool.error.is_empty());
    for name in ["", "-x", "user@server", "un nom"] {
        assert!(
            Endpoint {
                host: name.into(),
                ..server()
            }
            .command(&request)
            .is_err()
        );
    }
    for port in ["0", "65536", "auto"] {
        assert!(
            Endpoint {
                port: port.into(),
                ..server()
            }
            .command(&request)
            .is_err()
        );
    }
    assert!(
        Endpoint {
            host: "2001:db8::1".into(),
            ..server()
        }
        .command(&request)
        .is_ok()
    );
    for name in ["", "a\nb", "a\0b", "a\u{202e}b"] {
        assert!(
            server()
                .command(&Action::Open(name.into(), Mode::Direct))
                .is_err()
        );
    }
    assert_eq!(join("/", "a b"), "/a b");
    assert_eq!(parent("/dossier/"), "/");
    assert_eq!(parent("/a/b"), "/a");
    assert_eq!(parent("/"), "/");
    assert!(receive_file(MAX_SIZE + 1, |_| panic!()).is_err());
    tool.toggle();
    assert!(tool.endpoint.host.is_empty());
}

#[cfg(unix)]
fn local_server(dir: &std::path::Path) -> Command {
    let mut cmd = Command::new("/usr/lib/ssh/sftp-server");
    cmd.args(["-e", "-R"]).current_dir(dir);
    cmd
}

#[cfg(unix)]
#[test]
#[ignore = "exige le serveur SFTP local d’OpenSSH, sans connexion SSH"]
fn local_openssh_lists_reads_and_handles_missing_files() -> io::Result<()> {
    use std::{fs, os::unix::fs::symlink};
    let temp = tempfile::tempdir()?;
    let dir = temp.path();
    let big: Vec<_> = (0..(9 << 20) + 17).map(|i| (i % 251) as u8).collect();
    let name = "Échantillon [42] *.bin";
    fs::create_dir(dir.join("lot"))?;
    fs::write(dir.join(name), &big)?;
    fs::write(dir.join("vide"), [])?;
    symlink(name, dir.join("raccourci"))?;
    let transfer = |task| transport::transfer(local_server(dir), task, &mut |_, _| true);
    let Reply::Listed(path, entries) = transfer(Action::List(".".into()))? else {
        panic!()
    };
    assert_eq!(std::path::Path::new(&path), dir.canonicalize()?);
    assert_eq!(entries.len(), 4);
    assert_eq!(entries[0].kind, FileKind::Directory);
    assert_eq!(entries.last().unwrap().kind, FileKind::Link);
    assert!(
        entries
            .iter()
            .any(|e| e.name == name && e.size == Some(big.len() as u64))
    );
    let mut calls = Vec::new();
    let Reply::Loaded(_, data) = transport::transfer(
        local_server(dir),
        Action::Open(join(&path, name), Mode::Browse),
        &mut |n, total| {
            calls.push((n, total));
            true
        },
    )?
    else {
        panic!()
    };
    assert_eq!(data.slice(0..data.len())?, big);
    assert_eq!(calls.last(), Some(&(big.len() as u64, big.len() as u64)));
    let Reply::Loaded(_, empty) = transfer(Action::Open("vide".into(), Mode::Browse))? else {
        panic!()
    };
    assert!(empty.is_empty());
    for key in ["raccourci", "absent", "lot"] {
        assert!(
            transfer(Action::Open(key.into(), Mode::Browse)).is_err(),
            "{key}"
        );
    }
    assert_eq!(fs::read(dir.join(name))?, big);
    Ok(())
}

#[cfg(unix)]
#[test]
fn direct_path_is_a_literal_and_never_part_of_the_command() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let name = "température du mois '07' [1] $.bin";
    let action = Action::Open(name.into(), Mode::Direct);
    let built = server().command(&action)?;
    let script = built.get_args().last().unwrap();
    assert!(!script.to_string_lossy().contains(name));
    let local = || {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(script).current_dir(dir.path());
        cmd
    };
    let bytes = [0, 255, 1, 13, 10];
    std::fs::write(dir.path().join(name), bytes)?;
    let Reply::Loaded(_, snapshot) = transport::transfer(local(), action, &mut |_, _| true)? else {
        panic!()
    };
    assert_eq!(snapshot.slice(0..snapshot.len())?, bytes);
    assert!(
        transport::transfer(
            local(),
            Action::Open("absent".into(), Mode::Direct),
            &mut |_, _| true
        )
        .is_err()
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn stalled_child_can_be_canceled_before_its_first_byte() {
    let mut sleep = Command::new("/bin/sleep");
    sleep.arg("15");
    let start = std::time::Instant::now();
    let mut calls = 0;
    let err = transport::transfer(sleep, Action::List(".".into()), &mut |_, _| {
        calls += 1;
        calls < 3
    })
    .err()
    .unwrap();
    assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    assert!(start.elapsed() < std::time::Duration::from_secs(3));
}
