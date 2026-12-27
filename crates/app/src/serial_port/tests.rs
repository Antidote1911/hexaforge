use super::*;

fn until(mut ready: impl FnMut() -> bool) {
    let now = Instant::now();
    while !ready() {
        assert!(now.elapsed() < Duration::from_secs(5), "délai série");
        std::thread::sleep(Duration::from_millis(4));
    }
}

#[test]
fn framing_rejects_impossible_stop_lengths() {
    for bits in 5..=8 {
        for stop in [Stop::One, Stop::OneHalf, Stop::Two] {
            let config = Config {
                bits,
                stop,
                ..Config::default()
            };
            assert_eq!(
                config.validate().is_ok(),
                stop == Stop::One || (stop == Stop::OneHalf) == (bits == 5)
            );
        }
    }
    assert!(
        Config {
            rate: 0,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
    assert!(
        Config {
            bits: 9,
            ..Default::default()
        }
        .validate()
        .is_err()
    );
}

#[test]
fn history_joins_fragments_and_keeps_received_bytes_distinct_after_disconnect() -> io::Result<()> {
    let mut log = History::default();
    log.push(false, &[0xc3]);
    log.push(false, &[0xa9, b'\r', b'\n', 0]);
    log.push(true, b"private");
    log.push(false, &[0xfe, 0x03, 0x04, 0x1a]);
    assert_eq!(log.rows.len(), 4);
    assert_eq!(ui::display(&log.rows[0].data), "é⟨CR⟩⟨LF⟩");
    assert_eq!(ui::display(&[3, 4, 26]), "⟨ETX⟩⟨EOT⟩⟨SUB⟩");
    assert_eq!(ui::display(&[0, 0xff, b'A']), "\\0⟨FF⟩A");
    let tab = log.tab().unwrap();
    assert!(tab.doc.path().is_none() && !tab.doc.capabilities().editable());
    log.push(true, &vec![0; BYTES + 1]);
    assert!(log.bytes <= BYTES && log.dropped > 0 && log.tab().is_none());
    log.push(false, &vec![b'\n'; ROWS + 2]);
    assert_eq!(log.rows.len(), ROWS);
    assert_eq!(log.dropped + log.bytes as u64, log.sent + log.received);
    assert_eq!(
        tab.doc.snapshot().slice(0..tab.doc.len())?,
        [0xc3, 0xa9, 13, 10, 0, 254, 3, 4, 26]
    );
    Ok(())
}

#[test]
fn local_echo_controls_and_line_endings_round_trip_then_close() -> io::Result<()> {
    let mut tool = Tool::default();
    tool.toggle();
    assert!(tool.session.is_none());
    tool.start();
    until(|| {
        tool.poll();
        tool.session.as_ref().is_some_and(Session::connected)
    });
    let session = tool.session.as_ref().unwrap();
    tool.message = "été".into();
    tool.ending = "\r\n";
    session.send(tool.message_bytes()?)?;
    tool.message = "48 46 00 FF".into();
    tool.binary_input = true;
    tool.ending = "";
    session.send(tool.message_bytes()?)?;
    tool.message = "GZ".into();
    assert!(tool.message_bytes().is_err());
    for c in [4, 3, 26] {
        session.send(vec![c])?;
    }
    assert!(session.send(vec![0; MAX_SEND + 1]).is_err());
    let bytes = ["été\r\n".as_bytes(), &[72, 70, 0, 255, 4, 3, 26]].concat();
    until(|| tool.history.lock().unwrap().received == bytes.len() as u64);
    tool.toggle();
    until(|| {
        tool.poll();
        tool.session.is_none()
    });
    let log = tool.history.lock().unwrap();
    assert_eq!(log.sent, log.received);
    let tab = log.tab().unwrap();
    assert_eq!(tab.doc.snapshot().slice(0..tab.doc.len())?, bytes);
    Ok(())
}

#[test]
fn a_rejected_port_does_not_replace_the_previous_history() {
    let mut tool = Tool::default();
    tool.config.port = "invalid/not-a-port".into();
    tool.history.lock().unwrap().push(false, b"abc");
    tool.start();
    until(|| {
        tool.poll();
        tool.session.is_none()
    });
    assert_eq!(tool.history.lock().unwrap().received, 3);
    assert!(!tool.status.is_empty());
}

#[test]
fn short_writes_preserve_order_across_a_temporary_stall() -> io::Result<()> {
    struct Short(Vec<u8>);
    impl Read for Short {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::WouldBlock.into())
        }
    }
    impl Write for Short {
        fn write(&mut self, data: &[u8]) -> io::Result<usize> {
            if self.0.len() == 1 {
                self.0.push(0);
                return Err(io::ErrorKind::WouldBlock.into());
            }
            self.0.push(data[0]);
            Ok(1)
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let history = Shared::default();
    let (tx, rx) = mpsc::sync_channel(2);
    tx.send(vec![3, 4]).unwrap();
    tx.send(vec![26, 0]).unwrap();
    let start = Instant::now();
    pump(Some(Short(vec![])), rx, history.clone(), || {
        history.lock().unwrap().sent < 4 && start.elapsed() < Duration::from_secs(1)
    })?;
    let history = history.lock().unwrap();
    assert_eq!(history.rows[0].data, [3, 4, 26, 0]);
    assert!(history.tab().is_none());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn linux_driver_preserves_binary_data_and_restores_the_original_terminal() -> io::Result<()> {
    use rustix::{
        fs,
        pty::{self, OpenptFlags},
        termios,
    };
    let flags = OpenptFlags::RDWR | OpenptFlags::CLOEXEC | OpenptFlags::NOCTTY;
    let mut master = File::from(pty::openpt(flags)?);
    pty::grantpt(&master)?;
    pty::unlockpt(&master)?;
    let slave = File::from(pty::ioctl_tiocgptpeer(&master, flags)?);
    for port in [&master, &slave] {
        fs::fcntl_setfl(port, fs::fcntl_getfl(port)? | fs::OFlags::NONBLOCK)?;
    }
    let initial = termios::tcgetattr(&slave)?;
    let mut device = platform::configure(slave.try_clone()?, &Config::default())?;
    let data = [0, 255, 4, 3, 26, 13, 10, 17, 19];
    let receive = |port: &mut dyn Read| {
        let mut bytes = vec![];
        until(|| {
            let mut chunk = [0; 16];
            match port.read(&mut chunk) {
                Ok(n) => bytes.extend_from_slice(&chunk[..n]),
                Err(e) if transient(&e) => (),
                Err(e) => panic!("{e}"),
            }
            bytes.len() >= data.len()
        });
        assert_eq!(bytes, data);
    };
    master.write_all(&data)?;
    receive(&mut device);
    device.write_all(&data)?;
    receive(&mut master);
    drop(device);
    let restored = termios::tcgetattr(&slave)?;
    assert_eq!(restored.local_modes, initial.local_modes);
    assert_eq!(restored.output_speed(), initial.output_speed());
    assert_eq!(restored.control_modes, initial.control_modes);
    Ok(())
}

#[cfg(windows)]
#[test]
#[ignore = "Réservé au port virtuel créé par le test Wine"]
fn windows_virtual_port_round_trip() -> io::Result<()> {
    let port = std::env::var("HEXAFORGE_TEST_VIRTUAL_COM").expect("Port de test Wine requis");
    assert_eq!(port, "COM247");
    let mut tool = Tool::default();
    tool.config.port = port;
    tool.start();
    until(|| {
        tool.poll();
        tool.session.as_ref().is_none_or(Session::connected)
    });
    let Some(session) = &tool.session else {
        return Err(io::Error::other(tool.status.clone()));
    };
    let bytes = [0, 255, 3, 4, 26, 13, 10, 17, 19];
    session.send(bytes.to_vec())?;
    until(|| {
        tool.poll();
        tool.history.lock().unwrap().received >= bytes.len() as u64 || tool.session.is_none()
    });
    tool.stop();
    until(|| {
        tool.poll();
        tool.session.is_none()
    });
    let log = tool.history.lock().unwrap();
    let tab = log.tab().expect("Réponse simulée");
    assert_eq!(tab.doc.snapshot().slice(0..tab.doc.len())?, bytes);
    assert_eq!(log.sent, log.received);
    Ok(())
}
