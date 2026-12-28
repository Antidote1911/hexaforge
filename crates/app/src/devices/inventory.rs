use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::Document;
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, Read},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

#[derive(Default, Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "kebab-case")]
pub(crate) struct Device {
    pub name: String,
    pub path: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub pkname: Option<String>,
    #[serde(rename = "maj:min")]
    pub id: Option<String>,
    pub model: Option<String>,
    pub serial: Option<String>,
    pub fstype: Option<String>,
    pub label: Option<String>,
    pub uuid: Option<String>,
    pub mountpoint: Option<String>,
    pub mode: Option<String>,
    pub size: u64,
    pub log_sec: u64,
    pub phy_sec: u64,
    pub start: Option<u64>,
    pub ro: bool,
    pub cluster: Option<u64>,
    pub tracks: Option<u64>,
    pub cylinders: Option<u64>,
    pub sectors_per_track: Option<u64>,
    pub offset: Option<u64>,
    pub container_size: Option<u64>,
    #[serde(skip)]
    pub(super) access: ReadAccess,
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub(super) enum ReadAccess {
    #[default]
    Unknown,
    Allowed,
    Denied,
    Unavailable,
}

impl ReadAccess {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Unknown => tr("À vérifier à l’ouverture"),
            Self::Allowed => tr("Lecture autorisée"),
            Self::Denied => tr("Lecture refusée"),
            Self::Unavailable => tr("Support indisponible"),
        }
    }
    pub(super) fn blocked(self) -> bool {
        matches!(self, Self::Denied | Self::Unavailable)
    }
}
#[derive(Deserialize)]
struct List {
    blockdevices: Vec<Device>,
}

fn invalid() -> io::Error {
    io::Error::other(tr(
        "Le support a changé ou sa géométrie est invalide. Actualisez la liste.",
    ))
}

fn parse(data: &[u8]) -> io::Result<Vec<Device>> {
    let list: List = serde_json::from_slice(data)?;
    let mut devices = vec![];
    for d in list.blockdevices {
        if d.size == 0 {
            continue;
        }
        if d.name.is_empty()
            || d.path.is_empty()
            || d.path.chars().any(char::is_control)
            || !(128..=65536).contains(&d.log_sec)
            || !d.log_sec.is_power_of_two()
            || !d.size.is_multiple_of(d.log_sec)
            || d.offset
                .unwrap_or_default()
                .checked_add(d.size)
                .is_none_or(|end| end > d.container_size.unwrap_or(d.size))
        {
            continue;
        }
        if devices.len() >= 4096 {
            return Err(io::Error::other(tr("Trop de périphériques")));
        }
        devices.push(d);
    }
    Ok(devices)
}

