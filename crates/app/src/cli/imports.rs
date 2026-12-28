use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{
    job::Job,
    transfer::{self, code::Language, format::Format},
};
use hexaforge_core::{Access, Document, records};
use std::path::Path;

pub(crate) enum Imported {
    Process(Box<crate::process_map::Capture>),
    Drive(Box<(crate::devices::Device, Document)>),
    Image(PathBuf, Box<records::Image>),
    Bytes(String, Vec<u8>),
}

impl Imported {
    pub(crate) fn tab(self) -> Tab {
        match self {
            Self::Process(capture) => capture.tab(),
            Self::Drive(pair) => {
                let (device, doc) = *pair;
                crate::devices::tab_for(device, doc)
            }
            Self::Image(path, image) => Tab::from_image(path, *image),
            Self::Bytes(alias, bytes) => Tab {
                alias,
                doc: Document::from_bytes(bytes, Access::Resizable),
                ..Default::default()
            },
        }
    }
}

fn infer(source: &Path) -> io::Result<&'static str> {
    let ext = source
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    Ok(match ext.as_str() {
        "hex" | "ihex" | "ihx" | "srec" | "s19" | "s28" | "s37" | "mot" => "records",
        "c" | "h" => "c",
        "java" => "java",
        "b64" | "base64" => "base64",
        "uu" | "uue" => "uu",
        "hexbytes" => "hex",
        "dec" => "decimal",
        "bits" => "binary",
        "utf8" => "utf8",
        _ => {
            return Err(io::Error::other(say!(
                "Format indéterminé pour {} · précisez --import FORMAT FICHIER" => "Unable to determine the format of {} · specify --import FORMAT FILE",
                source.display()
            )));
        }
    })
}

impl Args {
    pub(super) fn drive(
        &mut self,
        name: &str,
        location: Location,
        records: bool,
    ) -> io::Result<()> {
        if records
            || name.trim().is_empty()
            || name.len() > 1024
            || name.chars().any(char::is_control)
        {
            return Err(io::Error::other(tr(
                "--drive exige un identifiant de support, sans --records",
            )));
        }
        self.requests.push_back(Request::Drive {
            drive: name.to_owned(),
            location,
        });
        Ok(())
    }

    pub(super) fn import(
        &mut self,
        kind: &str,
        name: OsString,
        location: Location,
    ) -> io::Result<()> {
        if name.is_empty() {
            return Err(io::Error::other(tr("Fichier à importer attendu")));
        }
        let source = std::env::current_dir()?.join(name);
        let kind = if kind == "auto" {
            infer(&source)?
        } else {
            kind
        };
        let format = match kind {
            "records" => {
                self.requests.push_back(Request::File {
                    path: source,
                    location,
                    records: true,
                });
                return Ok(());
            }
            "hex" => Format::Hex,
            "decimal" => Format::Decimal,
            "binary" => Format::Binary,
            "utf8" => Format::Utf8,
            "base64" => Format::Base64,
            "uu" => Format::Uu,
            "c" => Format::Code(Language::C),
            "java" => Format::Code(Language::Java),
            _ => {
                return Err(io::Error::other(say!(
                    "Format d’import inconnu « {kind} »" => "Unknown import format “{kind}”"
                )));
            }
        };
        self.requests.push_back(Request::Decode {
            source,
            format,
            location,
        });
        Ok(())
    }
}

pub(super) fn drive(name: String) -> Job<Imported> {
    Job::named(tr("Ouverture du support"), move |progress| {
        let pair = crate::devices::read_named(&name, progress)?;
        Ok(Imported::Drive(Box::new(pair)))
    })
}

