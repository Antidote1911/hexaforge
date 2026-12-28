use super::*;
use crate::interface::tr;
use crate::programs::command::{hidden, resolve};
use hexaforge_core::checksum::{self, Algorithm};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, ExitStatus, Stdio},
    sync::{
        Arc, Mutex,
        mpsc::{self, SyncSender},
    },
    thread,
    time::{Duration, Instant},
};

const TAIL: usize = 64 << 10;
const MAX_INPUT_LINE: usize = 4096;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Review {
    pub dll: PathBuf,
    pub runtime: PathBuf,
    pub digest: String,
    config: String,
    dependencies: Option<String>,
    pub background: bool,
}

fn stamp(path: &Path, limit: u64) -> io::Result<String> {
    let metadata = path.symlink_metadata()?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > limit {
        return Err(invalid(tr(
            "Fichier .NET absent, vide, lié ou trop volumineux.",
        )));
    }
    let mut bytes = Vec::new();
    File::open(path)?.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != metadata.len() {
        return Err(invalid(tr("Le fichier a changé pendant la lecture.")));
    }
    let source = Snapshot::bytes(bytes);
    let sum = checksum::calculate(
        &source,
        0..source.len(),
        &[],
        &[Algorithm::Sha256],
        &mut |_, _| true,
    )?;
    Ok(sum.values[0].format(false))
}

impl Review {
    pub fn inspect(path: &Path, background: bool) -> io::Result<Self> {
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("dll"))
            || !path.symlink_metadata()?.is_file()
        {
            return Err(invalid(
                "Sélectionnez un programme console .NET au format .dll.",
            ));
        }
        let dll = path.canonicalize()?;
        if dll.to_str().is_none_or(|s| s.chars().any(hidden)) {
            return Err(invalid("Chemin de programme illisible."));
        }
        let digest = stamp(&dll, 32 << 20)?;
        let config = stamp(&dll.with_extension("runtimeconfig.json"), 1 << 20)
            .map_err(|e| io::Error::other(format!("runtimeconfig.json · {e}")))?;
        let deps = dll.with_extension("deps.json");
        let dependencies = match deps.symlink_metadata() {
            Ok(_) => Some(stamp(&deps, 4 << 20)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(e),
        };
        let runtime = resolve("dotnet")
            .and_then(|p| p.canonicalize())
            .map_err(|_| invalid("Exécutable dotnet introuvable."))?;
        Ok(Self {
            dll,
            runtime,
            digest,
            config,
            dependencies,
            background,
        })
    }

    fn start(&self, active: impl FnOnce() -> bool) -> io::Result<Child> {
        if Self::inspect(&self.dll, self.background)? != *self {
            return Err(invalid(
                "Le programme ou sa configuration a changé. Vérifiez à nouveau les fichiers.",
            ));
        }
        let mut command = Command::new(&self.runtime);
        command
            .arg("exec")
            .arg(&self.dll)
            .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("DOTNET_NOLOGO", "1")
            .current_dir(self.dll.parent().unwrap())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if self.background {
            command.arg("--background").stdin(Stdio::null());
        } else {
            command.stdin(Stdio::piped());
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        if !active() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Script arrêté").to_owned(),
            ));
        }
        command.spawn()
    }
}

#[derive(Default)]
pub(super) struct Log {
    bytes: VecDeque<u8>,
    truncated: bool,
}

impl Log {
    fn append(&mut self, chunk: &[u8]) {
        let cut = (self.bytes.len() + chunk.len()).saturating_sub(TAIL);
        self.truncated |= cut > 0;
        self.bytes.drain(..cut.min(self.bytes.len()));
        self.bytes
            .extend(&chunk[chunk.len().saturating_sub(TAIL)..]);
    }
    pub fn text(&mut self) -> String {
        let mut s = if self.truncated {
            String::from("…\n")
        } else {
            String::new()
        };
        s.extend(
            String::from_utf8_lossy(self.bytes.make_contiguous())
                .chars()
                .map(|c| {
                    if hidden(c) && !matches!(c, '\n' | '\t' | '\r') {
                        '�'
                    } else {
                        c
                    }
                }),
        );
        s
    }
}

