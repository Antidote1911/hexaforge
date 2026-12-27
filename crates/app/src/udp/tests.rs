use super::*;
use std::time::Instant;

fn tool() -> Tool {
    Tool {
        open: true,
        ..Tool::default()
    }
}

#[test]
fn no_implicit_socket_and_no_wildcard_or_external_interface_by_default() {
    let mut t = tool();
    assert!(t.listener.is_none());
    assert!(t.start(false).is_err());
    assert!(t.listener.is_none());
    for name in [
        "localhost",
        "",
        "0.0.0.0",
        "::",
        "::ffff:0.0.0.0",
        "255.255.255.255",
        "224.0.0.5",
        "ff02::1",
    ] {
        t.address = name.into();
        assert!(t.target().is_err(), "{name}");
    }
    t.address = "192.0.2.1".into();
    assert!(t.start(true).unwrap_err().to_string().contains("interface"));
    assert!(t.listener.is_none());
    t.address = "::1".into();
    assert!(t.target().unwrap().ip().is_loopback());
    t.port = "65536".into();
    assert!(t.target().is_err());
}

#[test]
fn loopback_preserves_boundaries_zero_bytes_and_copies_after_close() -> io::Result<()> {
    let mut t = tool();
    t.start(true)?;
    let address = t.listener.as_ref().unwrap().local;
    assert!(address.ip().is_loopback() && address.port() != 0);
    let source = UdpSocket::bind("127.0.0.1:0")?;
    let payloads: &[&[u8]] = &[b"", &[72, 70, 1, 215, 0], &[0xff; 3140]];
    let before = Utc::now();
    for &bytes in payloads {
        source.send_to(bytes, address)?;
    }
    let start = Instant::now();
    while t.history().rows.len() < payloads.len() && start.elapsed() < Duration::from_secs(3) {
        thread::sleep(Duration::from_millis(5));
    }
    t.stop();
    let history = t.history();
    assert_eq!(history.rows.len(), payloads.len());
    for (row, &expected) in history.rows.iter().zip(payloads) {
        assert_eq!(row.peer, source.local_addr()?);
        assert!(row.time >= before);
        assert_eq!(&*row.bytes, expected);
    }
    let tab = history.rows[1].tab();
    t.toggle();
    assert!(!t.open && t.listener.is_none() && t.history().rows.is_empty());
    assert_eq!(tab.doc.snapshot().slice(0..5)?, payloads[1]);
    let caps = tab.doc.capabilities();
    assert!(!caps.editable() && !caps.save && caps.save_as);
    assert!(!tab.doc.dirty() && tab.doc.path().is_none());
    Ok(())
}

#[test]
fn offline_and_close_release_the_port() -> io::Result<()> {
    let mut t = tool();
    t.start(true)?;
    let addr = t.listener.as_ref().unwrap().local;
    t.poll(false);
    assert!(t.listener.is_none());
    t.port = addr.port().to_string();
    t.start(true)?;
    assert_eq!(t.listener.as_ref().unwrap().local, addr);
    t.toggle();
    let next = crate::network::bind_port(addr, UdpSocket::bind)?;
    assert_eq!(next.local_addr()?, addr);
    Ok(())
}

#[test]
fn a_busy_port_is_never_shared_or_replaced_with_another_port() -> io::Result<()> {
    let owner = UdpSocket::bind("127.0.0.1:0")?;
    let mut t = tool();
    t.port = owner.local_addr()?.port().to_string();
    assert_eq!(t.start(true).unwrap_err().kind(), io::ErrorKind::AddrInUse);
    assert!(t.listener.is_none());
    Ok(())
}

#[test]
fn bounded_history_pins_the_selected_message_until_cleared() {
    let mut t = tool();
    let peer = "127.0.0.1:39870".parse().unwrap();
    {
        let mut h = t.store.lock().unwrap();
        h.push(peer, b"pinned");
        t.selected = h.rows.front().cloned();
        for _ in 0..ROWS {
            h.push(peer, &[]);
        }
        assert_eq!(h.rows.len(), ROWS);
        assert_eq!(h.rows[0].number, 2);
        assert_eq!(h.bytes, 0);
        for _ in 0..150 {
            h.push(peer, &[8; 60_000]);
        }
        assert_eq!(h.rows.len(), BYTES / 60_000);
        assert_eq!(h.bytes, h.rows.len() * 60_000);
    }
    assert_eq!(&*t.selected.as_ref().unwrap().bytes, b"pinned");
    t.clear();
    assert_eq!(t.history().received, 0);
    assert!(t.selected.is_none());
}