fn run(mut command: Command, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<u8>> {
    const LIMIT: u64 = 4 << 20;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let stream = child.stdout.take().unwrap();
    let language = crate::interface::Language::current();
    let reader = thread::spawn(move || {
        let _scope = language.enter();
        let mut bytes = Vec::new();
        stream.take(LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > LIMIT {
            return Err(io::Error::other(tr("Liste des disques supérieure à 4 Mio")));
        }
        Ok(bytes)
    });
    let started = Instant::now();
    loop {
        if !progress(0, 1) || started.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Inventaire annulé ou délai dépassé"),
            ));
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = reader
                    .join()
                    .map_err(|_| io::Error::other(tr("Lecture de la liste interrompue")))??;
                return if status.success() {
                    Ok(bytes)
                } else {
                    Err(io::Error::other(say!(
                        "Inventaire des disques impossible · {status}" => "Unable to list disks · {status}"
                    )))
                };
            }
            Ok(None) => thread::sleep(Duration::from_millis(32)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use rustix::fs::{Access, AtFlags, CWD, accessat, major, minor};
    use std::{
        io::{Seek, SeekFrom},
        os::unix::fs::{FileTypeExt, MetadataExt},
        path::Path,
    };

    fn validate(d: &Device, meta: &std::fs::Metadata) -> io::Result<()> {
        let number = meta.rdev();
        if !meta.file_type().is_block_device()
            || d.id.as_deref() != Some(&format!("{}:{}", major(number), minor(number)))
            || d.offset.is_some()
            || d.container_size.is_some()
        {
            return Err(invalid());
        }
        Ok(())
    }
    pub(super) fn list(progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Device>> {
        // Use udev metadata only. Never fall back to probing filesystem contents.
        let mut command = Command::new("lsblk");
        command.env("LC_ALL","C").args(["--list","--json","--bytes","--properties-by","udev","--output",
            "NAME,PATH,TYPE,PKNAME,MAJ:MIN,MODEL,SERIAL,FSTYPE,LABEL,UUID,MOUNTPOINT,MODE,SIZE,LOG-SEC,PHY-SEC,START,RO"]);
        let mut devices = parse(&run(command, progress)?)?;
        for d in &mut devices {
            let p = Path::new(&d.path);
            let check = || -> io::Result<()> {
                if !p.starts_with("/dev") {
                    return Err(invalid());
                }
                validate(d, &p.metadata()?)?;
                accessat(CWD, p, Access::READ_OK, AtFlags::EACCESS)?;
                Ok(())
            };
            d.access = classify(check());
        }
        Ok(devices)
    }

    pub(super) fn classify(result: io::Result<()>) -> ReadAccess {
        match result {
            Ok(()) => ReadAccess::Allowed,
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied => ReadAccess::Denied,
            Err(_) => ReadAccess::Unavailable,
        }
    }

    pub(super) fn open(d: &Device) -> io::Result<Document> {
        let path = Path::new(&d.path);
        if d.access == ReadAccess::Unavailable {
            return Err(invalid());
        }
        if !path.starts_with("/dev") || d.access != ReadAccess::Allowed {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                tr("Lecture non autorisée sur ce support"),
            ));
        }
        validate(d, &path.metadata()?)?;
        let mut file = File::open(path)?;
        validate(d, &file.metadata()?)?;
        if file.seek(SeekFrom::End(0))? != d.size {
            return Err(invalid());
        }
        Document::read_device(file, d.size, d.log_sec as usize)
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::{fs::OpenOptionsExt, process::CommandExt};
    pub(super) fn list(progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Device>> {
        let mut command = Command::new("powershell.exe");
        command.creation_flags(0x08000000).args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            include_str!("storage.ps1"),
        ]);
        parse(&run(command, progress)?)
    }
    pub(super) fn open(d: &Device) -> io::Result<Document> {
        let number = d
            .path
            .strip_prefix(r"\\.\PhysicalDrive")
            .and_then(|s| s.parse::<u32>().ok())
            .ok_or_else(invalid)?;
        let file = File::options()
            .read(true)
            .share_mode(3)
            .open(format!(r"\\.\PhysicalDrive{number}"))?;
        let size = d.container_size.unwrap_or(d.size);
        let doc = Document::read_device(file, size, d.log_sec as usize)?;
        let start = d.offset.unwrap_or_default();
        let data = doc
            .snapshot()
            .subrange(start..start.checked_add(d.size).ok_or_else(invalid)?)?;
        Document::from_source(data, doc.capabilities())
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod platform {
    use super::*;
    pub(super) fn list(_progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Device>> {
        Err(io::Error::other(tr(
            "Inventaire disponible sous Linux et Windows",
        )))
    }
    pub(super) fn open(_: &Device) -> io::Result<Document> {
        Err(invalid())
    }
}

pub(super) fn list(progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Device>> {
    platform::list(progress)
}

impl Device {
    pub fn first_byte(&self) -> Option<u64> {
        self.offset.or_else(|| self.start?.checked_mul(512))
    }
    pub fn open(&self, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Document> {
        let current = list(progress)?;
        if !current.contains(self) || !progress(1, 2) {
            return Err(invalid());
        }
        let doc = platform::open(self)?;
        // Fail before attaching a tab if the system refuses reading the volume.
        doc.snapshot().slice(0..1)?;
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg(target_os = "linux")]
    fn a_missing_device_does_not_report_a_permissions_problem() {
        let denied = platform::classify(Err(io::ErrorKind::PermissionDenied.into()));
        assert_eq!(denied, ReadAccess::Denied);
        assert!(denied.blocked());
        for error in [io::ErrorKind::NotFound.into(), invalid()] {
            let missing = platform::classify(Err(error));
            assert_eq!(missing, ReadAccess::Unavailable);
            assert_ne!(missing.label(), denied.label());
            assert!(missing.blocked());
        }
        assert!(!platform::classify(Ok(())).blocked());
    }
    #[test]
    fn linux_partitions_express_start_in_512_byte_units_even_on_4k_drives() {
        let json=br#"{"blockdevices":[
            {"type":"part","maj:min":"250:3","name":"media1","path":"/dev/hftest1","pkname":"media","log-sec":4096,"phy-sec":4096,"size":4294967296,"start":2048,"ro":true,"serial":null,"label":"Station","fstype":"vfat","mode":"br--r-----"},
            {"name":"empty","path":"/dev/hftest2","log-sec":512,"size":0},
            {"name":"bad","path":"/dev/hftest3","log-sec":0,"size":256},
            {"name":"invalid","path":"/dev/hftest4","log-sec":4096,"size":4095}
        ]}"#;
        let items = parse(json).unwrap();
        assert_eq!(items.len(), 1);
        let d = &items[0];
        assert_eq!(d.first_byte(), Some(1048576));
        assert_eq!(d.id.as_deref(), Some("250:3"));
        assert_eq!(d.kind, "part");
        assert_eq!(d.size, 1 << 32);
        assert!(d.ro);
        assert_eq!(d.access, ReadAccess::Unknown);
        #[cfg(target_os = "linux")]
        assert!(matches!(platform::open(d),Err(e) if e.kind()==io::ErrorKind::PermissionDenied));
    }

    #[test]
    fn windows_partition_geometry_cannot_extend_beyond_its_device() {
        let json=br#"{"blockdevices":[
            {"name":"0.2","type":"part","path":"\\\\.\\PhysicalDrive0","size":65536,"offset":1048576,"container-size":2097152,"log-sec":512,"phy-sec":4096,"cluster":4096,"cylinders":33,"tracks":88,"sectors-per-track":63},
            {"name":"0.3","type":"part","path":"\\\\.\\PhysicalDrive0","size":65536,"offset":2097152,"container-size":2097152,"log-sec":512},
            {"name":"0.4","type":"part","path":"\\\\.\\PhysicalDrive0","size":65536,"offset":18446744073709551615,"container-size":2097152,"log-sec":512}
        ]}"#;
        let items = parse(json).unwrap();
        assert_eq!(items.len(), 1);
        let d = &items[0];
        assert_eq!(d.first_byte(), Some(1 << 20));
        assert_eq!(d.path, r"\\.\PhysicalDrive0");
        assert_eq!(d.sectors_per_track, Some(63));
        assert_eq!(d.cluster, Some(4096));
    }
}
