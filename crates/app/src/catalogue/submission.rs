//! A submission is one explicitly selected local file plus a reviewed manifest.
//! The editor, profile, sibling files and network are never consulted.
use super::*;
use crate::interface::tr;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};
#[cfg(test)]
mod tests;
mod ui;

pub(super) enum Response {
    Stay,
    Close,
    Open(PathBuf),
}

#[derive(Default)]
pub(super) struct Form {
    input: String,
    output: String,
    draft: Option<Draft>,
    preview: Option<Package>,
    reading: Option<Job<Draft>>,
    preparing: Option<Job<Package>>,
    exporting: Option<Job<PathBuf>>,
    exported: Option<PathBuf>,
    approved: bool,
    attachment: bool,
    error: String,
}

#[derive(Clone)]
struct Draft {
    key: Key,
    data: Arc<[u8]>,
    info: Info,
    permissions: String,
}

struct Package {
    manifest: String,
    bytes: Arc<[u8]>,
}

fn header(info: &mut Info, bytes: &[u8]) {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(64 << 10)]);
    for line in text.trim_start_matches('\u{feff}').lines().take(128) {
        let line = line.trim();
        if line.len() > 4096 {
            continue;
        }
        let pair = if let Some(comment) = line.strip_prefix("//") {
            comment
                .split_once(':')
                .map(|(key, value)| (key.trim(), value.split("//").next().unwrap_or("").trim()))
        } else {
            line.strip_prefix("#pragma ")
                .and_then(|s| s.trim().split_once(char::is_whitespace))
                .map(|(key, value)| (key, value.trim().trim_matches('"')))
        };
        let Some((key, value)) = pair else { continue };
        if value.is_empty() || value.chars().any(char::is_control) {
            continue;
        }
        let field = match key.to_ascii_lowercase().as_str() {
            "author" | "authors" => &mut info.authors,
            "version" => &mut info.version,
            "purpose" | "description" => &mut info.description,
            "category" => &mut info.category,
            "requires" => &mut info.requires,
            "file mask" | "filename" => &mut info.masks,
            "id bytes" => &mut info.signature,
            _ => continue,
        };
        if field.is_empty() {
            *field = value.to_owned();
        }
    }
}

impl Draft {
    fn read(path: &Path) -> io::Result<Self> {
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| invalid(tr("Nom de fichier illisible")))?
            .to_owned();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let kind = inventory::KINDS
            .into_iter()
            .find(|k| k.accepts(&ext))
            .ok_or_else(|| invalid(tr("Extension inconnue pour le catalogue")))?;
        let data = read_file(path, kind.limit())?;
        let mut info = Info {
            date: chrono::Local::now().format("%Y-%m-%d").to_string(),
            ..Default::default()
        };
        if matches!(kind, Kind::Model | Kind::Script | Kind::Library) {
            header(&mut info, &data);
        }
        if info.version.is_empty() {
            info.version = "1.0".into();
        }
        Ok(Self {
            key: Key { kind, filename },
            data: data.into(),
            info,
            permissions: String::new(),
        })
    }

    fn validate(&self) -> io::Result<Info> {
        self.key.check()?;
        if self.data.len() as u64 > self.key.kind.limit() {
            return Err(invalid(tr("Ressource trop grande pour cette famille")));
        }
        let mut info = self.info.clone();
        for field in [
            &mut info.authors,
            &mut info.version,
            &mut info.date,
            &mut info.category,
            &mut info.description,
            &mut info.changes,
        ] {
            *field = field.trim().into();
            if field.is_empty() {
                return Err(invalid(tr(
                    "Remplissez les champs obligatoires marqués d’un astérisque",
                )));
            }
        }
        if info.version.len() > 100 {
            return Err(invalid(tr("Version limitée à 100 octets")));
        }
        if chrono::NaiveDate::parse_from_str(&info.date, "%Y-%m-%d").is_err()
            || info.date.len() != 10
        {
            return Err(invalid(tr("Date incorrecte, utilisez AAAA-MM-JJ")));
        }
        if !crate::identify::valid_catalogue_criteria(&info.masks, &info.signature) {
            return Err(invalid(tr(
                "Masque ou signature incorrecte, vérifiez chaque motif",
            )));
        }
        info.permissions = self
            .permissions
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if info.permissions.len() > 32 {
            return Err(invalid(tr("32 autorisations au maximum")));
        }
        Ok(info)
    }

    fn package(&self) -> io::Result<Package> {
        let info = self.validate()?;
        let sha = digest(&self.data, Algorithm::Sha256)?;
        let manifest = source::manifest(&self.key, &sha, info)?;
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("catalogue.json", options)?;
        zip.write_all(manifest.as_bytes())?;
        zip.start_file(
            format!("files/{}/{}", self.key.kind.folder(), self.key.filename),
            options,
        )?;
        zip.write_all(&self.data)?;
        let bytes = zip.finish()?.into_inner();
        source::checked_package(&bytes)?;
        Ok(Package {
            manifest,
            bytes: bytes.into(),
        })
    }
}

impl Package {
    fn export(bytes: &[u8], path: PathBuf, approved: bool) -> io::Result<PathBuf> {
        if !approved {
            return Err(invalid(tr("Vérifiez le contenu du paquet avant l’export")));
        }
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("hfpkg"))
        {
            return Err(invalid(tr("Choisissez un nouveau fichier .hfpkg")));
        }
        store::create_file(&path, bytes)?;
        Ok(path)
    }
}
