use super::Request;
use crate::interface::tr;
use std::{
    collections::VecDeque,
    fs::{self, File, TryLockError},
    io,
    os::unix::{
        fs::{DirBuilderExt, FileTypeExt, PermissionsExt},
        net::UnixDatagram,
    },
    path::{Path, PathBuf},
    time::Duration,
};
const MAX_PACKET: usize = 64 * 1024;
pub(super) struct Channel {
    socket: UnixDatagram,
    path: PathBuf,
    lock: File,
}
impl Drop for Channel {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        // A child being spawned on another thread can briefly hold a copy of
        // the descriptor. Finish the handoff even if that copy is still open.
        let _ = self.lock.unlock();
    }
}
impl Channel {
    pub(super) fn connect(
        instance: &str,
        requests: &VecDeque<Request>,
    ) -> io::Result<Option<Self>> {
        if let Some(data) = crate::config::portable::data() {
            return Self::at(&data.join(instance), requests);
        }
        let root = dirs::runtime_dir()
            .or_else(dirs::data_local_dir)
            .ok_or_else(|| io::Error::other(tr("Aucun dossier utilisateur pour l’instance")))?;
        Self::at(&root.join("hexaforge").join(instance), requests)
    }
    fn at(dir: &Path, requests: &VecDeque<Request>) -> io::Result<Option<Self>> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)?;
        let meta = dir.symlink_metadata()?;
        if !meta.is_dir() || meta.permissions().mode() & 0o077 != 0 {
            return Err(io::Error::other(tr(
                "Le dossier d’instance doit être privé",
            )));
        }
        let path = dir.join("open.sock");
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("window.lock"))?;
        let mut packet = None;
        for attempt in 0..20 {
            match lock.try_lock() {
                Ok(()) => {
                    if let Ok(meta) = path.symlink_metadata() {
                        if !meta.file_type().is_socket() {
                            return Err(io::Error::other(tr(
                                "L’emplacement du canal de communication est occupé",
                            )));
                        }
                        fs::remove_file(&path)?;
                    }
                    let socket = UnixDatagram::bind(&path)?;
                    socket.set_nonblocking(true)?;
                    return Ok(Some(Self { socket, path, lock }));
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(e)) => return Err(e),
            }
            if packet.is_none() {
                let data = serde_json::to_vec(requests)?;
                if data.len() > MAX_PACKET {
                    return Err(io::Error::other(tr(
                        "Requête supérieure à 64 Kio, utilisez --new-instance",
                    )));
                }
                let sender = UnixDatagram::unbound()?;
                sender.set_write_timeout(Some(Duration::from_secs(2)))?;
                packet = Some((sender, data));
            }
            let (sender, data) = packet.as_ref().unwrap();
            match sender.send_to(data, &path) {
                Ok(_) => return Ok(None),
                Err(e)
                    if attempt < 19
                        && matches!(
                            e.kind(),
                            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                        ) =>
                {
                    // The owner may be starting or exiting. Try to take over
                    // before sending again if the previous window has closed.
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
    pub(super) fn receive(&self) -> io::Result<Option<VecDeque<Request>>> {
        let mut buf = [0; MAX_PACKET + 1];
        match self.socket.recv(&mut buf) {
            Ok(n) if n <= MAX_PACKET => Ok(Some(serde_json::from_slice(&buf[..n])?)),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
            Err(e) => Err(e),
            _ => Err(io::Error::other(tr("Requête trop grande"))),
        }
    }
}
pub(super) mod path {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::{
        ffi::OsString,
        os::unix::ffi::{OsStrExt, OsStringExt},
        path::{Path, PathBuf},
    };
    pub fn serialize<S: Serializer>(path: &Path, s: S) -> Result<S::Ok, S::Error> {
        path.as_os_str().as_bytes().serialize(s)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<PathBuf, D::Error> {
        Vec::<u8>::deserialize(d).map(|v| PathBuf::from(OsString::from_vec(v)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};
    #[test]
    fn closing_instance_can_hand_off_between_lock_and_send() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("instance");
        let requests = VecDeque::new();
        let first = Channel::at(&root, &requests)?.unwrap();
        fs::remove_file(&first.path)?;
        let join = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(first);
        });
        let next = Channel::at(&root, &requests)?;
        join.join().unwrap();
        assert!(next.is_some());
        Ok(())
    }

    #[test]
    fn single_window_preserves_non_utf8_names_and_releases_lock() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path().join("instance");
        let requests = VecDeque::from([Request::File {
            path: OsString::from_vec(b"/tmp/test-\xff.bin".to_vec()).into(),
            location: Default::default(),
            records: false,
        }]);
        let first = Channel::at(&root, &requests)?.unwrap();
        assert!(first.receive()?.is_none());
        assert!(Channel::at(&root, &requests)?.is_none());
        assert_eq!(first.receive()?.unwrap(), requests);
        drop(first);
        assert!(Channel::at(&root, &requests)?.is_some());
        Ok(())
    }
}
