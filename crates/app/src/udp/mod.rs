//! A receive-only UDP source. Only an explicit start creates a socket.
#[cfg(test)]
mod tests;
mod ui;

use crate::{Tab, interface::tr};
use chrono::{DateTime, Utc};
use hexaforge_core::{Access, Document};
use std::{
    collections::VecDeque,
    io,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const ROWS: usize = 512;
const BYTES: usize = 8 << 20;
const WAIT: Duration = Duration::from_millis(50);

struct Message {
    number: u64,
    time: DateTime<Utc>,
    peer: SocketAddr,
    bytes: Box<[u8]>,
}

impl Message {
    fn tab(&self) -> Tab {
        Tab {
            alias: format!("UDP #{} · {}", self.number, self.peer),
            doc: Document::from_bytes(self.bytes.to_vec(), Access::ReadOnly),
            ..Default::default()
        }
    }
}

#[derive(Default, Clone)]
struct History {
    rows: VecDeque<Arc<Message>>,
    bytes: usize,
    received: u64,
}

impl History {
    fn push(&mut self, peer: SocketAddr, bytes: &[u8]) {
        self.received += 1;
        self.bytes += bytes.len();
        self.rows.push_back(Arc::new(Message {
            number: self.received,
            time: Utc::now(),
            peer,
            bytes: bytes.into(),
        }));
        while self.rows.len() > ROWS || self.bytes > BYTES {
            self.bytes -= self.rows.pop_front().unwrap().bytes.len();
        }
    }
}

struct Listener {
    local: SocketAddr,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<io::Result<()>>>,
}

impl Listener {
    fn bind(local: SocketAddr, store: Arc<Mutex<History>>) -> io::Result<Self> {
        let socket = crate::network::bind_port(local, UdpSocket::bind)?;
        let local = socket.local_addr()?;
        socket.set_read_timeout(Some(WAIT))?;
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let language = crate::interface::Language::current();
        let worker = thread::Builder::new()
            .name("hexaforge-udp".into())
            .spawn(move || {
                let _scope = language.enter();
                let mut buffer = vec![0; 65536];
                while !flag.load(Ordering::Acquire) {
                    match socket.recv_from(&mut buffer) {
                        Ok((n, peer)) => {
                            store
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(peer, &buffer[..n]);
                        }
                        Err(e)
                            if matches!(
                                e.kind(),
                                io::ErrorKind::TimedOut
                                    | io::ErrorKind::WouldBlock
                                    | io::ErrorKind::Interrupted
                            ) => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok(())
            })?;
        Ok(Self {
            local,
            stop,
            worker: Some(worker),
        })
    }

    fn finish(&mut self) -> io::Result<()> {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            worker
                .join()
                .map_err(|_| io::Error::other(tr("Réception UDP interrompue")))??;
        }
        Ok(())
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

pub(crate) struct Tool {
    open: bool,
    address: String,
    port: String,
    allow_lan: bool,
    listener: Option<Listener>,
    store: Arc<Mutex<History>>,
    selected: Option<Arc<Message>>,
    error: String,
    follow: bool,
}

impl Default for Tool {
    fn default() -> Self {
        Self {
            open: false,
            address: "127.0.0.1".into(),
            port: "0".into(),
            allow_lan: false,
            listener: None,
            store: Default::default(),
            selected: None,
            error: String::new(),
            follow: true,
        }
    }
}

impl Tool {
    pub fn toggle(&mut self) {
        if self.open {
            *self = Self::default();
        } else {
            self.open = true;
        }
    }

    fn target(&self) -> io::Result<SocketAddr> {
        let ip = self
            .address
            .trim()
            .parse::<IpAddr>()
            .map_err(|_| io::Error::other(tr("Indiquez une adresse IP locale.")))?
            .to_canonical();
        if ip.is_unspecified()
            || ip.is_multicast()
            || matches!(ip, IpAddr::V4(v) if v.is_broadcast())
        {
            return Err(io::Error::other(tr(
                "Choisissez une interface précise ou l’adresse de bouclage.",
            )));
        }
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .map_err(|_| io::Error::other(tr("Port de 0 à 65 535 attendu")))?;
        Ok(SocketAddr::new(ip, port))
    }

    fn start(&mut self, online: bool) -> io::Result<()> {
        if !self.open || self.listener.is_some() {
            return Ok(());
        }
        if !online {
            return Err(io::Error::other(tr("Services en ligne désactivés")));
        }
        let local = self.target()?;
        if !local.ip().is_loopback() && !self.allow_lan {
            return Err(io::Error::other(tr(
                "Confirmez l’écoute sur cette interface réseau.",
            )));
        }
        let store = Arc::default();
        let listener = Listener::bind(local, Arc::clone(&store))?;
        self.store = store;
        self.listener = Some(listener);
        self.selected = None;
        self.error.clear();
        Ok(())
    }

    fn stop(&mut self) {
        if let Some(mut listener) = self.listener.take()
            && let Err(e) = listener.finish()
        {
            self.error = e.to_string();
        }
        self.allow_lan = false;
    }

    fn poll(&mut self, online: bool) {
        if !online
            || self
                .listener
                .as_ref()
                .and_then(|l| l.worker.as_ref())
                .is_some_and(JoinHandle::is_finished)
        {
            self.stop();
        }
    }

    fn history(&self) -> History {
        self.store.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn clear(&mut self) {
        *self.store.lock().unwrap_or_else(|e| e.into_inner()) = History::default();
        self.selected = None;
    }
}
