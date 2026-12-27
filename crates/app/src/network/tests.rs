use super::*;
use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

const WAIT: Duration = Duration::from_secs(5);

fn until(mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < WAIT, "délai de test dépassé");
        thread::sleep(Duration::from_millis(2));
    }
}

fn accept(listener: &TcpListener) -> io::Result<TcpStream> {
    listener.set_nonblocking(true)?;
    let start = Instant::now();
    loop {
        match listener.accept() {
            Ok((socket, _)) => {
                socket.set_nonblocking(false)?;
                socket.set_read_timeout(Some(WAIT))?;
                socket.set_write_timeout(Some(WAIT))?;
                return Ok(socket);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && start.elapsed() < WAIT => {
                thread::sleep(Duration::from_millis(2))
            }
            Err(e) => return Err(e),
        }
    }
}

#[test]
fn captured_selection_stays_on_the_chosen_revision() -> io::Result<()> {
    let mut tab = Tab {
        doc: Document::from_bytes(vec![1, 0, 255, 2], Access::Resizable),
        ..Default::default()
    };
    let mut input = Payload::default();
    assert!(input.capture(&tab, true).is_err());
    tab.cursor.select(1..3);
    input.capture(&tab, true)?;
    tab.cursor.select(0..1);
    tab.doc.replace(1..3, vec![7], "test")?;
    assert_eq!(input.bytes()?, [0, 255]);
    input.capture(&tab, false)?;
    assert_eq!(input.bytes()?, [1, 7, 2]);
    tab.doc = Document::from_bytes(vec![0; MAX_SEND + 1], Access::ReadOnly);
    assert!(input.capture(&tab, false).is_err());
    assert_eq!(input.bytes()?, [1, 7, 2]);
    input.copy = None;
    input.text = "a".repeat(MAX_INPUT + 1);
    assert!(input.bytes().is_err());
    input.text = "café".to_owned();
    assert_eq!(input.bytes()?, "café".as_bytes());
    input.hex = true;
    assert!(input.bytes().is_err());
    input.text = "00 ff".to_owned();
    assert_eq!(input.bytes()?, [0, 255]);
    Ok(())
}

#[test]
fn invalid_http_parameters_do_not_start_a_request_or_echo_credentials() {
    let mut client = http::Client::default();
    for url in [
        "file:///test",
        "http:example.invalid",
        "http://localhost:0",
        "https://example.invalid/#section",
        "https://private:secret@localhost/",
        "https://localhost/\nabc",
    ] {
        client.url = url.into();
        let err = client.start(&Settings::Direct).unwrap_err();
        assert!(!err.to_string().contains("secret"));
        assert!(!client.busy());
    }
    client.url = "https://example.invalid/".into();
    for header in [
        "NoColon",
        "Wrong Name: abc",
        "Content-Length: 8",
        "host: example.invalid",
        "Transfer-Encoding: chunked",
        "X-Test: value\rmore",
        "Connection: close",
    ] {
        client.headers = header.into();
        assert!(client.request().is_err(), "{header}");
    }
    client.headers.clear();
    client.payload.text = "retained".into();
    for method in http::METHODS {
        client.method = method;
        let req = client.request().unwrap();
        assert_eq!(req.body().is_empty(), matches!(*method, "GET" | "HEAD"));
    }
    assert!(client.start(&Settings::Offline).is_err());
    assert!(!client.busy());
}

fn http_roundtrip(client: &mut http::Client, response: &[u8]) -> io::Result<Vec<u8>> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    client.url = format!("http://{}/test?a=1", listener.local_addr()?);
    let len = client.request()?.body().len();
    client.start(&Settings::Direct)?;
    let mut socket = accept(&listener)?;
    let mut request = vec![];
    while !request.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        socket.read_exact(&mut byte)?;
        request.push(byte[0]);
        assert!(request.len() < 2048);
    }
    let body = request.len();
    request.resize(body + len, 0);
    socket.read_exact(&mut request[body..])?;
    socket.write_all(response)?;
    drop(socket);
    until(|| {
        client.poll(true);
        !client.busy()
    });
    Ok(request)
}

