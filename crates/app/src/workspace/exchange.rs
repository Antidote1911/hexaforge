use super::*;
use crate::interface::tr;
use crate::workspace::Kind;
use std::{
    collections::HashMap,
    fmt::Write as _,
    fs::File,
    io::{Read, Write},
};

const MAX_SIZE: u64 = 2 << 20;
const EDITOR: &str = "hex.builtin.view.hex_editor.name";
const TREE: &str = "hex.builtin.view.pattern_data.name";
const FIELDS: &[(Kind, &str)] = &[
    (Inspector, "hex.builtin.view.data_inspector.name"),
    (Bookmarks, "hex.builtin.view.bookmarks.name"),
    (Models, "hex.builtin.view.pattern_editor.name"),
    (Analysis, "hex.builtin.view.information.name"),
    (Comparison, "hex.diffing.view.diff.name"),
    (Results, "hex.builtin.view.find.name"),
];
const META: &str = "; HexaForge=";
pub fn is_layout(path: &Path) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("hexlyt"))
}
#[derive(Default)]
struct Region {
    pos: Option<[f32; 2]>,
    size: Option<[f32; 2]>,
    docked: bool,
}
fn pair(value: &str) -> Option<[f32; 2]> {
    let (a, b) = value.split_once(',')?;
    let a = a.trim().parse::<i32>().ok()?;
    let b = b.trim().parse::<i32>().ok()?;
    Some([a as f32, b as f32])
}
fn parse(s: &str, name: &str) -> io::Result<Workspace> {
    let mut list = HashMap::<&str, Region>::new();
    let mut active = HashMap::new();
    let mut current = None;
    let mut general = false;
    for line in s.lines().map(str::trim) {
        if let Some(raw) = line.strip_prefix(META) {
            let mut workspace: Workspace = serde_json::from_str(raw)?;
            workspace.normalize();
            return Ok(workspace);
        }
        if line.starts_with('[') {
            current = line
                .strip_prefix("[Window][###")
                .and_then(|v| v.strip_suffix(']'));
            general = line == "[ImHex][General]";
        } else if let Some((key, value)) = line.split_once('=') {
            if let Some(id) = current {
                let r = list.entry(id).or_default();
                match key {
                    "Pos" => r.pos = pair(value),
                    "Size" => r.size = pair(value),
                    "DockId" => r.docked = true,
                    _ => {}
                }
            } else if general {
                active.insert(key, value == "1");
            }
        }
    }
    if !list.contains_key(EDITOR) && !active.contains_key(EDITOR) {
        return Err(io::Error::other(tr("Disposition .hexlyt non reconnue")));
    }
    let mut w = Workspace {
        name: name.into(),
        ..Default::default()
    };
    let viewport = list.get(EDITOR).and_then(|r| r.pos).unwrap_or_default();
    for &(kind, key) in FIELDS {
        let slot = w.slot(kind);
        slot.visible = active.get(key).copied().unwrap_or(false);
        if let Some(r) = list.get(key) {
            let pos = r.pos.unwrap_or_default();
            if r.docked {
                slot.edge = if kind.vertical() {
                    if pos[0] < viewport[0] { Left } else { Right }
                } else if pos[1] < viewport[1] {
                    Top
                } else {
                    Bottom
                };
                if let Some([width, height]) = r.size {
                    slot.size = if kind.vertical() { width } else { height };
                }
            } else {
                slot.edge = Floating;
                slot.position = pos;
                if let Some(size) = r.size {
                    slot.window = size;
                }
            }
        }
    }
    if !w.slot(Inspector).visible && active.get(TREE) == Some(&true) {
        w.slot(Inspector).visible = true;
        w.tree = true;
    }
    w.normalize();
    Ok(w)
}
pub(super) fn load(path: &Path) -> io::Result<Workspace> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier de disposition attendu")));
    }
    let mut body = String::new();
    File::open(path)?
        .take(MAX_SIZE + 1)
        .read_to_string(&mut body)?;
    if body.len() as u64 > MAX_SIZE {
        return Err(io::Error::other(tr("Disposition supérieure à 2 Mio")));
    }
    parse(
        &body,
        &path.file_stem().unwrap_or_default().to_string_lossy(),
    )
}
fn window(out: &mut String, id: &str, r: Rect, node: Option<u32>) {
    writeln!(
        out,
        "[Window][###{id}]\nPos={:.0},{:.0}\nSize={:.0},{:.0}\nCollapsed=0",
        r.min.x,
        r.min.y,
        r.width(),
        r.height()
    )
    .unwrap();
    if let Some(node) = node {
        writeln!(out, "DockId=0x{node:08X},0").unwrap();
    }
    out.push('\n');
}
fn write_node(out: &mut String, parent: u32, id: u32, size: Vec2, split: &str, level: usize) {
    let prefix = "  ".repeat(level);
    writeln!(
        out,
        "{prefix}DockNode ID=0x{id:08X} Parent=0x{parent:08X} SizeRef={:.0},{:.0}{split}",
        size.x, size.y
    )
    .unwrap();
}
fn encode(w: &Workspace) -> io::Result<String> {
    let mut out = format!(
        "{META}{}\n\n[Window][ImHexDockSpace]\nPos=0,38\nSize=1560,950\nCollapsed=0\n\n",
        serde_json::to_string(w)?
    );
    let mut available = Rect::from_min_size(pos2(0., 38.), vec2(1560., 950.));
    let key = |s: &Slot| {
        if s.kind == Inspector && w.tree {
            Some(TREE)
        } else {
            FIELDS.iter().find(|f| s.kind == f.0).map(|f| f.1)
        }
    };
    let mut edges = vec![];
    for s in w.slots.iter().filter(|s| s.visible) {
        let Some(id) = key(s) else {
            continue;
        };
        if s.edge == Floating {
            window(
                &mut out,
                id,
                Rect::from_min_size(s.position.into(), s.window.into()),
                None,
            );
        } else {
            edges.push((*s, id));
        }
    }
    let split = |idx: usize| match edges.get(idx).map(|(s, _)| s.edge) {
        Some(Left | Right) => " Split=X",
        Some(Top | Bottom) => " Split=Y",
        _ => "",
    };
    let mut parent = 0x81A8BB71;
    let mut nodes = format!(
        "[Docking][Data]\nDockSpace ID=0x{parent:08X} Window=0xF9B0A590 Pos=0,38 Size=1560,950{}\n",
        split(0)
    );
    let mut trailing = vec![];
    for (i, (s, id)) in edges.iter().enumerate() {
        let mut r = available;
        let width = s.size.min(available.width() * 0.43);
        let height = s.size.min(available.height() * 0.40);
        match s.edge {
            Left => {
                r.set_width(width);
                available.min.x = r.max.x + 2.;
            }
            Right => {
                r.min.x = r.max.x - width;
                available.max.x = r.min.x - 2.;
            }
            Top => {
                r.set_height(height);
                available.min.y = r.max.y + 2.;
            }
            Bottom => {
                r.min.y = r.max.y - height;
                available.max.y = r.min.y - 2.;
            }
            Floating => unreachable!(),
        }
        let pane = (2 * i + 1) as u32;
        let next = pane + 1;
        window(&mut out, id, r, Some(pane));
        let mut node = String::new();
        write_node(&mut node, parent, pane, r.size(), "", i + 1);
        if matches!(s.edge, Left | Top) {
            nodes.push_str(&node);
        } else {
            trailing.push(node);
        }
        write_node(
            &mut nodes,
            parent,
            next,
            available.size(),
            split(i + 1),
            i + 1,
        );
        parent = next;
    }
    for node in trailing.into_iter().rev() {
        nodes.push_str(&node);
    }
    window(&mut out, EDITOR, available, Some(parent));
    writeln!(out, "{nodes}\n[ImHex][General]\n{EDITOR}=1").unwrap();
    for id in FIELDS.iter().map(|f| f.1).chain([TREE]) {
        let visible = w.slots.iter().any(|s| s.visible && key(s) == Some(id));
        writeln!(out, "{id}={}", u8::from(visible)).unwrap();
    }
    out.push_str("MainWindowSize=1560,988\n");
    Ok(out)
}
pub(super) fn save(path: &Path, w: &Workspace) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other(tr("Dossier parent absent")))?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    tmp.write_all(encode(w)?.as_bytes())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_layout_formats_agree_on_inspector_anchor_and_visibility() -> io::Result<()> {
        let mut w = Workspace::default();
        w.slot(Inspector).edge = Left;
        w.slot(Bookmarks).visible = true;
        w.slot(Bookmarks).edge = Floating;
        w.slot(Explorer).visible = true;
        let output = encode(&w)?;
        assert_eq!(parse(&output, "test")?, w);
        let mut from_ini = parse(output.split_once('\n').unwrap().1, "import")?;
        assert_eq!(from_ini.slot(Inspector).edge, Left);
        assert!(from_ini.slot(Bookmarks).visible);
        assert_eq!(from_ini.slot(Bookmarks).edge, Floating);
        assert!(!from_ini.slot(Explorer).visible);
        assert!(parse("[ImHex][General]\nunknown=1", "invalide").is_err());
        Ok(())
    }
}
