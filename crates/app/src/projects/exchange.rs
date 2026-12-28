use super::{
    Folder, Manifest, Path, PathBuf,
    storage::{self, View},
};
use crate::interface::tr;
use quick_xml::escape::escape;
use roxmltree::{Document, Node, ParsingOptions};
use std::{
    fmt::Write as _,
    fs,
    io::{self, Write},
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Project,
    Linked,
    Workspace,
}
impl Format {
    pub fn extension(self) -> &'static str {
        if self == Self::Workspace {
            "1wk"
        } else {
            "1pj"
        }
    }
}
pub fn foreign(p: &Path) -> bool {
    p.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("1wk") || s.eq_ignore_ascii_case("1pj"))
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
fn xml<'a>(bytes: &'a [u8], name: &str) -> io::Result<Document<'a>> {
    let s =
        std::str::from_utf8(bytes).map_err(|_| invalid(tr("Le projet XML doit être en UTF-8")))?;
    let doc = Document::parse_with_options(
        s,
        ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100000,
            ..Default::default()
        },
    )
    .map_err(|e| invalid(&e.to_string()))?;
    let root = doc.root_element();
    if !root.has_tag_name(name) || root.attribute("version") != Some("1.0") {
        return Err(invalid(tr("Type ou version de projet XML inconnu")));
    }
    Ok(doc)
}
fn flag(value: Option<&str>, fallback: bool) -> bool {
    value.map_or(fallback, |v| matches!(v.trim(), "true" | "1"))
}
fn path(root: &Path, text: &str) -> io::Result<PathBuf> {
    let s = text.trim();
    let s = s
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(s);
    if s.trim().is_empty() {
        return Err(invalid(tr("Chemin vide dans le projet")));
    }
    #[cfg(unix)]
    let s = s.replace('\\', "/");
    let full = root.join(s);
    Ok(full.canonicalize().unwrap_or(full))
}
fn members(
    node: Node<'_, '_>,
    root: &Path,
    group: &str,
    depth: usize,
    data: &mut Manifest,
) -> io::Result<()> {
    if depth > 32 {
        return Err(invalid(tr("Trop de dossiers imbriqués")));
    }
    for item in node.children().filter(Node::is_element) {
        match item.tag_name().name() {
            "file" => {
                let p = path(root, item.text().unwrap_or_default())?;
                let i = data.add(p, None)?;
                data.members[i].group = group.into();
            }
            "folder" => {
                if let Some(dir) = item.attribute("dir") {
                    let mask = item.attribute("filter").unwrap_or_default().trim();
                    data.folders.push(Folder {
                        path: path(root, dir)?,
                        mask: if mask.is_empty() {
                            "*".into()
                        } else {
                            mask.into()
                        },
                        recursive: flag(item.attribute("subdirs"), false),
                    });
                } else {
                    let name = item.attribute("name").unwrap_or_default();
                    if name.trim().is_empty() || name.len() > 512 {
                        return Err(invalid(tr("Nom de dossier invalide")));
                    }
                    let next = if group.is_empty() {
                        name.into()
                    } else {
                        format!("{group}/{name}")
                    };
                    if !data.groups.contains(&next) {
                        data.groups.push(next.clone());
                    }
                    members(item, root, &next, depth + 1, data)?;
                }
            }
            _ => {}
        }
        if data.groups.len() > 512 || data.folders.len() > storage::MAX_FOLDERS {
            return Err(invalid(tr("Trop de dossiers dans le projet")));
        }
    }
    Ok(())
}
fn workspace(bytes: &[u8], root: &Path, data: &mut Manifest) -> io::Result<()> {
    let doc = xml(bytes, "_010editor_workspace")?;
    for f in doc.descendants().filter(|n| {
        n.has_tag_name("file") && n.parent().is_some_and(|p| p.has_tag_name("tabgroup"))
    }) {
        let Some(text) = f.text().filter(|s| !s.trim().is_empty()) else {
            continue;
        };
        let p = path(root, text)?;
        let idx = data.add(p, None)?;
        let active = flag(f.attribute("active"), false);
        if active || data.active.is_none() && flag(f.attribute("selected"), false) {
            data.active = Some(idx);
        }
        let m = &mut data.members[idx];
        if m.open && !active {
            continue;
        }
        let number = |key| {
            f.attribute(key)
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or_default()
        };
        let pos = number("cursorPos");
        let start = number("selStart");
        let size = number("selSize");
        let (offset, anchor) = if size == 0 {
            (pos, None)
        } else {
            let last = start
                .checked_add(size - 1)
                .ok_or_else(|| invalid(tr("Sélection XML hors limites")))?;
            if pos <= start {
                (start, Some(last))
            } else {
                (last, Some(start))
            }
        };
        m.view = Some(View::positioned(
            offset,
            anchor,
            flag(f.attribute("readonly"), false),
        ));
        m.open = true;
    }
    Ok(())
}
pub(super) fn definition(root: &Path, bytes: &[u8]) -> io::Result<Manifest> {
    if bytes.len() as u64 > storage::MAX_JSON {
        return Err(invalid(tr("Définition supérieure à 16 Mio")));
    }
    let mut data = Manifest::default();
    let doc = xml(bytes, "_010editor_project")?;
    let node = doc.root_element();
    let option = |tag: &str, default| {
        flag(
            node.children()
                .find(|c| c.has_tag_name(tag))
                .and_then(|c| c.text()),
            default,
        )
    };
    data.auto_save = option("auto_save", false);
    data.relative = option("relative_paths", true);
    data.workspace = option("include_workspace", false);
    members(node, root, "", 0, &mut data)?;
    data.validate()?;
    Ok(data)
}
pub fn parse(p: &Path, bytes: &[u8]) -> io::Result<Manifest> {
    let root = p
        .parent()
        .ok_or_else(|| invalid(tr("Dossier parent absent")))?;
    let mut data = Manifest::default();
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("1wk")) {
        workspace(bytes, root, &mut data)?;
    } else {
        data = definition(root, bytes)?;
        if data.workspace {
            let linked = p.with_extension("1wk");
            if linked.try_exists()? {
                workspace(&storage::read_bytes(&linked)?, root, &mut data)?;
            }
        }
    }
    data.validate()?;
    Ok(data)
}
fn string(p: &Path) -> io::Result<&str> {
    p.to_str()
        .ok_or_else(|| invalid(tr("Un chemin ne peut pas être écrit en UTF-8")))
}
fn text(p: &Path) -> io::Result<String> {
    let s = string(p)?;
    if s.chars().any(|c| c.is_control()) || s.trim() != s {
        return Err(invalid(tr(
            "Le chemin contient un caractère incompatible avec le format XML",
        )));
    }
    Ok(escape(s).into_owned())
}
fn relative(root: &Path, p: &Path, enabled: bool) -> io::Result<String> {
    if enabled && let Ok(short) = p.strip_prefix(root) {
        return if short.as_os_str().is_empty() {
            Ok(".".into())
        } else {
            text(short)
        };
    }
    text(p)
}
const HEADER: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";
fn write_group(
    buf: &mut String,
    data: &Manifest,
    root: &Path,
    group: &str,
    depth: usize,
) -> io::Result<()> {
    if depth > 32 {
        return Err(invalid(tr("Trop de dossiers imbriqués")));
    }
    let indent = " ".repeat(depth + 1);
    for g in &data.groups {
        let (parent, leaf) = g.rsplit_once('/').unwrap_or(("", g));
        if parent != group {
            continue;
        }
        if leaf.is_empty() {
            return Err(invalid(tr("Le groupe doit avoir un nom")));
        }
        writeln!(
            buf,
            "{indent}<folder name=\"{}\" open=\"true\">",
            escape(leaf)
        )
        .unwrap();
        write_group(buf, data, root, g, depth + 1)?;
        writeln!(buf, "{indent}</folder>").unwrap();
    }
    for m in data.members.iter().filter(|m| m.group == group) {
        writeln!(
            buf,
            "{indent}<file>{}</file>",
            relative(root, &m.path, data.relative)?
        )
        .unwrap();
    }
    Ok(())
}
pub(super) fn project_xml(data: &Manifest, root: &Path, linked: bool) -> io::Result<String> {
    let mut buf = format!(
        "{HEADER}<_010editor_project version=\"1.0\">\n <include_workspace>{linked}</include_workspace>\n <relative_paths>{}</relative_paths>\n <auto_save>{}</auto_save>\n",
        data.relative, data.auto_save
    );
    for g in &data.groups {
        if let Some((parent, _)) = g.rsplit_once('/')
            && !data.groups.iter().any(|h| h == parent)
        {
            return Err(invalid(tr(
                "Créez les dossiers parents avant d’exporter des groupes imbriqués",
            )));
        }
    }
    for d in &data.folders {
        let name = string(Path::new(d.path.file_name().unwrap_or_default()))?;
        writeln!(
            buf,
            " <folder name=\"{}\" open=\"false\" dir=\"{}\" filter=\"{}\" subdirs=\"{}\"></folder>",
            escape(name),
            relative(root, &d.path, data.relative)?,
            escape(&d.mask),
            d.recursive
        )
        .unwrap();
    }
    write_group(&mut buf, data, root, "", 0)?;
    buf.push_str("</_010editor_project>\n");
    Ok(buf)
}
fn workspace_xml(data: &Manifest) -> io::Result<String> {
    let mut buf = format!(
        "{HEADER}<_010editor_workspace version=\"1.0\">\n <window layoutHorizontal=\"true\">\n  <tabgroup size=\"640\">\n"
    );
    let active = data
        .active
        .filter(|&i| data.members[i].open)
        .or_else(|| data.members.iter().position(|m| m.open));
    for (i, m) in data.members.iter().enumerate().filter(|(_, m)| m.open) {
        let (pos, anchor, locked) = m.view.as_ref().map(View::position).unwrap_or_default();
        let start = anchor.map_or(pos, |other| other.min(pos));
        let size = anchor.map_or(0, |other| other.abs_diff(pos).saturating_add(1));
        let selected = active == Some(i);
        writeln!(buf,"   <file selected=\"{selected}\" active=\"{selected}\" readonly=\"{locked}\" scrollX=\"0\" scrollY=\"0\" cursorPos=\"{pos}\" selStart=\"{start}\" selSize=\"{size}\" selColumnStart=\"-1\" selColumnSize=\"-1\">\n    \"{}\"\n   </file>",text(&m.path)?).unwrap();
    }
    buf.push_str("  </tabgroup>\n </window>\n</_010editor_workspace>\n");
    Ok(buf)
}
pub(super) fn stage(root: &Path, body: String) -> io::Result<NamedTempFile> {
    if body.len() as u64 > storage::MAX_JSON {
        return Err(invalid(tr("Export supérieur à 16 Mio")));
    }
    let mut tmp = NamedTempFile::new_in(root)?;
    tmp.write_all(body.as_bytes())?;
    tmp.as_file().sync_all()?;
    Ok(tmp)
}
pub fn export(data: &Manifest, path: &Path, format: Format) -> io::Result<()> {
    data.validate()?;
    if data
        .members
        .iter()
        .any(|m| m.mapped.is_some() && (m.open || format != Format::Workspace))
    {
        return Err(invalid(tr(
            "Une image importée doit être exportée en binaire avant le transfert vers 010 Editor",
        )));
    }
    let root = path
        .parent()
        .ok_or_else(|| invalid(tr("Dossier parent absent")))?;
    let linked = path.with_extension("1wk");
    if path.try_exists()? || format == Format::Linked && linked.try_exists()? {
        return Err(invalid(tr(
            "Choisissez un nom libre pour le projet et son espace de travail",
        )));
    }
    let primary = stage(
        root,
        match format {
            Format::Workspace => workspace_xml(data)?,
            _ => project_xml(data, root, format == Format::Linked)?,
        },
    )?;
    if format == Format::Linked {
        let tmp = stage(root, workspace_xml(data)?)?;
        let workspace = tmp.persist_noclobber(&linked).map_err(|e| e.error)?;
        if let Err(e) = primary.persist_noclobber(path) {
            if fs::read(&linked).ok().as_deref() == Some(workspace_xml(data)?.as_bytes()) {
                drop(workspace);
                let _ = fs::remove_file(linked);
            }
            return Err(e.error);
        }
    } else {
        primary.persist_noclobber(path).map_err(|e| e.error)?;
    }
    Ok(())
}