#[test]
fn all_http_methods_send_only_the_visible_body() -> io::Result<()> {
    let mut client = http::Client::default();
    client.payload.text = "café".to_owned();
    for &method in http::METHODS {
        client.method = method;
        let request = http_roundtrip(&mut client, b"HTTP/1.1 204 No Content\r\n\r\n")?;
        assert!(request.starts_with(format!("{method} /test?a=1 ").as_bytes()));
        assert_eq!(
            request.ends_with("café".as_bytes()),
            !matches!(method, "GET" | "HEAD")
        );
        assert!(client.reply.as_ref().expect(&client.error).bytes.is_empty());
    }
    Ok(())
}

#[test]
fn http_keeps_method_query_headers_binary_body_and_error_response() -> io::Result<()> {
    let mut client = http::Client::default();
    client.method = "PATCH";
    client.headers = "Content-Type: application/octet-stream\r\nX-Test: a:b".into();
    client.payload.text = "00 ff 03".into();
    client.payload.hex = true;
    let request = http_roundtrip(
        &mut client,
        b"HTTP/1.1 422 Unprocessable Entity\r\nX-Reply: test\r\nContent-Length: 3\r\n\r\n\xff\0x",
    )?;
    assert!(request.starts_with(b"PATCH /test?a=1 HTTP/1.1\r\n"));
    assert!(request.ends_with(b"\r\n\r\n\0\xff\x03"));
    let lower = String::from_utf8_lossy(&request).to_lowercase();
    assert!(lower.contains("x-test: a:b\r\n") && lower.contains("content-length: 3\r\n"));
    let reply = client.reply.as_ref().expect(&client.error);
    assert!(reply.status.contains("422") && reply.headers.contains("x-reply: test"));
    assert_eq!(reply.bytes, [255, 0, b'x']);
    let tab = read_only(reply.status.clone(), &reply.bytes);
    assert!(!tab.doc.capabilities().editable() && tab.doc.capabilities().save_as);
    assert_eq!(tab.doc.snapshot().slice(0..3)?, reply.bytes);
    Ok(())
}

#[test]
fn http_no_redirect_no_partial_result_and_valid_empty_head() -> io::Result<()> {
    let mut client = http::Client::default();
    let req = http_roundtrip(
        &mut client,
        b"HTTP/1.1 302 Found\r\nLocation: /other\r\nContent-Length: 0\r\n\r\n",
    )?;
    assert!(req.starts_with(b"GET "));
    assert!(
        client
            .reply
            .as_ref()
            .expect(&client.error)
            .status
            .contains("302")
    );
    http_roundtrip(
        &mut client,
        b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nx",
    )?;
    assert!(client.reply.is_none() && !client.error.is_empty());
    let mut large = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
        MAX_RECEIVE + 1
    )
    .into_bytes();
    large.resize(large.len() + MAX_RECEIVE + 1, 42);
    http_roundtrip(&mut client, &large)?;
    assert!(client.reply.is_none() && client.error.contains("8 Mio"));
    client.method = "HEAD";
    let req = http_roundtrip(
        &mut client,
        b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n",
    )?;
    assert!(req.starts_with(b"HEAD "));
    assert!(client.reply.as_ref().expect(&client.error).bytes.is_empty());
    Ok(())
}

#[test]
fn going_offline_interrupts_a_live_http_exchange() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let mut client = http::Client::default();
    client.url = format!("http://{}/", listener.local_addr()?);
    client.start(&Settings::Direct)?;
    let mut peer = accept(&listener)?;
    let mut buf = [0; 1024];
    assert!(peer.read(&mut buf)? > 0);
    client.poll(false);
    assert!(!client.busy() && client.reply.is_none());
    let mut rest = vec![];
    match peer.read_to_end(&mut rest) {
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::ConnectionReset => {}
        Err(e) => return Err(e),
    }
    Ok(())
}

fn listen(tool: &mut Tool) -> io::Result<SocketAddr> {
    tool.server.start(true, true)?;
    let tcp::State::Listening(listener) = &tool.server.state else {
        panic!()
    };
    listener.local_addr()
}

