use super::*;
use std::io::{BufRead, BufReader};

fn request(port: u16, msg: Value) -> io::Result<Value> {
    let mut socket = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    socket.set_read_timeout(Some(Duration::from_secs(3)))?;
    let message = msg.to_string();
    let (a, b) = message.as_bytes().split_at(message.len() / 2);
    socket.write_all(a)?;
    socket.write_all(b)?;
    socket.write_all(b"\n")?;
    let mut response = String::new();
    BufReader::new(socket).read_line(&mut response)?;
    Ok(serde_json::from_str(&response)?)
}

fn send(token: &str, code: &str) -> Value {
    json!({"token":token, "endpoint":COMMANDS[1], "data":{"code":code}})
}

#[test]
fn discovery_and_one_pending_proposal_without_overwrite() -> io::Result<()> {
    let s = Service::start()?;
    let connection: Value = serde_json::from_str(&s.connection())?;
    assert_eq!(connection["port"], s.port);
    assert!(connection["token"].as_str() == Some(s.token.as_str()));
    assert_eq!(s.token.len(), 32);
    let response = request(s.port, json!({"token":s.token,"endpoint":COMMANDS[0]}))?;
    assert_eq!(response["data"]["commands"], json!(COMMANDS));
    assert_eq!(response["data"]["manual_review"], true);
    assert_eq!(response["data"]["maximum_code_bytes"], MAX_SOURCE);
    assert!(!response.to_string().contains(&s.token));
    let code = "// été\r\n\tu8 version @ 0;\n";
    assert_eq!(
        request(s.port, send(&s.token, code))?["data"],
        json!({"pending":true,"executed":false})
    );
    assert_eq!(request(s.port, send(&s.token, "autre"))?["status"], "error");
    assert_eq!(s.inbox().pending.take().as_deref(), Some(code));
    assert_eq!(
        request(s.port, send(&s.token, "nouveau"))?["status"],
        "success"
    );
    let inbox = s.inbox();
    assert_eq!(inbox.pending.as_deref(), Some("nouveau"));
    assert_eq!((inbox.requests, inbox.proposals), (4, 2));
    Ok(())
}

#[test]
fn only_authenticated_plain_pattern_text_is_accepted() {
    let shared = Shared::default();
    let token = "session";
    let mut extra = send(token, "u8 version @ 0;");
    extra["execute"] = json!(true);
    for invalid in [
        json!({}),
        send("ancien", "code"),
        json!({"token":token,"endpoint":"open_file","data":{}}),
        json!({"token":token,"endpoint":COMMANDS[0],"data":{"file":"a"}}),
        extra,
        json!({"token":token,"endpoint":COMMANDS[1],"data":{"code":"a","execute":true}}),
        json!({"token":token,"endpoint":COMMANDS[1],"data":{"code":42}}),
        send(token, " \r\n"),
        send(token, "a\0b"),
        send(token, "\u{202e}code"),
        send(token, &"é".repeat(MAX_SOURCE / 2 + 1)),
    ] {
        assert!(handle(invalid.to_string().as_bytes(), token, &shared).is_err());
    }
    assert!(handle(b"{", token, &shared).is_err());
    assert_eq!(shared.lock().unwrap().proposals, 0);
    let large = "é".repeat(MAX_SOURCE / 2);
    assert!(handle(send(token, &large).to_string().as_bytes(), token, &shared).is_ok());
    assert_eq!(
        shared.lock().unwrap().pending.as_deref(),
        Some(large.as_str())
    );
}

#[test]
fn stopping_closing_or_going_offline_revokes_the_previous_session() -> io::Result<()> {
    let mut tool = Tool::default();
    tool.start(true);
    assert!(tool.service.is_none());
    tool.toggle();
    tool.start(false);
    assert!(tool.service.is_none());
    let mut previous = String::new();
    for step in 0..3 {
        tool.start(true);
        let s = tool.service.as_ref().unwrap();
        let port = s.port;
        assert_ne!(s.token, previous);
        assert_eq!(request(port, send(&previous, "refus"))?["status"], "error");
        assert!(s.inbox().pending.is_none());
        assert_eq!(
            request(port, send(&s.token, "attente"))?["status"],
            "success"
        );
        previous = s.token.clone();
        let mut partial = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        partial.write_all(b"{")?;
        match step {
            0 => tool.stop(),
            1 => tool.poll(false),
            _ => tool.toggle(),
        }
        assert!(tool.service.is_none());
        let start = Instant::now();
        while TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok() {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(12));
        }
    }
    Ok(())
}

#[test]
fn preview_pages_preserve_utf8_long_lines_and_line_endings() {
    let text = format!(
        "{}\n{}\r\n{}",
        "☀".repeat(2771),
        "a".repeat(4095),
        "été 🌍\n".repeat(2574)
    );
    let pages = ui::pages(&text);
    assert!(pages.len() > 2);
    assert!(pages.iter().all(|p| !p.is_empty() && p.len() <= 8192));
    assert_eq!(pages.concat(), text);
}
