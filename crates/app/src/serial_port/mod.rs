//! Byte-oriented serial monitor. Enumeration and opening are separate user
//! actions. A loopback never accesses a device, the filesystem or the network.
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;
#[cfg(not(any(target_os = "linux", windows)))]
mod platform {
    use super::*;
    pub fn ports() -> io::Result<Vec<String>> {
        Ok(vec![])
    }
    pub fn open(_: &Config) -> io::Result<File> {
        Err(io::Error::other(tr(
            "Seule la boucle locale est disponible sur cette plateforme",
        )))
    }
}
#[cfg(test)]
mod tests;
mod ui;

use crate::{Tab, interface::tr, job::Job};
use hexaforge_core::{Access, Document};
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, Read, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};

const LOOP: &str = "loop";
const RATES: &[u32] = &[
    110, 150, 300, 600, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600,
];
const ROWS: usize = 4096;
const BYTES: usize = 512 << 10;
const MAX_SEND: usize = 4096;
const IDLE: Duration = Duration::from_millis(12);

#[cfg(any(target_os = "linux", windows))]
struct Device {
    file: File,
    saved: platform::Saved,
}

#[cfg(any(target_os = "linux", windows))]
impl Drop for Device {
    fn drop(&mut self) {
        platform::restore(&self.file, &self.saved);
    }
}

#[cfg(any(target_os = "linux", windows))]
impl Read for Device {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(data)?;
        #[cfg(target_os = "linux")]
        if n == 0 {
            return Err(io::Error::other(tr("Port série déconnecté")));
        }
        Ok(n)
    }
}

#[cfg(any(target_os = "linux", windows))]
impl Write for Device {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.file.write(data)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Parity {
    None,
    Odd,
    Even,
    Mark,
    Space,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    One,
    OneHalf,
    Two,
}

#[derive(Clone)]
struct Config {
    port: String,
    rate: u32,
    bits: u8,
    stop: Stop,
    parity: Parity,
    cts: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            port: LOOP.into(),
            rate: 115200,
            bits: 8,
            stop: Stop::One,
            parity: Parity::None,
            cts: false,
        }
    }
}

impl Config {
    fn validate(&self) -> io::Result<()> {
        if self.port.is_empty() || !RATES.contains(&self.rate) || !(5..=8).contains(&self.bits) {
            return Err(io::Error::other(tr("Configuration série incorrecte")));
        }
        if (self.stop == Stop::OneHalf && self.bits != 5)
            || (self.stop == Stop::Two && self.bits == 5)
        {
            return Err(io::Error::other(tr(
                "Avec 5 bits de données, choisissez 1 ou 1,5 bit d’arrêt. Avec 6 à 8 bits, choisissez 1 ou 2.",
            )));
        }
        Ok(())
    }
}

struct Row {
    output: bool,
    data: Vec<u8>,
}
#[derive(Default)]
struct History {
    rows: VecDeque<Row>,
    bytes: usize,
    sent: u64,
    received: u64,
    dropped: u64,
}

impl History {
    fn push(&mut self, output: bool, mut bytes: &[u8]) {
        if output {
            self.sent += bytes.len() as u64;
        } else {
            self.received += bytes.len() as u64;
        }
        while !bytes.is_empty() {
            if self.rows.back().is_none_or(|r| {
                r.output != output || r.data.len() >= 256 || r.data.last() == Some(&b'\n')
            }) {
                self.rows.push_back(Row {
                    output,
                    data: vec![],
                });
            }
            let row = self.rows.back_mut().unwrap();
            let limit = (256 - row.data.len()).min(bytes.len());
            let n = bytes[..limit]
                .iter()
                .position(|b| *b == b'\n')
                .map_or(limit, |p| p + 1);
            row.data.extend_from_slice(&bytes[..n]);
            self.bytes += n;
            bytes = &bytes[n..];
            while self.bytes > BYTES || self.rows.len() > ROWS {
                let n = self.rows.pop_front().unwrap().data.len();
                self.bytes -= n;
                self.dropped += n as u64;
            }
        }
    }

    fn tab(&self) -> Option<Tab> {
        let data = self
            .rows
            .iter()
            .filter(|r| !r.output)
            .flat_map(|r| r.data.iter().copied())
            .collect::<Vec<_>>();
        (!data.is_empty()).then(|| Tab {
            alias: tr("Réception série").into(),
            doc: Document::from_bytes(data, Access::ReadOnly),
            ..Default::default()
        })
    }
}

type Shared = Arc<Mutex<History>>;

fn transient(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted
    )
}