#[test]
fn tcp_is_explicit_loopback_only_for_servers_and_releases_the_port() -> io::Result<()> {
    let mut tool = Tool::default();
    tool.toggle();
    assert!(!tool.server.active() && !tool.client.active());
    assert!(tool.server.start(true, false).is_err());
    assert!(tool.client.start(false, true).is_err());
    assert!(tool.client.send().is_err());
    for address in ["0.0.0.0", "::", "::ffff:0.0.0.0", "192.0.2.1", "ff02::1"] {
        tool.server.address = address.into();
        assert!(listen(&mut tool).is_err());
    }
    tool.server.address = "127.0.0.1".into();
    let addr = listen(&mut tool)?;
    assert!(addr.ip().is_loopback() && addr.port() != 0);
    tool.poll(false);
    assert!(!tool.server.active());
    tool.server.port = addr.port().to_string();
    assert_eq!(listen(&mut tool)?, addr);
    tool.toggle();
    assert!(!tool.open && !tool.server.active());
    let again = bind_port(addr, TcpListener::bind)?;
    assert_eq!(again.local_addr()?, addr);
    Ok(())
}

#[test]
fn tcp_moves_binary_data_both_ways_even_on_the_http_page() -> io::Result<()> {
    let mut tool = Tool::default();
    tool.toggle();
    let local = listen(&mut tool)?;
    tool.client.port = local.port().to_string();
    tool.client.start(false, true)?;
    until(|| {
        tool.poll(true);
        tool.client.ready() && tool.server.ready()
    });
    assert!(tool.client.send().is_err());
    let payload: Vec<u8> = (0..=255).cycle().take(MAX_SEND).collect();
    tool.client
        .payload
        .capture(&read_only("test".into(), &payload), false)?;
    tool.client.send()?;
    assert!(tool.client.send().is_err());
    tool.server.payload.text = "reçu".into();
    tool.server.send()?;
    until(|| {
        tool.poll(true);
        let expected = payload.len() + "reçu".len();
        tool.server.history.size == expected && tool.client.history.size == expected
    });
    for (endpoint, client) in [(&tool.client, true), (&tool.server, false)] {
        let bytes = |outgoing| {
            endpoint
                .history
                .rows
                .iter()
                .filter(|row| row.outgoing == outgoing)
                .flat_map(|row| row.data.iter().copied())
                .collect::<Vec<_>>()
        };
        assert_eq!(bytes(client), payload);
        assert_eq!(bytes(!client), "reçu".as_bytes());
    }
    tool.client.stop();
    until(|| {
        tool.poll(true);
        !tool.server.active()
    });
    tool.toggle();
    assert!(tool.client.history.rows.is_empty() && tool.server.history.rows.is_empty());
    assert!(tool.client.payload.copy.is_none());
    Ok(())
}

#[test]
fn going_offline_discards_a_queued_tcp_send_before_any_write() -> io::Result<()> {
    let mut tool = Tool::default();
    let local = listen(&mut tool)?;
    let mut peer = TcpStream::connect(local)?;
    peer.set_read_timeout(Some(WAIT))?;
    until(|| {
        tool.poll(true);
        tool.server.ready()
    });
    tool.server.payload.text = "test".into();
    tool.server.send()?;
    tool.poll(false);
    assert!(!tool.server.active());
    assert!(tool.server.history.rows.is_empty());
    assert_eq!(peer.read(&mut [0; 4])?, 0);
    Ok(())
}

#[test]
fn history_is_bounded_and_eviction_clears_the_selection() {
    let mut history = tcp::History::default();
    let peer = "127.0.0.1:2345".parse().unwrap();
    history.record(peer, false, vec![0]);
    history.selected = Some(1);
    for _ in 0..512 {
        history.record(peer, true, vec![1]);
    }
    assert_eq!(history.rows.len(), 512);
    assert_eq!(history.selected, None);
    for _ in 0..10 {
        history.record(peer, true, vec![0; MAX_SEND]);
    }
    assert_eq!(history.size, MAX_RECEIVE);
    assert_eq!(history.rows.len(), MAX_RECEIVE / MAX_SEND);
}

#[test]
fn a_restart_waits_for_an_inherited_socket_but_never_takes_an_occupied_port() -> io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let addr = listener.local_addr()?;
    let mut tries = 0;
    let mut held = Some(listener);
    let again = bind_port(addr, |a| {
        tries += 1;
        if tries == 3 {
            held = None;
        }
        TcpListener::bind(a)
    })?;
    // Another test may launch a process here and add a genuine retry.
    assert!(tries >= 3);
    assert_eq!(again.local_addr()?, addr);
    let error = bind_port(addr, TcpListener::bind).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
    Ok(())
}
