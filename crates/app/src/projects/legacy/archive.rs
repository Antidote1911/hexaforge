use super::{Plan, Progress, Source, check};
use crate::interface::say;
use crate::interface::tr;
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read},
    path::Path,
    sync::Arc,
};

const MAX_ARCHIVE: u64 = 64 << 20;
const MAX_DESCRIPTOR: usize = 64 << 10;
const MAX_PROVIDERS: usize = 512;
const FILES: &[&str] = &[
    "bookmarks.json",
    "data_processor.json",
    "custom_encoding.tbl",
    "highlight_rules.json",
    "data_information.json",
    "pattern_source_code.hexpat",
    "hashes.json",
    "yara.json",
    "patches.json",
];
#[derive(Deserialize)]
struct Index {
    providers: Vec<u32>,
}
#[derive(Deserialize)]
struct Descriptor {
    #[serde(rename = "type")]
    kind: String,
    settings: Settings,
}
#[derive(Deserialize)]
struct Settings {
    path: Option<String>,
    #[serde(default, rename = "baseAddress")]
    base: u64,
}
type Entries = HashMap<String, Vec<u8>>;

// Only look up literal member names. Never unpack paths, links or permissions from the archive.
fn entries(path: &Path, progress: Progress<'_>) -> io::Result<Entries> {
    let meta = path.metadata()?;
    if !meta.is_file() || meta.len() > MAX_ARCHIVE {
        return Err(io::Error::other(tr(
            "Archive ImHex ordinaire de 64 Mio maximum attendue",
        )));
    }
    let mut archive = tar::Archive::new(File::open(path)?.take(MAX_ARCHIVE));
    let mut files = Entries::new();
    for (i, entry) in archive.entries()?.raw(true).enumerate() {
        let mut entry = entry?;
        check(progress, entry.raw_header_position(), meta.len())?;
        if i >= 8192 {
            return Err(io::Error::other(tr("Trop d’entrées dans l’archive")));
        }
        let kind = entry.header().entry_type();
        if kind.is_dir() || kind.is_pax_local_extensions() || kind.is_pax_global_extensions() {
            continue;
        }
        if !kind.is_file() {
            return Err(io::Error::other(tr(
                "Lien ou entrée spéciale dans l’archive ImHex",
            )));
        }
        let name = entry.path_bytes();
        let name = std::str::from_utf8(&name)
            .map_err(|_| io::Error::other(tr("Nom non UTF-8 dans l’archive")))?;
        let name = name.strip_prefix("./").unwrap_or(name);
        if name.split('/').any(|p| matches!(p, "." | ".." | "")) || name.contains('\\') {
            return Err(io::Error::other(tr("Chemin invalide dans l’archive ImHex")));
        }
        let name = name.to_owned();
        if entry.size() > meta.len().saturating_sub(entry.raw_file_position()) {
            return Err(io::Error::other(tr("Archive ImHex tronquée")));
        }
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        if bytes.len() as u64 != entry.size() || files.insert(name, bytes).is_some() {
            return Err(io::Error::other(tr(
                "Entrée incomplète ou dupliquée dans l’archive",
            )));
        }
    }
    if !files
        .get("IMHEX_METADATA")
        .is_some_and(|s| s.starts_with(b"HEX"))
    {
        return Err(io::Error::other(tr(
            "Signature de projet ImHex absente ou invalide",
        )));
    }
    Ok(files)
}

impl Source {
    fn parse(files: &mut Entries, root: &Path, id: u32) -> Self {
        let mut source = Self {
            id,
            ..Default::default()
        };
        for &name in FILES {
            if let Some(bytes) = files.remove(&format!("{id}/{name}")) {
                source.assets.insert(name, Arc::from(bytes));
            }
        }
        let Some(bytes) = files.remove(&format!("providers/{id}.json")) else {
            source.issue = Some(tr("Descripteur absent").into());
            return source;
        };
        let descriptor = (bytes.len() <= MAX_DESCRIPTOR)
            .then(|| serde_json::from_slice::<Descriptor>(&bytes).ok())
            .flatten();
        match descriptor {
            Some(d) if d.kind == "hex.builtin.provider.file" => {
                source.base = d.settings.base;
                if let Some(path) = d.settings.path.filter(|p| {
                    !p.trim().is_empty() && p.len() <= 4096 && !p.chars().any(char::is_control)
                }) {
                    source.path = Some(root.join(path));
                }
            }
            Some(d) => {
                let kind = match d.kind.as_str() {
                    "hex.builtin.provider.view" => tr("vue d’une autre source").to_owned(),
                    "hex.builtin.provider.base64" => tr("fichier Base64").to_owned(),
                    name => name.chars().filter(|c| !c.is_control()).take(100).collect(),
                };
                source.issue =
                    Some(say!("Type non pris en charge · {kind}" => "Unsupported type · {kind}"))
            }
            None => source.issue = Some(tr("Descripteur invalide ou trop grand").into()),
        }
        source
    }
}

impl Plan {
    pub(super) fn read(path: &Path, progress: Progress<'_>) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        let mut files = entries(&path, progress)?;
        let index = files
            .remove("providers/providers.json")
            .filter(|v| v.len() <= MAX_DESCRIPTOR)
            .ok_or_else(|| io::Error::other(tr("Index des sources absent ou trop grand")))?;
        let ids = serde_json::from_slice::<Index>(&index)
            .map_err(|_| io::Error::other(tr("Index des sources ImHex invalide")))?
            .providers;
        if ids.is_empty() || ids.len() > MAX_PROVIDERS {
            return Err(io::Error::other(tr(
                "Le projet doit référencer de 1 à 512 sources",
            )));
        }
        let root = path
            .parent()
            .ok_or_else(|| io::Error::other(tr("Dossier d’origine inconnu")))?;
        let mut unique = HashSet::new();
        let mut sources = Vec::new();
        for id in ids {
            if !unique.insert(id) {
                return Err(io::Error::other(
                    say!("Source ImHex en double · {id}" => "Duplicate ImHex source · {id}"),
                ));
            }
            sources.push(Source::parse(&mut files, root, id));
        }
        check(progress, 1, 1)?;
        Ok(Self { sources })
    }
}
