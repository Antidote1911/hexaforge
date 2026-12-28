//! Optional loopback inbox. Its worker cannot see tabs, files or the model
//! runner. Only a user action can promote one pending text into a new tab.
#[cfg(test)]
mod tests;
mod ui;
use crate::{interface::tr, job::Job};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hexaforge_models::language::MAX_SOURCE;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const MAX_FRAME: usize = 2 << 20;
const WAIT: Duration = Duration::from_millis(55);
const COMMANDS: [&str; 2] = ["imhex/capabilities", "pattern_editor/set_code"];

#[derive(Default)]
struct Inbox {
    requests: u64,
    proposals: u64,
    pending: Option<Arc<str>>,
}
type Shared = Arc<Mutex<Inbox>>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    token: String,
    endpoint: String,
    data: Option<Value>,
}

fn handle(bytes: &[u8], token: &str, shared: &Shared) -> Result<Value, &'static str> {
    let msg: Envelope = serde_json::from_slice(bytes).map_err(|_| tr("Requête JSON incorrecte"))?;
    if msg.token != token {
        return Err(tr("Session non autorisée"));
    }
    let mut inbox = shared.lock().map_err(|_| tr("Réception interrompue"))?;
    inbox.requests += 1;
    match msg.endpoint.as_str() {
        "imhex/capabilities" => {
            if msg
                .data
                .is_some_and(|v| !v.as_object().is_some_and(serde_json::Map::is_empty))
            {
                return Err(tr("Aucun paramètre attendu"));
            }
            Ok(
                json!({"build":{"name":"HexaForge","version":env!("CARGO_PKG_VERSION")},
                "commands":COMMANDS, "maximum_code_bytes":MAX_SOURCE,"manual_review":true}),
            )
        }
        "pattern_editor/set_code" => {
            if inbox.pending.is_some() {
                return Err(tr("Un modèle attend déjà une décision"));
            }
            let data = msg
                .data
                .as_ref()
                .and_then(Value::as_object)
                .filter(|m| m.len() == 1)
                .ok_or(tr("Objet data attendu"))?;
            let code = data
                .get("code")
                .and_then(Value::as_str)
                .ok_or(tr("Texte du modèle attendu"))?;
            if code.len() > MAX_SOURCE
                || code.trim().is_empty()
                || code.chars().any(|c| {
                    (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                        || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
                })
            {
                return Err(tr(
                    "Source vide, supérieure à 1 Mio ou caractères de contrôle interdits",
                ));
            }
            inbox.pending = Some(Arc::from(code));
            inbox.proposals += 1;
            Ok(json!({"pending":true,"executed":false}))
        }
        _ => Err(tr("Commande inconnue")),
    }
}

fn receive(
    socket: &mut TcpStream,
    token: &str,
    shared: &Shared,
    active: &mut impl FnMut() -> bool,
) -> io::Result<()> {
    socket.set_nonblocking(false)?;
    socket.set_read_timeout(Some(WAIT))?;
    socket.set_write_timeout(Some(Duration::from_millis(145)))?;
    let start = Instant::now();
    let mut buf = [0; 8192];
    let mut line = Vec::new();
    let result = loop {
        if !active() {
            return Ok(());
        }
        if start.elapsed() > Duration::from_secs(3) {
            break Err(tr("Délai dépassé"));
        }
        let count = match socket.read(&mut buf) {
            Ok(n) => n,
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        };
        let end = buf[..count]
            .iter()
            .position(|&b| b == b'\n')
            .unwrap_or(count);
        if line.len() + end > MAX_FRAME {
            break Err(tr("Message supérieur à 2 Mio"));
        }
        line.extend_from_slice(&buf[..end]);
        if count == 0 || end < count {
            if !active() {
                return Ok(());
            }
            break handle(&line, token, shared);
        }
    };
    let reply = match result {
        Ok(data) => json!({"status":"success","data":data}),
        Err(error) => json!({"status":"error","data":{"error":error}}),
    };
    writeln!(socket, "{reply}")
}

struct Service {
    port: u16,
    token: String,
    shared: Shared,
    job: Job<()>,
}

impl Service {
    fn start() -> io::Result<Self> {
        let mut bytes = [0u8; 24];
        getrandom::fill(&mut bytes)
            .map_err(|_| io::Error::other(tr("Session locale indisponible")))?;
        let token = URL_SAFE_NO_PAD.encode(bytes);
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = socket.local_addr()?.port();
        socket.set_nonblocking(true)?;
        let shared = Shared::default();
        let inbox = shared.clone();
        let secret = token.clone();
        let job = Job::spawn(move |progress| {
            let mut active = || progress(0, 1);
            while active() {
                match socket.accept() {
                    Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                        // One bounded exchange per client. A disconnect affects
                        // only this request, not the listener or pending text.
                        let _ = receive(&mut stream, &secret, &inbox, &mut active);
                    }
                    Ok(_) => (),
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(22))
                    }
                    Err(e) => return Err(e),
                }
            }
            Ok(())
        });
        Ok(Self {
            port,
            token,
            shared,
            job,
        })
    }
    fn connection(&self) -> String {
        json!({"port":self.port,"token":self.token}).to_string()
    }
    fn inbox(&self) -> std::sync::MutexGuard<'_, Inbox> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    service: Option<Service>,
    status: String,
    page: usize,
}

impl Tool {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.stop();
        }
    }
    fn start(&mut self, online: bool) {
        if !online || !self.open || self.service.is_some() {
            return;
        }
        match Service::start() {
            Ok(s) => {
                self.service = Some(s);
                self.status.clear();
                self.page = 0;
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn stop(&mut self) {
        if let Some(service) = self.service.take() {
            service.job.cancel();
            self.status = tr("Interface arrêtée · accès révoqué").into();
        }
        self.page = 0;
    }
    fn poll(&mut self, online: bool) {
        if !online || !self.open {
            self.stop();
            return;
        }
        if let Some(result) = self.service.as_mut().and_then(|s| s.job.finished()) {
            self.service = None;
            self.status = result
                .err()
                .map_or_else(|| tr("Interface arrêtée").into(), |e| e.to_string());
        }
    }
}
