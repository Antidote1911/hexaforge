use super::*;
use chrono::{DateTime, Utc};
use std::{
    collections::VecDeque,
    io::{ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};

const MAX_ROWS: usize = 512;
const TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct Endpoint {
    pub address: String,
    pub port: String,
    pub payload: Payload,
    pub state: State,
    pub history: History,
    pub error: String,
    pub hex: bool,
    pub follow: bool,
}

impl Default for Endpoint {
    fn default() -> Self {
        Self {
            address: "127.0.0.1".into(),
            port: "0".into(),
            payload: Payload::default(),
            state: State::Idle,
            history: History::default(),
            error: String::new(),
            hex: false,
            follow: true,
        }
    }
}

pub(super) enum State {
    Idle,
    Connecting(Job<TcpStream>),
    Listening(TcpListener),
    Connected(Connection),
}

pub(super) struct Connection {
    stream: TcpStream,
    pub peer: SocketAddr,
    write: Option<Pending>,
}

struct Pending {
    bytes: Vec<u8>,
    sent: usize,
    deadline: Instant,
}

pub(super) struct Message {
    pub number: u64,
    pub time: DateTime<Utc>,
    pub peer: SocketAddr,
    pub outgoing: bool,
    pub data: Vec<u8>,
}

#[derive(Default)]
pub(super) struct History {
    pub rows: VecDeque<Message>,
    pub selected: Option<u64>,
    pub count: u64,
    pub size: usize,
}

impl History {
    pub(super) fn record(&mut self, peer: SocketAddr, outgoing: bool, data: Vec<u8>) {
        self.count += 1;
        self.size += data.len();
        self.rows.push_back(Message {
            number: self.count,
            time: Utc::now(),
            peer,
            outgoing,
            data,
        });
        while self.rows.len() > MAX_ROWS || self.size > MAX_RECEIVE {
            let removed = self.rows.pop_front().unwrap();
            self.size -= removed.data.len();
            if self.selected == Some(removed.number) {
                self.selected = None;
            }
        }
    }
}

fn later(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

impl Endpoint {
    pub(super) fn active(&self) -> bool {
        !matches!(self.state, State::Idle)
    }

    pub(super) fn ready(&self) -> bool {
        matches!(&self.state, State::Connected(c) if c.write.is_none())
    }

    pub(super) fn start(&mut self, server: bool, online: bool) -> io::Result<()> {
        if !online || self.active() {
            return Err(io::Error::other(tr("Connexion indisponible")));
        }
        let ip = self
            .address
            .trim()
            .parse::<IpAddr>()
            .map_err(|_| io::Error::other(tr("Indiquez une adresse IP.")))?
            .to_canonical();
        if server && !ip.is_loopback() {
            return Err(io::Error::other(tr(
                "Le serveur de test écoute uniquement sur la boucle locale.",
            )));
        }
        if ip.is_unspecified()
            || ip.is_multicast()
            || matches!(ip, IpAddr::V4(v) if v.is_broadcast())
        {
            return Err(io::Error::other(tr("Indiquez une adresse IP.")));
        }
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .map_err(|_| io::Error::other(tr("Port de 0 à 65 535 attendu")))?;
        let addr = SocketAddr::new(ip, port);
        self.state = if server {
            let listener = bind_port(addr, TcpListener::bind)?;
            listener.set_nonblocking(true)?;
            State::Listening(listener)
        } else {
            if port == 0 {
                return Err(io::Error::other(tr(
                    "Le port distant doit être supérieur à zéro.",
                )));
            }
            State::Connecting(Job::spawn(move |progress| {
                if !progress(0, 1) {
                    return Err(ErrorKind::Interrupted.into());
                }
                TcpStream::connect_timeout(&addr, TIMEOUT)
            }))
        };
        self.error.clear();
        Ok(())
    }

    pub(super) fn stop(&mut self) {
        if let State::Connected(mut c) = std::mem::replace(&mut self.state, State::Idle)
            && let Some(mut pending) = c.write.take()
        {
            if pending.sent > 0 {
                pending.bytes.truncate(pending.sent);
                pending.bytes.shrink_to_fit();
                self.history.record(c.peer, true, pending.bytes);
            }
            self.error =
                tr("Envoi interrompu. Seuls les octets écrits figurent dans l’historique.").into();
        }
    }

    pub(super) fn send(&mut self) -> io::Result<()> {
        let State::Connected(c) = &mut self.state else {
            return Err(io::Error::other(tr("Connexion indisponible")));
        };
        if c.write.is_some() {
            return Err(io::Error::other(tr("Envoi en cours…")));
        }
        let bytes = self.payload.bytes()?;
        if bytes.is_empty() {
            return Err(io::Error::other(tr("Choisissez entre 1 octet et 1 Mio.")));
        }
        self.error.clear();
        c.write = Some(Pending {
            bytes,
            sent: 0,
            deadline: Instant::now() + TIMEOUT,
        });
        Ok(())
    }

    pub(super) fn poll(&mut self, online: bool) {
        if !online {
            self.stop();
        } else if let Err(e) = self.step() {
            self.stop();
            self.error = e.to_string();
        }
    }

    // Only the connect runs on a worker. Bound the work per UI frame, even
    // when an endless stream is readable or the other side stops reading.
    fn step(&mut self) -> io::Result<()> {
        let stream = match &mut self.state {
            State::Idle => return Ok(()),
            State::Connecting(job) => match job.finished() {
                Some(result) => result?,
                None => return Ok(()),
            },
            State::Listening(listener) => match listener.accept() {
                Ok((stream, _)) => stream,
                Err(e) if later(&e) => return Ok(()),
                Err(e) => return Err(e),
            },
            State::Connected(c) => {
                if c.exchange(&mut self.history)? {
                    self.stop();
                    self.error = tr("Connexion fermée par le correspondant.").into();
                }
                return Ok(());
            }
        };
        stream.set_nonblocking(true)?;
        // A single client per start. No queued send can outlive its peer.
        self.state = State::Connected(Connection {
            peer: stream.peer_addr()?,
            stream,
            write: None,
        });
        Ok(())
    }
}

impl Connection {
    fn exchange(&mut self, history: &mut History) -> io::Result<bool> {
        if let Some(pending) = &mut self.write {
            if Instant::now() >= pending.deadline {
                return Err(io::Error::new(
                    ErrorKind::TimedOut,
                    tr("Délai d’envoi dépassé"),
                ));
            }
            match self.stream.write(&pending.bytes[pending.sent..]) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => {
                    pending.sent += n;
                    if pending.sent == pending.bytes.len() {
                        history.record(self.peer, true, self.write.take().unwrap().bytes);
                    }
                }
                Err(e) if later(&e) => {}
                Err(e) => return Err(e),
            }
        }
        let mut buf = [0; 16 << 10];
        for _ in 0..8 {
            match self.stream.read(&mut buf) {
                Ok(0) => return Ok(true),
                Ok(n) => history.record(self.peer, false, buf[..n].to_vec()),
                Err(e) if later(&e) => break,
                Err(e) => return Err(e),
            }
        }
        Ok(false)
    }
}
