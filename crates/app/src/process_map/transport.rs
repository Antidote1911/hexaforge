use super::*;
use crate::interface::tr;
use std::io::Read;

const LIMIT: usize = HEADER + 1 + PAYLOAD;

fn receive(mut input: impl Read, progress: &mut Progress<'_>) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buf = vec![0; 64 << 10];
    loop {
        check(progress, bytes.len() as u64, LIMIT as u64)?;
        let n = input.read(&mut buf)?;
        if n == 0 {
            return Ok(bytes);
        }
        if bytes.len() + n > LIMIT {
            return Err(invalid(tr("Capture trop volumineuse")));
        }
        bytes.extend_from_slice(&buf[..n]);
        if bytes.len() > HEADER && bytes.len() - n <= HEADER && !bytes[..=HEADER].contains(&b'\n') {
            return Err(invalid(tr("En-tête de capture trop long")));
        }
    }
}

pub(super) fn load(source: Process, progress: &mut Progress<'_>) -> io::Result<Capture> {
    let bytes = match &source {
        Process::Pid(_) | Process::Name(_) => return published(source, progress),
        Process::Capture(path) => {
            if !path.is_file() {
                return Err(invalid(tr("Fichier de capture ordinaire attendu")));
            }
            let mut opts = std::fs::File::options();
            opts.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.custom_flags(rustix::fs::OFlags::NONBLOCK.bits() as i32);
            }
            let file = opts.open(path)?;
            let meta = file.metadata()?;
            if !meta.is_file() || meta.len() > LIMIT as u64 {
                return Err(invalid(tr(
                    "Fichier de capture invalide ou trop volumineux",
                )));
            }
            receive(file, progress)?
        }
    };
    decode(source, &bytes, progress)
}

#[cfg(not(target_os = "linux"))]
fn published(_: Process, _: &mut Progress<'_>) -> io::Result<Capture> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        tr(
            "Ouverture par PID ou par nom disponible sous Linux. Ouvrez une capture .hfproc sur ce système.",
        ),
    ))
}

#[cfg(target_os = "linux")]
fn published(source: Process, progress: &mut Progress<'_>) -> io::Result<Capture> {
    let root = dirs::runtime_dir()
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| io::Error::other(tr("Dossier utilisateur indisponible")))?;
    from_dir(&root.join("hexaforge/processes"), source, progress).map_err(|e| {
        if e.kind() == io::ErrorKind::NotFound {
            io::Error::new(
                e.kind(),
                tr("Aucune publication HexaForge pour ce PID ou ce nom"),
            )
        } else {
            e
        }
    })
}

#[cfg(target_os = "linux")]
pub(super) fn from_dir(
    dir: &Path,
    source: Process,
    progress: &mut Progress<'_>,
) -> io::Result<Capture> {
    let pid = match &source {
        Process::Pid(pid) => *pid,
        Process::Name(name) if Process::valid_name(name) => {
            // A name is a producer-owned alias, never a path to follow.
            let alias = dir.join(format!("name-{name}")).read_link()?;
            alias
                .to_str()
                .and_then(|s| s.strip_suffix(".sock"))
                .and_then(|s| s.parse::<u32>().ok())
                .filter(|&n| {
                    n > 0 && n <= i32::MAX as u32 && alias == Path::new(&format!("{n}.sock"))
                })
                .ok_or_else(|| invalid(tr("Nom de publication incorrect")))?
        }
        _ => return Err(invalid(tr("Publication de processus incorrecte"))),
    };
    let bytes = request(dir, pid, progress)?;
    let mut capture = decode(Process::Pid(pid), &bytes, progress)?;
    if let Process::Name(name) = &source
        && name != &capture.map.header.name
    {
        return Err(invalid(tr("Le nom publié ne correspond pas à la demande")));
    }
    capture.map.source = source;
    Ok(capture)
}

#[cfg(target_os = "linux")]
pub(super) fn request(dir: &Path, pid: u32, progress: &mut Progress<'_>) -> io::Result<Vec<u8>> {
    use rustix::{
        net::{self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType},
        process::geteuid,
    };
    use std::{
        os::unix::{
            fs::{FileTypeExt, MetadataExt},
            net::UnixStream,
        },
        time::{Duration, Instant},
    };
    let denied = || {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            tr("Publication privée du même utilisateur et du PID demandé requise"),
        )
    };
    let meta = dir.symlink_metadata()?;
    if !meta.is_dir() || meta.uid() != geteuid().as_raw() || meta.mode() & 0o077 != 0 {
        return Err(denied());
    }
    let path = dir.join(format!("{pid}.sock"));
    let meta = path.symlink_metadata()?;
    if !meta.file_type().is_socket() || meta.uid() != geteuid().as_raw() {
        return Err(denied());
    }
    check(progress, 0, 1)?;
    let fd = net::socket_with(
        AddressFamily::UNIX,
        SocketType::STREAM,
        SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
        None,
    )?;
    net::connect(&fd, &SocketAddrUnix::new(path.as_path())?)?;
    let peer = net::sockopt::socket_peercred(&fd)?;
    if peer.uid != geteuid() || peer.pid.as_raw_pid() as u32 != pid {
        return Err(denied());
    }
    let mut stream = UnixStream::from(fd);
    stream.set_nonblocking(false)?;
    stream.set_write_timeout(Some(Duration::from_secs(1)))?;
    stream.set_read_timeout(Some(Duration::from_secs(2)))?;
    stream.write_all(b"HFPROC 1\n")?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let start = Instant::now();
    let result = receive(stream, &mut |n, total| {
        start.elapsed() < Duration::from_secs(5) && progress(n, total)
    });
    if start.elapsed() >= Duration::from_secs(5) {
        return Err(io::Error::new(
            io::ErrorKind::TimedOut,
            tr("Délai de capture dépassé"),
        ));
    }
    result
}
