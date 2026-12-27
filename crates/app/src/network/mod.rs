//! Manual HTTP exchanges and two independent TCP endpoints for loopback tests.
mod http;
mod tcp;
#[cfg(test)]
mod tests;
mod ui;

use crate::{Tab, interface::tr, job::Job, services::Settings, transfer::format::Format};
use hexaforge_core::{Access, Document};
use std::io;

const MAX_SEND: usize = 1 << 20;
const MAX_RECEIVE: usize = 8 << 20;
const MAX_INPUT: usize = 64 << 10;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Page {
    #[default]
    Http,
    Client,
    Server,
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    page: Page,
    http: http::Client,
    client: tcp::Endpoint,
    server: tcp::Endpoint,
}

impl Tool {
    pub fn toggle(&mut self) {
        *self = Self {
            open: !self.open,
            ..Default::default()
        };
    }

    fn poll(&mut self, online: bool) {
        self.http.poll(online);
        self.client.poll(online);
        self.server.poll(online);
    }
}

#[derive(Default)]
struct Payload {
    text: String,
    hex: bool,
    copy: Option<CopySource>,
}

struct CopySource {
    label: String,
    bytes: Vec<u8>,
}

impl Payload {
    // Capture the exact revision and range the user picked. A later tab
    // change or selection move must never redirect an outgoing message.
    fn capture(&mut self, tab: &Tab, selection: bool) -> io::Result<()> {
        let range = if selection {
            tab.cursor
                .selection(tab.doc.len())
                .ok_or_else(|| io::Error::other(tr("Sélection vide")))?
        } else {
            0..tab.doc.len()
        };
        if range.is_empty() || range.end - range.start > MAX_SEND as u64 {
            return Err(io::Error::other(tr("Choisissez entre 1 octet et 1 Mio.")));
        }
        let label = format!(
            "{} · 0x{:X} · {} {}",
            tab.title(),
            range.start,
            range.end - range.start,
            tr("octets")
        );
        self.copy = Some(CopySource {
            label,
            bytes: tab.doc.snapshot().slice(range)?,
        });
        Ok(())
    }

    fn bytes(&self) -> io::Result<Vec<u8>> {
        let bytes = if let Some(copy) = &self.copy {
            copy.bytes.clone()
        } else if self.text.len() > MAX_INPUT {
            return Err(io::Error::other(tr("Saisie limitée à 64 Kio.")));
        } else if self.hex && !self.text.is_empty() {
            Format::Hex.decode(&self.text)?
        } else {
            self.text.as_bytes().to_vec()
        };
        if bytes.len() > MAX_SEND {
            return Err(io::Error::other(tr("Envoi limité à 1 Mio.")));
        }
        Ok(bytes)
    }
}

fn read_only(alias: String, data: &[u8]) -> Tab {
    Tab {
        alias,
        doc: Document::from_bytes(data.to_vec(), Access::ReadOnly),
        ..Default::default()
    }
}

/// On an immediate restart a concurrent process launch can briefly keep the
/// previous socket alive until exec closes inherited descriptors. Retry only
/// the requested port, never enable address sharing or fall back to another.
pub(crate) fn bind_port<T>(
    local: std::net::SocketAddr,
    mut bind: impl FnMut(std::net::SocketAddr) -> io::Result<T>,
) -> io::Result<T> {
    let mut result = bind(local);
    for delay in [1, 2, 4, 8, 16] {
        if local.port() == 0 || !matches!(&result, Err(e) if e.kind() == io::ErrorKind::AddrInUse) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(delay));
        result = bind(local);
    }
    result
}
