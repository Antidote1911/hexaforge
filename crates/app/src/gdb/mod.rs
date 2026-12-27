//! Explicit, read-only register monitoring for a local development target.
//! Only frozen copies enter the editor. They have no connection to the server.
mod protocol;
#[cfg(test)]
mod tests;
mod ui;
use crate::{Tab, interface::tr, job::Job};
use hexaforge_core::{Access, Capabilities, Document, Snapshot, Unavailable};
use protocol::Link;
use std::{
    io,
    net::{SocketAddr, TcpStream},
    time::{Duration, Instant},
};

struct Sample {
    port: u16,
    signal: u8,
    bytes: Vec<Option<u8>>,
    at: chrono::DateTime<chrono::Local>,
}

impl Sample {
    fn freeze(&self) -> io::Result<Tab> {
        let port = self.port;
        let mut data = Snapshot::default();
        for run in self.bytes.chunk_by(|a, b| a.is_some() == b.is_some()) {
            let part = if run[0].is_none() {
                Snapshot::unavailable(Unavailable::ReadError, run.len() as u64)
            } else {
                Snapshot::bytes(run.iter().flatten().copied().collect())
            };
            data = data.concat(&part)?;
        }
        let caps = Capabilities {
            save_as: !data.has_gaps(),
            ..Access::ReadOnly.capabilities()
        };
        Ok(Tab {
            alias: format!(
                "GDB · {port} · {} · {}",
                tr("Copie des registres"),
                self.at.format("%Hh%Mm%Ss")
            ),
            doc: Document::from_source(data, caps)?,
            ..Default::default()
        })
    }
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    port: String,
    link: Option<Link>,
    pending: Option<Job<(Link, Sample)>>,
    last: Option<Sample>,
    previous: Vec<Option<u8>>,
    count: u64,
    auto: bool,
    next: Option<Instant>,
    error: String,
}

impl Tool {
    pub(crate) fn toggle(&mut self) {
        *self = Self {
            open: !self.open,
            ..Default::default()
        };
    }

    fn active(&self) -> bool {
        self.link.is_some() || self.pending.is_some()
    }

    fn stop(&mut self) {
        self.link = None;
        self.pending = None;
        self.auto = false;
        self.next = None;
    }

    fn address(&self) -> io::Result<SocketAddr> {
        let port = self
            .port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|n| *n != 0)
            .ok_or_else(|| io::Error::other(tr("Port attendu entre 1 et 65535")))?;
        Ok(SocketAddr::from(([127, 0, 0, 1], port)))
    }

    fn read(&mut self, online: bool) -> io::Result<()> {
        if !online || self.pending.is_some() {
            return Err(io::Error::other(tr("Connexion indisponible")));
        }
        let addr = self.address()?;
        let link = self.link.take();
        if link.is_none() {
            self.last = None;
            self.previous.clear();
            self.count = 0;
        }
        self.error.clear();
        self.pending = Some(Job::spawn(move |active| {
            let mut link = match link {
                Some(link) => link,
                None => Link::connect(addr)?,
            };
            let sample = link.sample(active)?;
            Ok((link, sample))
        }));
        Ok(())
    }

    fn poll(&mut self, online: bool) {
        if !online {
            self.stop();
            return;
        }
        if let Some(result) = Job::poll(&mut self.pending) {
            match result {
                Ok((link, sample)) => {
                    self.link = Some(link);
                    self.previous = self.last.replace(sample).map_or_else(Vec::new, |s| s.bytes);
                    self.count += 1;
                    self.next = Some(Instant::now() + Duration::from_secs(1));
                }
                Err(e) => {
                    self.stop();
                    self.error = e.to_string();
                }
            }
        }
        if let Some(link) = &self.link
            && self.next.is_some_and(|t| Instant::now() >= t)
        {
            self.next = Some(Instant::now() + Duration::from_secs(1));
            let result = if self.auto {
                self.read(online)
            } else {
                link.check_connection()
            };
            if let Err(e) = result {
                self.stop();
                self.error = e.to_string();
            }
        }
    }
}