pub(super) fn start(source: PathBuf, format: Format) -> Job<Imported> {
    Job::named(tr("Import de texte"), move |progress| {
        let canceled = || io::Error::new(io::ErrorKind::Interrupted, tr("Import annulé"));
        if !progress(0, 2) {
            return Err(canceled());
        }
        let input = transfer::read_input(&source)?;
        if !progress(1, 2) {
            return Err(canceled());
        }
        let bytes = format
            .decode(&input)
            .map_err(|e| io::Error::new(e.kind(), format!("{} — {e}", source.display())))?;
        if !progress(2, 2) {
            return Err(canceled());
        }
        let filename = source.file_name().unwrap_or_default().to_string_lossy();
        Ok(Imported::Bytes(
            format!("{filename} · {}", format.label()),
            bytes,
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn args(items: &[&str]) -> io::Result<VecDeque<Request>> {
        Ok(parse(items.iter().map(OsString::from))?.unwrap().requests)
    }
    #[test]
    fn process_launch_and_instance_handoff_keep_per_document_positions() -> io::Result<()> {
        let v = args(&[
            "--process",
            "42",
            "-goto:0x11",
            "--reset",
            "-process:station.hfproc",
            "-select:43:15",
            "-startaddress:0xF000",
            "--read-only-all",
            "--reset",
            "b",
        ])?;
        assert!(
            matches!(&v[0],Request::Process{process: Process::Pid(42),location} if location.read_only && location.offset==Some(17))
        );
        assert!(
            matches!(&v[1],Request::Process{process: Process::Capture(p),location} if p.is_absolute() && location.base==Some(0xF000) && location.length==Some(15))
        );
        assert!(
            matches!(&v[2],Request::File{location,..} if location.offset.is_none() && location.read_only)
        );
        assert_eq!(
            serde_json::from_slice::<VecDeque<Request>>(&serde_json::to_vec(&v)?)?,
            v
        );
        for values in [
            &["--process", "0"][..],
            &["--process", "-1"],
            &["--process", "../nom"],
            &["-process:"],
            &["--process"],
            &["--records", "--process", "1"],
        ] {
            assert!(args(values).is_err(), "{values:?}");
        }
        let named = args(&["-process:Station 01", "--process", "capteur.exe"])?;
        assert!(
            matches!(&named[0], Request::Process {process: Process::Name(name), ..} if name == "Station 01")
        );
        assert!(
            matches!(&named[1], Request::Process {process: Process::Name(name), ..} if name == "capteur.exe")
        );
        let input =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/sources/station.hfproc");
        let mut tab = crate::process_map::open(Process::Capture(input))
            .join()?
            .tab();
        let Request::Process { location, .. } = &v[1] else {
            unreachable!()
        };
        location.apply(&mut tab)?;
        assert_eq!(tab.cursor.selection(tab.doc.len()), Some(43..58));
        assert!(!tab.doc.capabilities().editable());
        assert_eq!(tab.base.0, 0xF000);
        Ok(())
    }

    #[test]
    fn cli_drives_are_explicit_and_keep_position() -> io::Result<()> {
        let v = args(&[
            "--drive",
            "UUID=DEMO",
            "-goto:0x10",
            "-drive:F",
            "-readonly",
        ])?;
        assert!(
            matches!(&v[0],Request::Drive{drive,location} if drive=="UUID=DEMO" && location.offset==Some(16))
        );
        assert!(matches!(&v[1],Request::Drive{drive,location} if drive=="F" && location.read_only));
        assert!(args(&["-drive:"]).is_err());
        assert!(args(&["--records", "--drive", "1"]).is_err());
        Ok(())
    }
    #[test]
    fn imports_keep_paths_locations_and_order() -> io::Result<()> {
        let v = args(&[
            "--offset",
            "3",
            "--import",
            "hex",
            "a.txt",
            "-import:data.C",
            "-readonly",
            "--reset",
            "--import",
            "auto",
            "b.s19",
            "other.bin",
        ])?;
        assert!(
            matches!(&v[0],Request::Decode {source,format:Format::Hex,location} if source.is_absolute() && location.offset==Some(3) && !location.read_only)
        );
        assert!(
            matches!(&v[1],Request::Decode {format:Format::Code(Language::C),location,..} if location.read_only)
        );
        assert!(
            matches!(&v[2],Request::File {records:true,location,..} if location.offset.is_none())
        );
        assert!(matches!(&v[3], Request::File { records: false, .. }));
        assert_eq!(
            serde_json::from_slice::<VecDeque<Request>>(&serde_json::to_vec(&v)?)?,
            v
        );
        for values in [
            &["-import:nofile"][..],
            &["--import", "foo", "x"],
            &["--import", "c"],
            &["--records", "--import", "hex", "a.hex"],
        ] {
            assert!(args(values).is_err());
        }
        Ok(())
    }
    #[test]
    fn imported_tabs_do_not_overwrite_source_text() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        for (name, data, expected) in [
            (
                "données.c",
                "const unsigned char data[] = {0, 0x41, 255};",
                &[0, 65, 255][..],
            ),
            ("a.java", "byte[] b = {0,65,-1};", &[0, 65, 255]),
            ("a.b64", "AEH/", &[0, 65, 255]),
            ("a.hexbytes", "00 41 FF", &[0, 65, 255]),
            ("a.dec", "0,65,255", &[0, 65, 255]),
            ("a.bits", "00000000 01000001 11111111", &[0, 65, 255]),
            ("a.utf8", "Café", "Café".as_bytes()),
            ("a.uu", "begin 644 file\n#0V%T\n \nend\n", b"Cat"),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, data)?;
            let mut requests = args(&["--import", "auto", path.to_str().unwrap()])?;
            let Some(Request::Decode { source, format, .. }) = requests.pop_front() else {
                panic!()
            };
            let tab = start(source, format).join()?.tab();
            assert_eq!(tab.doc.snapshot().slice(0..tab.doc.len())?, expected);
            assert!(tab.source_path().is_none() && tab.doc.path().is_none());
            assert_eq!(std::fs::read_to_string(path)?, data);
        }
        Ok(())
    }
}
