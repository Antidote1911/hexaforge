//! 010Repository.xml is a stream of siblings rather than a single XML root.
use super::*;
use crate::interface::say;
use crate::interface::tr;

pub(super) fn parse(text: &str, archive: Option<Arc<Path>>) -> io::Result<Vec<Entry>> {
    let text = text.trim_start_matches('\u{feff}').trim_start();
    let text = if let Some(decl) = text.strip_prefix("<?xml ") {
        decl.split_once("?>")
            .ok_or_else(|| invalid(tr("En-tête XML incomplet")))?
            .1
    } else {
        text
    };
    let wrapped = format!("<records>{text}</records>");
    let doc = roxmltree::Document::parse_with_options(
        &wrapped,
        roxmltree::ParsingOptions {
            nodes_limit: 300_000,
            allow_dtd: false,
            ..Default::default()
        },
    )
    .map_err(|e| invalid(e.to_string()))?;
    let mut history = BTreeMap::<u64, _>::new();
    for row in doc.root_element().children().filter(|n| n.is_element()) {
        let tag = row.tag_name().name();
        if tag == "update" {
            continue;
        }
        if !matches!(tag, "template" | "script" | "delete") || history.len() >= MAX_VERSIONS {
            return Err(invalid(tr("Type ou nombre de versions XML incorrect")));
        }
        let mut fields = BTreeMap::new();
        for f in row.children().filter(|f| f.is_element()) {
            if f.children().any(|c| c.is_element())
                || fields
                    .insert(f.tag_name().name(), f.text().unwrap_or_default().trim())
                    .is_some()
            {
                return Err(invalid(tr("Élément XML en double ou imbriqué")));
            }
        }
        let id = fields
            .get("id")
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| invalid(tr("Identifiant de version absent")))?;
        if history.insert(id, (tag, fields)).is_some() {
            return Err(invalid(tr("Identifiant de version en double")));
        }
    }
    let mut entries = BTreeMap::<String, Entry>::new();
    for (tag, fields) in history.into_values() {
        let field = |key| fields.get(key).copied().unwrap_or_default().to_owned();
        let filename = field("filename");
        if filename.is_empty() {
            return Err(invalid(tr("Nom de fichier XML absent")));
        }
        let name = filename.to_ascii_lowercase();
        let version = field("version");
        if tag == "delete" {
            if version.eq_ignore_ascii_case("all") {
                entries.remove(&name);
            } else if let Some(entry) = entries.get_mut(&name) {
                entry.releases.retain(|r| r.info.version != version);
                if entry.releases.is_empty() {
                    entries.remove(&name);
                }
            }
            continue;
        }
        let kind = if tag == "template" {
            Kind::Model
        } else {
            Kind::Script
        };
        let key = Key { kind, filename };
        key.check()?;
        let hash = field("hash").to_ascii_lowercase();
        if hash.len() != 40
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || version.is_empty()
            || version.len() > 100
            || version.contains(['/', '\\', '\0'])
        {
            return Err(invalid(say!(
                "Version ou empreinte XML incorrecte · {}" => "Invalid XML version or hash · {}",
                key.filename
            )));
        }
        let info = Info {
            version,
            date: field("date"),
            authors: field("authors"),
            category: field("category"),
            description: field("description"),
            requires: field("requiresversion"),
            masks: field("filemask"),
            signature: field("idbytes"),
            change_by: field("changeauthor"),
            changes: field("comment"),
            permissions: vec![],
        };
        let payload = if fields.contains_key("updatesversion") || fields.contains_key("diffhash") {
            Payload::Delta(field("updatesversion"))
        } else if let Some(path) = &archive {
            let (stem, ext) = key.filename.rsplit_once('.').unwrap();
            Payload::Archive {
                path: path.clone(),
                member: format!("{stem}.v{}.{ext}", info.version),
            }
        } else {
            Payload::Unavailable
        };
        let entry = entries.entry(name).or_insert_with(|| Entry {
            key: key.clone(),
            releases: Vec::new(),
        });
        if entry.key != key {
            return Err(invalid(tr("Noms de fichiers XML ambigus")));
        }
        entry.releases.push(Release {
            info,
            digest: hash,
            payload,
        });
    }
    if entries.is_empty() || entries.len() > MAX_ITEMS {
        return Err(invalid(tr("Catalogue XML vide ou trop volumineux")));
    }
    for entry in entries.values_mut() {
        entry.releases.reverse();
    }
    Ok(entries.into_values().collect())
}
