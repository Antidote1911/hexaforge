use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::{
    io::{BufRead, BufReader, Read},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

// No path or user-controlled text is interpolated into shell code. The only
// remote command accepts one literal POSIX filename on stdin.
const DIRECT: &str = r#"IFS= read -r p || exit 44
[ -f "$p" ] && [ ! -L "$p" ] && [ -r "$p" ] || exit 44
LC_ALL=C wc -c < "$p" || exit 45
exec cat < "$p""#;

impl Endpoint {
    pub(super) fn command(&self, action: &Action) -> io::Result<Command> {
        let host = self.host.trim();
        let user = self.user.trim();
        let simple = |s: &str| {
            !s.starts_with('-')
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        };
        if host.is_empty()
            || host.len() > 253
            || !(simple(host) || host.parse::<std::net::Ipv6Addr>().is_ok())
        {
            return Err(io::Error::other(tr(
                "Nom d’hôte, adresse IP ou alias OpenSSH attendu",
            )));
        }
        if !simple(user) || user.len() > 128 {
            return Err(io::Error::other(tr("Nom d’utilisateur incorrect")));
        }
        check_path(action.path())?;
        let mut cmd = Command::new("ssh");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.args([
            "-T",
            "-oBatchMode=yes",
            "-oStrictHostKeyChecking=yes",
            "-oUpdateHostKeys=no",
            "-oConnectTimeout=10",
            "-oConnectionAttempts=1",
            "-oClearAllForwardings=yes",
            "-oForwardAgent=no",
            "-oForwardX11=no",
            "-oPermitLocalCommand=no",
            "-oControlPath=none",
            "-oCompression=no",
        ]);
        if !user.is_empty() {
            cmd.args(["-l", user]);
        }
        if !self.port.trim().is_empty() {
            let port = self
                .port
                .trim()
                .parse::<std::num::NonZeroU16>()
                .map_err(|_| io::Error::other(tr("Port de 1 à 65 535 attendu")))?;
            cmd.arg("-p").arg(port.to_string());
        }
        if matches!(action, Action::Open(_, Mode::Direct)) {
            cmd.args(["--", host, DIRECT]);
        } else {
            cmd.args(["-s", "--", host, "sftp"]);
        }
        Ok(cmd)
    }
}

fn direct(
    mut input: impl Write,
    output: impl Read,
    path: &str,
    progress: &mut dyn FnMut(u64, u64),
) -> io::Result<Snapshot> {
    writeln!(input, "{path}")?;
    drop(input);
    let mut output = BufReader::new(output);
    let mut line = String::new();
    if (&mut output).take(64).read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            tr("Réponse SSH absente"),
        ));
    }
    let invalid = || io::Error::other(tr("Taille de la réponse SSH incorrecte"));
    if !line.ends_with('\n') {
        return Err(invalid());
    }
    let size = line.trim().parse::<u64>().map_err(|_| invalid())?;
    receive_file(size, |out| {
        let mut buf = vec![0; 65536];
        let mut pos = 0;
        progress(0, size);
        while pos < size {
            let n = (size - pos).min(buf.len() as u64) as usize;
            output.read_exact(&mut buf[..n])?;
            out.write_all(&buf[..n])?;
            pos += n as u64;
            progress(pos, size);
        }
        if output.read(&mut buf[..1])? != 0 {
            return Err(invalid());
        }
        Ok(())
    })
}

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn diagnostic(mut stderr: impl Read) -> String {
    let mut buf = [0; 2048];
    let mut text = Vec::new();
    while let Ok(n) = stderr.read(&mut buf) {
        if n == 0 {
            break;
        }
        text.extend_from_slice(&buf[..n.min(4096 - text.len())]);
    }
    String::from_utf8_lossy(&text)
        .chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .take(700)
        .collect::<String>()
        .trim()
        .to_owned()
}

pub(super) fn transfer(
    mut command: Command,
    action: Action,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Reply> {
    let canceled = || io::Error::new(io::ErrorKind::Interrupted, tr("Lecture distante annulée"));
    if !progress(0, 1) {
        return Err(canceled());
    }
    let mut child = Running(
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                io::Error::new(
                    e.kind(),
                    say!("Démarrage d’OpenSSH impossible · {e}" => "Unable to start OpenSSH · {e}"),
                )
            })?,
    );
    let stdin = child.0.stdin.take().unwrap();
    let stdout = child.0.stdout.take().unwrap();
    let stderr = child.0.stderr.take().unwrap();
    let language = crate::interface::Language::current();
    let errors = thread::Builder::new().spawn(move || {
        let _scope = language.enter();
        diagnostic(stderr)
    })?;
    let state = Arc::new((AtomicU64::new(0), AtomicU64::new(1)));
    let updates = state.clone();
    let worker = thread::Builder::new().spawn(move || {
        let _scope = language.enter();
        let mut update = |n, total| {
            updates.1.store(total, Ordering::Relaxed);
            updates.0.store(n, Ordering::Relaxed);
        };
        match action {
            Action::Open(path, Mode::Direct) => {
                direct(stdin, stdout, &path, &mut update).map(|s| Reply::Loaded(path, s))
            }
            Action::List(path) => sftp::Client::new(stdout, stdin)?
                .list(&path, &mut update)
                .map(|(folder, rows)| Reply::Listed(folder, rows)),
            Action::Open(path, Mode::Browse) => sftp::Client::new(stdout, stdin)?
                .file(&path, &mut update)
                .map(|s| Reply::Loaded(path, s)),
        }
    })?;
    let mut last = (0, Instant::now());
    let mut done = None;
    loop {
        let n = state.0.load(Ordering::Relaxed);
        if !progress(n, state.1.load(Ordering::Relaxed)) {
            return Err(canceled());
        }
        if n != last.0 {
            last = (n, Instant::now());
        }
        if done.is_none() {
            done = child.0.try_wait()?;
        }
        if let Some(status) = done
            && worker.is_finished()
            && errors.is_finished()
        {
            let result = worker
                .join()
                .map_err(|_| io::Error::other(tr("Lecture distante interrompue")))?;
            let details = errors.join().unwrap_or_default();
            if !status.success() {
                if status.code() == Some(44) {
                    return Err(io::Error::other(tr(
                        "Fichier SSH absent, inaccessible ou non ordinaire",
                    )));
                }
                // Closing the pipes on a local refusal (e.g. the size limit)
                // can also make ssh exit with an error.
                if matches!(&result, Err(e) if e.kind() == io::ErrorKind::Other) {
                    return result;
                }
                return Err(io::Error::other(if details.is_empty() {
                    say!("Échec d’OpenSSH · {status}" => "OpenSSH failed · {status}")
                } else {
                    format!("OpenSSH · {details}")
                }));
            }
            return result;
        }
        if last.1.elapsed() >= Duration::from_secs(30) {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                tr("Aucune progression SSH depuis 30 secondes"),
            ));
        }
        thread::sleep(Duration::from_millis(40));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_requires_one_exact_bounded_file() {
        for reply in [
            b"".as_slice(),
            b"4\nabc",
            b"2\nabc",
            b"5",
            b"abc\n",
            b"536870913\n",
        ] {
            assert!(direct(Vec::new(), reply, "file", &mut |_, _| {}).is_err());
        }
        let mut path = Vec::new();
        let snapshot = direct(&mut path, b"  3\na\0b".as_slice(), "été 1", &mut |_, _| {}).unwrap();
        assert_eq!(path, "été 1\n".as_bytes());
        assert_eq!(snapshot.slice(0..3).unwrap(), b"a\0b");
    }
}