type Shared = Arc<Mutex<Log>>;

fn read(
    mut pipe: impl Read + Send + 'static,
    output: Shared,
) -> io::Result<thread::JoinHandle<()>> {
    thread::Builder::new().spawn(move || {
        let mut bytes = [0; 4096];
        loop {
            match pipe.read(&mut bytes) {
                Ok(0) => break,
                Ok(n) => output
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .append(&bytes[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    })
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn run(
    review: Review,
    lines: mpsc::Receiver<String>,
    out: Shared,
    err: Shared,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<ExitStatus> {
    let canceled = || io::Error::new(io::ErrorKind::Interrupted, tr("Script arrêté").to_owned());
    if !progress(0, 1) {
        return Err(canceled());
    }
    let mut running = Running(review.start(|| progress(0, 1))?);
    let child = &mut running.0;
    let stdout = read(child.stdout.take().unwrap(), out)?;
    let stderr = read(child.stderr.take().unwrap(), err)?;
    if let Some(mut input) = child.stdin.take() {
        thread::Builder::new().spawn(move || {
            for line in lines {
                if writeln!(input, "{line}")
                    .and_then(|_| input.flush())
                    .is_err()
                {
                    break;
                }
            }
        })?;
    }
    let result = loop {
        if !progress(0, 1) {
            return Err(canceled());
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        thread::sleep(Duration::from_millis(28));
    };
    // A child of the script may still own a pipe after the main process exits.
    let deadline = Instant::now() + Duration::from_millis(350);
    while (!stdout.is_finished() || !stderr.is_finished()) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(5));
    }
    Ok(result)
}

#[derive(Default)]
pub(super) struct Loader {
    pub path: String,
    pub background: bool,
    pub inspection: Option<Job<Review>>,
    pub review: Option<Review>,
    pub task: Option<Job<ExitStatus>>,
    pub output: Shared,
    pub errors: Shared,
    pub input: String,
    pub sender: Option<SyncSender<String>>,
    pub notice: String,
    pub error: String,
}

impl Drop for Loader {
    fn drop(&mut self) {
        self.sender = None;
        if let Some(job) = self.task.take() {
            job.cancel();
            let _ = job.join();
        }
    }
}

impl Loader {
    pub fn close(&mut self) {
        self.review = None;
        self.inspection = None;
        if !self.background {
            self.stop();
        }
    }

    pub fn stop(&mut self) {
        self.sender = None;
        self.input.clear();
        if let Some(task) = &self.task {
            task.cancel();
        }
    }

    pub fn poll(&mut self) {
        if let Some(result) = Job::poll(&mut self.inspection) {
            match result {
                Ok(review) => self.review = Some(review),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(result) = Job::poll(&mut self.task) {
            self.sender = None;
            self.notice.clear();
            self.input.clear();
            match result {
                Ok(status) if status.success() => self.notice = tr("Script terminé").into(),
                Ok(status) => self.error = format!("{} · {status}", tr("Le script a échoué")),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => self.notice = e.to_string(),
                Err(e) => self.error = e.to_string(),
            }
        }
    }

    pub fn inspect(&mut self) {
        if self.task.is_some() || self.inspection.is_some() {
            return;
        }
        self.review = None;
        self.notice.clear();
        self.error.clear();
        let path = PathBuf::from(&self.path);
        let background = self.background;
        self.inspection = Some(Job::spawn(move |_| Review::inspect(&path, background)));
    }

    pub fn launch(&mut self) {
        if self.task.is_some() {
            return;
        }
        let Some(review) = self.review.take() else {
            return;
        };
        let (sender, lines) = mpsc::sync_channel(16);
        self.background = review.background;
        self.sender = (!self.background).then_some(sender);
        self.input.clear();
        self.output = Shared::default();
        self.errors = Shared::default();
        self.error.clear();
        self.notice = tr(if self.background {
            "Script en arrière-plan"
        } else {
            "Session interactive"
        })
        .into();
        let output = self.output.clone();
        let errors = self.errors.clone();
        self.task = Some(Job::named(tr("Script .NET"), move |progress| {
            run(review, lines, output, errors, progress)
        }));
    }

    pub fn send(&mut self) -> io::Result<()> {
        if self.input.len() > MAX_INPUT_LINE || self.input.chars().any(hidden) {
            return Err(invalid(
                "Saisissez une seule ligne de 4 096 octets au maximum.",
            ));
        }
        let sender = self
            .sender
            .as_ref()
            .ok_or_else(|| invalid("Entrée fermée"))?;
        sender
            .try_send(self.input.clone())
            .map_err(|_| invalid("Entrée indisponible ou file pleine."))?;
        self.input.clear();
        self.error.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_logs_keep_the_last_bytes_and_reassemble_utf8() {
        let mut log = Log::default();
        for b in "température".as_bytes() {
            log.append(&[*b]);
        }
        assert_eq!(log.text(), "température");
        log.append(&vec![b'a'; TAIL + 42]);
        log.append(b"fin");
        assert_eq!(log.bytes.len(), TAIL);
        assert!(log.text().starts_with("…\n"));
        assert!(log.text().ends_with("fin"));
    }

    fn wait(loader: &mut Loader, ready: impl Fn(&Loader) -> bool) {
        let start = Instant::now();
        loop {
            loader.poll();
            if ready(loader) {
                return;
            }
            assert!(
                start.elapsed() < Duration::from_secs(12),
                "{} · {}",
                loader.notice,
                loader.error
            );
            thread::sleep(Duration::from_millis(16));
        }
    }

    fn sample() -> PathBuf {
        std::env::var_os("HEXAFORGE_TEST_DOTNET")
            .map(PathBuf::from)
            .expect("Chemin de Station.dll requis")
    }

    #[test]
    #[ignore = "Nécessite le programme local examples/dotnet/Station.csproj compilé"]
    fn console_input_diagnostics_eof_and_close() -> io::Result<()> {
        let mut l = Loader::default();
        l.path = sample().display().to_string();
        l.inspect();
        wait(&mut l, |l| l.inspection.is_none());
        assert!(l.review.is_some() && l.task.is_none());
        l.launch();
        for line in ["215", "abc", "-54"] {
            l.input = line.into();
            l.send()?;
        }
        l.sender = None;
        wait(&mut l, |l| l.task.is_none());
        assert!(l.error.is_empty(), "{}", l.error);
        let text = l.output.lock().unwrap().text();
        assert!(text.contains("21.5 °C") && text.contains("-5.4 °C") && text.contains("terminée"));
        assert!(l.errors.lock().unwrap().text().contains("Entier signé"));
        l.review = Some(Review::inspect(&sample(), false)?);
        l.launch();
        wait(&mut l, |l| {
            l.output.lock().unwrap().text().contains("Saisissez")
        });
        l.close();
        wait(&mut l, |l| l.task.is_none());
        assert!(l.sender.is_none());
        Ok(())
    }

    #[test]
    #[ignore = "Nécessite le programme local examples/dotnet/Station.csproj compilé"]
    fn background_survives_panel_close_and_program_changes_cancel_review() -> io::Result<()> {
        let path = sample();
        let mut l = Loader::default();
        l.review = Some(Review::inspect(&path, true)?);
        l.launch();
        assert!(l.sender.is_none());
        l.close();
        wait(&mut l, |l| l.task.is_none());
        assert!(
            l.output
                .lock()
                .unwrap()
                .text()
                .contains("Cinq relevés terminés.")
        );
        let dir = tempfile::tempdir()?;
        let copy = dir.path().join("other.dll");
        for suffix in ["dll", "runtimeconfig.json"] {
            std::fs::copy(path.with_extension(suffix), copy.with_extension(suffix))?;
        }
        let reviewed = Review::inspect(&copy, false)?;
        std::fs::write(&copy, b"changed")?;
        assert!(reviewed.start(|| true).is_err());
        Ok(())
    }
}
