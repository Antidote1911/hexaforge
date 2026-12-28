use crate::interface::tr;
use std::{
    io::{self, Read, Write},
    process::{Command as Process, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) fn magic(
    data: &[u8],
    option: Option<&str>,
    base: Option<&std::path::Path>,
) -> io::Result<String> {
    // Feed the bounded prefix of the current revision, including unsaved edits.
    let mut command = Process::new(if cfg!(target_os = "linux") {
        "/usr/bin/file"
    } else {
        "file"
    });
    command
        .arg("--brief")
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    if let Some(path) = base {
        command.arg("--raw").arg("--magic-file").arg(path);
    }
    if let Some(opt) = option {
        command.arg(opt);
    }
    let mut child = command.arg("-").spawn()?;
    let mut pipe = child.stdin.take().unwrap();
    let mut output = child.stdout.take().unwrap();
    let bytes = thread::scope(|scope| -> io::Result<Vec<u8>> {
        let writer = scope.spawn(move || pipe.write_all(data));
        let reader = scope.spawn(move || {
            let mut buf = vec![];
            output.by_ref().take(8193).read_to_end(&mut buf)?;
            if buf.len() > 8192 {
                return Err(io::Error::other(tr("Réponse de Magic trop volumineuse")));
            }
            Ok(buf)
        });
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if start.elapsed() < Duration::from_secs(3) => {
                    thread::sleep(Duration::from_millis(5))
                }
                other => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(other.err().unwrap_or_else(|| {
                        io::Error::new(io::ErrorKind::TimedOut, tr("Délai de Magic dépassé"))
                    }));
                }
            }
        };
        let interrupted = |_| io::Error::other(tr("Communication avec Magic interrompue"));
        let bytes = reader.join().map_err(interrupted)??;
        if let Err(e) = writer.join().map_err(interrupted)?
            && e.kind() != io::ErrorKind::BrokenPipe
        {
            return Err(e);
        }
        if !status.success() {
            return Err(io::Error::other(tr(
                "Base Magic indisponible ou incompatible avec file",
            )));
        }
        Ok(bytes)
    })?;
    let value = String::from_utf8_lossy(&bytes);
    let value = value.trim();
    Ok(if matches!(value, "???" | "UNKNUNKN" | "????????") {
        String::new()
    } else {
        value
            .chars()
            .take(512)
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect()
    })
}
