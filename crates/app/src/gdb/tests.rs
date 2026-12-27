use super::*;
use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
};

fn request(peer: &mut TcpStream, expected: &[u8], response: &[u8]) -> io::Result<()> {
    let mut packet = vec![0; expected.len()];
    peer.read_exact(&mut packet)?;
    assert_eq!(packet, expected);
    peer.write_all(b"+$")?;
    peer.write_all(response)?;
    let sum = response.iter().fold(0u8, |a, b| a.wrapping_add(*b));
    write!(peer, "#{sum:02x}")?;
    let mut ack = [0];
    peer.read_exact(&mut ack)?;
    assert_eq!(&ack, b"+");
    Ok(())
}

fn wait(tool: &mut Tool) {
    let start = Instant::now();
    while tool.pending.is_some() {
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(2));
        tool.poll(true);
    }
}

#[test]
fn live_reading_reuses_the_connection_and_freezing_keeps_the_chosen_bytes() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let stub = thread::spawn(move || -> io::Result<()> {
        let mut peer = listener.accept()?.0;
        peer.set_read_timeout(Some(Duration::from_secs(4)))?;
        peer.set_nodelay(true)?;
        for data in [b"11220* ".as_slice(), b"ffxx0100"] {
            request(&mut peer, b"$?#3f", b"T05thread:1;")?;
            request(&mut peer, b"$g#67", data)?;
        }
        let mut end = [0];
        assert_eq!(peer.read(&mut end)?, 0);
        Ok(())
    });
    let mut tool = Tool {
        open: true,
        port: port.to_string(),
        ..Default::default()
    };
    assert!(tool.read(false).is_err());
    tool.read(true)?;
    assert!(tool.read(true).is_err());
    wait(&mut tool);
    assert!(tool.error.is_empty(), "{}", tool.error);
    assert_eq!(tool.count, 1);
    let sample = tool.last.as_ref().unwrap();
    assert_eq!(sample.signal, 5);
    assert_eq!(sample.port, port);
    let mut tab = sample.freeze()?;
    assert!(tab.source_path().is_none());
    assert!(tab.doc.capabilities().save_as && !tab.doc.capabilities().save);
    assert!(tab.doc.replace(1..2, vec![42], "Changement").is_err());
    tool.auto = true;
    tool.next = Some(Instant::now());
    tool.poll(true);
    wait(&mut tool);
    assert_eq!(tool.count, 2);
    assert_eq!(tool.previous, [Some(17), Some(34), Some(0), Some(0)]);
    let sparse = tool.last.as_ref().unwrap().freeze()?;
    assert_eq!(sparse.doc.snapshot().slice(0..1)?, [255]);
    assert!(sparse.doc.snapshot().slice(1..2).is_err());
    assert!(!sparse.doc.capabilities().save_as);
    tool.poll(false);
    assert!(!tool.active() && !tool.auto);
    stub.join().unwrap()?;
    assert_eq!(tab.doc.snapshot().slice(0..4)?, [0x11, 0x22, 0, 0]);
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("registres.bin");
    tab.doc
        .export_plan(&path, 0..4)?
        .run(None, false, &mut |_, _| true)?;
    assert_eq!(std::fs::read(path)?, [0x11, 0x22, 0, 0]);
    Ok(())
}

#[test]
fn invalid_reply_is_retried_and_a_target_exit_does_not_replace_the_last_sample() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut tool = Tool {
        port: listener.local_addr()?.port().to_string(),
        ..Default::default()
    };
    let stub = thread::spawn(move || -> io::Result<()> {
        let mut peer = listener.accept()?.0;
        peer.set_read_timeout(Some(Duration::from_secs(4)))?;
        peer.set_nodelay(true)?;
        let mut command = [0; 5];
        peer.read_exact(&mut command)?;
        assert_eq!(&command, b"$?#3f");
        peer.write_all(b"-")?;
        peer.read_exact(&mut command)?;
        assert_eq!(&command, b"$?#3f");
        peer.write_all(b"+$S05#00")?;
        let mut ack = [0];
        peer.read_exact(&mut ack)?;
        assert_eq!(&ack, b"-");
        peer.write_all(b"$S05#b8")?;
        peer.read_exact(&mut ack)?;
        assert_eq!(&ack, b"+");
        request(&mut peer, b"$g#67", b"abcdef")?;
        request(&mut peer, b"$?#3f", b"W00")?;
        Ok(())
    });
    tool.read(true)?;
    wait(&mut tool);
    assert_eq!(tool.count, 1, "{}", tool.error);
    tool.read(true)?;
    wait(&mut tool);
    stub.join().unwrap()?;
    assert!(!tool.active() && !tool.error.is_empty());
    assert_eq!(
        tool.last.unwrap().bytes,
        [Some(0xab), Some(0xcd), Some(0xef)]
    );
    Ok(())
}

#[test]
fn connections_require_a_local_endpoint_and_a_valid_port() {
    for s in ["", "0", "99999", "127.0.0.1:12", "-1"] {
        let tool = Tool {
            port: s.into(),
            ..Default::default()
        };
        assert!(tool.address().is_err());
    }
    assert!(
        matches!(Link::connect("192.0.2.1:1234".parse().unwrap()),Err(e) if e.kind()==io::ErrorKind::PermissionDenied)
    );
}

#[test]
fn a_closed_connection_is_detected_without_polling_the_registers() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut tool = Tool {
        port: listener.local_addr()?.port().to_string(),
        ..Default::default()
    };
    let stub = thread::spawn(move || -> io::Result<()> {
        let mut peer = listener.accept()?.0;
        peer.set_read_timeout(Some(Duration::from_secs(4)))?;
        peer.set_nodelay(true)?;
        request(&mut peer, b"$?#3f", b"S05")?;
        request(&mut peer, b"$g#67", b"00")
    });
    tool.read(true)?;
    wait(&mut tool);
    stub.join().unwrap()?;
    let start = Instant::now();
    while tool.active() {
        assert!(start.elapsed() < Duration::from_secs(2));
        tool.next = Some(Instant::now());
        tool.poll(true);
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(tool.count, 1);
    assert_eq!(tool.last.unwrap().bytes, [Some(0)]);
    assert!(!tool.error.is_empty());
    Ok(())
}