fn pump(
    mut device: Option<impl Read + Write>,
    outbound: Receiver<Vec<u8>>,
    history: Shared,
    mut active: impl FnMut() -> bool,
) -> io::Result<()> {
    let append = |output, data: &[u8]| {
        history
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(output, data)
    };
    let mut buffer = [0; 4096];
    let mut pending = Vec::new();
    let mut index = 0;
    let mut since = Instant::now();
    while active() {
        let mut idle = true;
        if let Some(io) = &mut device {
            match io.read(&mut buffer) {
                Ok(0) => (),
                Ok(n) => {
                    append(false, &buffer[..n]);
                    idle = false;
                }
                Err(e) if transient(&e) => (),
                Err(e) => return Err(e),
            }
        }
        if index == pending.len() {
            match outbound.try_recv() {
                Ok(message) => {
                    pending = message;
                    index = 0;
                    since = Instant::now();
                }
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                Err(mpsc::TryRecvError::Empty) => (),
            }
        }
        if index < pending.len() && active() {
            let bytes = &pending[index..];
            if let Some(io) = &mut device {
                match io.write(bytes) {
                    Ok(0) => (),
                    Ok(n) => {
                        append(true, &bytes[..n]);
                        index += n;
                        since = Instant::now();
                        idle = false;
                    }
                    Err(e) if transient(&e) => (),
                    Err(e) => return Err(e),
                }
                if index < pending.len() && since.elapsed() >= Duration::from_secs(3) {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        tr("Émission série bloquée. Vérifiez le port et le contrôle CTS."),
                    ));
                }
            } else {
                append(true, bytes);
                append(false, bytes);
                index = pending.len();
            }
        }
        if idle {
            std::thread::sleep(IDLE);
        }
    }
    Ok(())
}

struct Session {
    job: Job<()>,
    new_history: Option<Shared>,
    ready: Arc<AtomicBool>,
    outbound: SyncSender<Vec<u8>>,
}

impl Session {
    fn new(config: Config, history: Shared) -> io::Result<Self> {
        config.validate()?;
        let (outbound, rx) = mpsc::sync_channel(32);
        let ready = Arc::new(AtomicBool::new(false));
        let flag = ready.clone();
        let new_history = Some(history.clone());
        let job = Job::spawn(move |progress| {
            if !progress(0, 1) {
                return Ok(());
            }
            let device = if config.port == LOOP {
                None
            } else {
                Some(platform::open(&config)?)
            };
            flag.store(true, Ordering::Release);
            pump(device, rx, history, || progress(0, 1))
        });
        Ok(Self {
            job,
            ready,
            outbound,
            new_history,
        })
    }
    fn connected(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.job.cancel_requested()
    }
    fn send(&self, bytes: Vec<u8>) -> io::Result<()> {
        if !self.connected() || bytes.is_empty() || bytes.len() > MAX_SEND {
            return Err(io::Error::other(tr("Port fermé ou message hors limites")));
        }
        self.outbound
            .try_send(bytes)
            .map_err(|_| io::Error::other(tr("File d’émission pleine ou port fermé")))
    }
}

pub(crate) struct Tool {
    open: bool,
    config: Config,
    ports: Vec<String>,
    scan: Option<Job<Vec<String>>>,
    session: Option<Session>,
    history: Shared,
    message: String,
    status: String,
    follow: bool,
    hex: bool,
    binary_input: bool,
    ending: &'static str,
}

impl Default for Tool {
    fn default() -> Self {
        Self {
            open: false,
            config: Config::default(),
            ports: vec![],
            scan: None,
            session: None,
            history: Default::default(),
            message: String::new(),
            status: String::new(),
            follow: true,
            hex: false,
            binary_input: false,
            ending: "",
        }
    }
}

impl Drop for Tool {
    fn drop(&mut self) {
        if let Some(session) = self.session.as_mut() {
            session.job.cancel();
            // Let the worker restore the driver's settings before process exit.
            // A driver stuck opening a device must not hang application shutdown.
            let start = Instant::now();
            while start.elapsed() < Duration::from_millis(450) && session.job.finished().is_none() {
                std::thread::sleep(Duration::from_millis(4));
            }
        }
    }
}

impl Tool {
    pub fn toggle(&mut self) {
        self.open = !self.open;
        if !self.open {
            self.stop();
            self.scan = None;
        }
    }
    fn stop(&mut self) {
        if let Some(session) = &self.session {
            session.job.cancel();
        }
    }
    fn start(&mut self) {
        if self.session.is_some() {
            return;
        }
        let history = Shared::default();
        match Session::new(self.config.clone(), history) {
            Ok(session) => {
                self.status.clear();
                self.session = Some(session);
            }
            Err(e) => self.status = e.to_string(),
        }
    }
    fn poll(&mut self) {
        if let Some(session) = &mut self.session
            && session.ready.load(Ordering::Acquire)
            && let Some(history) = session.new_history.take()
        {
            self.history = history;
        }
        if let Some(result) = Job::poll(&mut self.scan) {
            match result {
                Ok(ports) => {
                    self.status = format!("{} · {}", tr("Ports détectés"), ports.len());
                    self.ports = ports;
                }
                Err(e) => self.status = e.to_string(),
            }
        }
        if let Some(result) = self.session.as_mut().and_then(|s| s.job.finished()) {
            self.session = None;
            self.status = result
                .err()
                .map_or_else(|| tr("Port fermé").into(), |e| e.to_string());
        }
    }
}
