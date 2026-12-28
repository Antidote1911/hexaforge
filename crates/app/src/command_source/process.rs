//! A single invocation. Read and write concurrently so a provider never has
//! to wait for a full output pipe while we are still sending it input.
use crate::interface::say;
use crate::interface::tr;
use crate::programs::command::{executable, resolve, words};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Debug)]
pub(super) struct Call {
    path: PathBuf,
    resolved: PathBuf,
    args: Vec<String>,
}

impl Call {
    pub fn parse(line: &str, address: bool, size: bool) -> io::Result<Self> {
        let mut words = words(line)?.into_iter();
        let path = resolve(&words.next().unwrap())?;
        let resolved = path.canonicalize()?;
        let args: Vec<_> = words.collect();
        for (marker, required) in [("{address}", address), ("{size}", size)] {
            if args.iter().any(|a| a.contains(marker)) != required {
                return Err(io::Error::other(format!(
                    "{marker} {}",
                    if required { "requis" } else { "inattendu" }
                )));
            }
        }
        if args.iter().any(|a| {
            a.replace("{address}", "")
                .replace("{size}", "")
                .contains(['{', '}'])
        }) {
            return Err(io::Error::other(tr("Paramètre de commande inconnu")));
        }
        Ok(Self {
            path,
            resolved,
            args,
        })
    }

    pub fn preview(&self) -> String {
        let mut result = format!("{:?}", self.path);
        for arg in &self.args {
            result.push_str(&format!(" {arg:?}"));
        }
        result
    }

    pub fn check(&self) -> io::Result<()> {
        if !executable(&self.path) || self.path.canonicalize()? != self.resolved {
            return Err(io::Error::other(tr(
                "L’exécutable a changé. Vérifiez à nouveau la commande.",
            )));
        }
        Ok(())
    }

    pub fn run(
        &self,
        address: u64,
        size: u64,
        input: Vec<u8>,
        limit: usize,
        active: &mut dyn FnMut() -> bool,
    ) -> io::Result<Vec<u8>> {
        self.check()?;
        let cancel = || io::Error::new(io::ErrorKind::Interrupted, tr("Commande annulée"));
        if !active() {
            return Err(cancel());
        }
        let mut child = Command::new(&self.path)
            .args(self.args.iter().map(|a| {
                a.replace("{address}", &address.to_string())
                    .replace("{size}", &size.to_string())
            }))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let result = (|| {
            let mut stdin = child.stdin.take().unwrap();
            let stdout = child.stdout.take().unwrap();
            let deadline = Instant::now() + TIMEOUT;
            let language = crate::interface::Language::current();
            let reader = thread::Builder::new().spawn(move || {
                let _scope = language.enter();
                let mut out = vec![];
                stdout.take(limit as u64 + 1).read_to_end(&mut out)?;
                if out.len() > limit {
                    return Err(io::Error::other(tr("Réponse plus longue que prévu")));
                }
                Ok(out)
            })?;
            let writer = thread::Builder::new().spawn(move || stdin.write_all(&input))?;
            let mut response = None;
            let mut reading = Some(reader);
            loop {
                if !active() {
                    return Err(cancel());
                }
                if Instant::now() >= deadline {
                    return Err(io::Error::new(
                        io::ErrorKind::TimedOut,
                        tr("Commande sans réponse après 12 s"),
                    ));
                }
                if reading.as_ref().is_some_and(|t| t.is_finished()) {
                    response = Some(
                        reading
                            .take()
                            .unwrap()
                            .join()
                            .map_err(|_| io::Error::other(tr("Lecture interrompue")))??,
                    );
                }
                if let Some(status) = child.try_wait()? {
                    if !status.success() {
                        return Err(io::Error::other(
                            say!("Échec de la commande ({status})" => "Command failed ({status})"),
                        ));
                    }
                    if writer.is_finished()
                        && let Some(data) = response
                    {
                        writer
                            .join()
                            .map_err(|_| io::Error::other(tr("Écriture interrompue")))??;
                        return Ok(data);
                    }
                }
                thread::sleep(Duration::from_millis(9));
            }
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }
}
