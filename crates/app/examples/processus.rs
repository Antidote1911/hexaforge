//! An opt-in producer. Every byte below belongs to this test program.
//! Never dereference a numeric address or accept an address from a client.
use serde_json::json;
use std::{
    io::{self, Write},
    path::Path,
};

static SIGNATURE: &[u8] = b"HexaForge / Station 01\0";

fn capture(sequence: u64) -> io::Result<Vec<u8>> {
    let measurements = vec![0x48, 0x46, 0x4d, 1, 215, 0, 202, 255, 42, 0].into_boxed_slice();
    let private = vec![0x55; 24].into_boxed_slice();
    let frame = sequence.to_le_bytes();
    let mut parts = [
        ("Signature", "module", "r--", "data", SIGNATURE),
        ("Mesures", "heap", "rw-", "data", measurements.as_ref()),
        ("Réservé", "heap", "rw-", "denied", private.as_ref()),
        (
            "Numéro de capture",
            "stack",
            "rw-",
            "data",
            frame.as_slice(),
        ),
    ];
    parts.sort_unstable_by_key(|p| p.4.as_ptr() as usize);
    let regions: Vec<_> = parts
        .iter()
        .map(|(name, kind, rights, state, bytes)| {
            json!({
                "name":name, "module":"station","kind":kind,"rights":rights,"state":state,
                "address":bytes.as_ptr() as usize,"size":bytes.len()
            })
        })
        .collect();
    let mut message = serde_json::to_vec(&json!({
        "format":"hexaforge-process-1","pid":std::process::id(),"name":"Station 01",
        "system":std::env::consts::OS,"architecture":std::env::consts::ARCH,"regions":regions
    }))?;
    message.push(b'\n');
    for (_, _, _, state, bytes) in parts {
        if state == "data" {
            message.extend_from_slice(bytes);
        }
    }
    Ok(message)
}

fn save(path: &Path) -> io::Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(Path::new(".")))?;
    file.write_all(&capture(1)?)?;
    file.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(target_os = "linux")]
fn publish(once: bool) -> io::Result<()> {
    use rustix::process::geteuid;
    use std::{
        fs,
        io::Read,
        os::unix::{
            fs::{DirBuilderExt, MetadataExt},
            net::UnixListener,
        },
        time::{Duration, Instant},
    };
    let root = dirs::runtime_dir()
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| io::Error::other("Dossier utilisateur indisponible"))?;
    let dir = root.join("hexaforge/processes");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || meta.uid() != geteuid().as_raw() || meta.mode() & 0o077 != 0 {
        return Err(io::Error::other("Dossier privé requis"));
    }
    let pid = std::process::id();
    let path = dir.join(format!("{pid}.sock"));
    let listener = UnixListener::bind(&path)?;
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _guard = Cleanup(path);
    let alias = dir.join("name-Station 01");
    // A second instance can always be reached by its own PID.
    let _alias = match std::os::unix::fs::symlink(format!("{pid}.sock"), &alias) {
        Ok(()) => Some(Cleanup(alias)),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => None,
        Err(e) => return Err(e),
    };
    listener.set_nonblocking(true)?;
    let (stop, rx) = std::sync::mpsc::channel();
    if !once {
        std::thread::spawn(move || {
            let mut line = String::new();
            if io::stdin().read_line(&mut line).is_ok_and(|n| n > 0) {
                let _ = stop.send(());
            }
        });
    }
    println!("hexaforge --process {pid}");
    if !once {
        println!("Entrée pour arrêter la publication. Arrêt automatique après cinq minutes.");
    }
    io::stdout().flush()?;
    let start = Instant::now();
    let mut counter = 0;
    while start.elapsed() < Duration::from_secs(if once { 30 } else { 300 })
        && rx.try_recv().is_err()
    {
        let mut connection = match listener.accept() {
            Ok((c, _)) => c,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(32));
                continue;
            }
            Err(e) => return Err(e),
        };
        if rustix::net::sockopt::socket_peercred(&connection)?.uid != geteuid() {
            continue;
        }
        connection.set_read_timeout(Some(Duration::from_secs(1)))?;
        connection.set_write_timeout(Some(Duration::from_secs(1)))?;
        let mut request = [0; 9];
        if connection.read_exact(&mut request).is_err() || &request != b"HFPROC 1\n" {
            continue;
        }
        counter += 1;
        if connection.write_all(&capture(counter)?).is_ok() && once {
            return Ok(());
        }
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd, path] if cmd == "--output" => save(Path::new(path)),
        #[cfg(target_os = "linux")]
        [cmd] if cmd == "--publish" || cmd == "--once" => publish(cmd == "--once"),
        _ => Err(io::Error::other(
            "Utilisez --output test.hfproc ou, sous Linux, --publish ou --once",
        )),
    }
}
