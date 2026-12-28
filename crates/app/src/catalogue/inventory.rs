//! Rebuild from resource directories and the installation receipts. Never
//! follow links, recurse into arbitrary trees, or adopt an unmanaged file.
use super::*;
use crate::interface::tr;

pub(super) const KINDS: [Kind; 10] = [
    Kind::Model,
    Kind::Script,
    Kind::Library,
    Kind::Encoding,
    Kind::Node,
    Kind::Theme,
    Kind::Constants,
    Kind::Disassembler,
    Kind::Magic,
    Kind::Yara,
];

enum Directory {
    Family(Kind),
    Receipts(Kind),
    Flat,
}

fn collect(dir: &Path, mode: Directory, keys: &mut BTreeSet<Key>) -> io::Result<()> {
    match dir.symlink_metadata() {
        Ok(meta) if !meta.is_dir() => return Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        _ => {}
    }
    for item in fs::read_dir(dir)? {
        let item = item?;
        let Ok(filename) = item.file_name().into_string() else {
            continue;
        };
        let ty = item.file_type()?;
        let kind = match mode {
            Directory::Family(kind) if ty.is_file() => kind,
            Directory::Receipts(kind)
                if ty.is_dir()
                    && item
                        .path()
                        .join("receipt.json")
                        .symlink_metadata()
                        .is_ok_and(|m| m.is_file()) =>
            {
                kind
            }
            Directory::Flat if ty.is_file() => {
                let Some((_, ext)) = filename.rsplit_once('.') else {
                    continue;
                };
                let ext = ext.to_ascii_lowercase();
                // JSON is ambiguous outside a named category folder.
                if ext == "json" {
                    continue;
                }
                let Some(k) = KINDS.iter().find(|k| k.accepts(&ext)) else {
                    continue;
                };
                *k
            }
            _ => continue,
        };
        let key = Key { kind, filename };
        if key.check().is_ok() {
            keys.insert(key);
            if keys.len() > MAX_ITEMS {
                return Err(invalid(tr("Plus de 4 096 ressources locales")));
            }
        }
    }
    Ok(())
}

pub(super) fn entries(roots: &Roots) -> io::Result<Vec<Entry>> {
    let mut keys = BTreeSet::new();
    let receipts = roots.profile.join("catalogue");
    let managed = receipts.symlink_metadata().is_ok_and(|m| m.is_dir());
    for kind in KINDS {
        collect(
            &roots.profile.join(kind.folder()),
            Directory::Family(kind),
            &mut keys,
        )?;
        if managed {
            collect(
                &receipts.join(kind.folder()),
                Directory::Receipts(kind),
                &mut keys,
            )?;
        }
    }
    for (root, _) in &roots.other {
        if !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            continue;
        }
        collect(root, Directory::Flat, &mut keys)?;
        for kind in KINDS {
            collect(
                &root.join(kind.folder()),
                Directory::Family(kind),
                &mut keys,
            )?;
        }
    }
    Ok(keys
        .into_iter()
        .map(|key| Entry {
            key,
            releases: vec![Release {
                info: Info::default(),
                digest: String::new(),
                payload: Payload::Record,
            }],
        })
        .collect())
}

pub(super) fn describe(entry: &mut Entry, local: &Local) {
    let info = &mut entry.releases[0].info;
    info.category = entry.key.kind.label().into();
    if let Some(path) = &local.file
        && matches!(entry.key.kind, Kind::Model | Kind::Script | Kind::Library)
        && let Ok(file) = fs::File::open(path)
    {
        let mut bytes = vec![];
        if file.take(16_384).read_to_end(&mut bytes).is_ok() {
            let text = String::from_utf8_lossy(&bytes);
            for line in text.trim_start_matches('\u{feff}').lines().take(128) {
                let Some(comment) = line.trim().strip_prefix("//") else {
                    continue;
                };
                let Some((name, value)) = comment.split_once(':') else {
                    continue;
                };
                let value = value.trim();
                if value.is_empty() || value.len() > 1024 {
                    continue;
                }
                match name.trim().to_ascii_lowercase().as_str() {
                    "author" | "authors" => info.authors = value.into(),
                    "version" if value.len() <= 100 => info.version = value.into(),
                    "category" => info.category = value.into(),
                    "file mask" => info.masks = value.into(),
                    "id bytes" => info.signature = value.into(),
                    "description" => info.description = value.into(),
                    _ => {}
                }
            }
        }
    }
    if let Some(stamp) = local
        .receipt
        .current
        .as_ref()
        .or(local.receipt.previous.as_ref())
    {
        info.version = stamp.version.clone();
    } else if info.version.is_empty() {
        info.version = "—".into();
    }
}
