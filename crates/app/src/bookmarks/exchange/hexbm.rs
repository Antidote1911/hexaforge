use super::*;
use crate::interface::say;
use std::collections::HashSet;

#[derive(Deserialize)]
struct FileData {
    bookmarks: Vec<Entry>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    name: String,
    comment: String,
    color: u32,
    region: Region,
    locked: bool,
    id: Option<u64>,
    highlight_visible: Option<bool>,
    #[serde(default)]
    base_address: u64,
    hexaforge: Option<Extra>,
}
#[derive(Serialize, Deserialize)]
struct Region {
    address: u64,
    size: u64,
}

#[derive(Serialize, Deserialize)]
struct Extra {
    fg: [u8; 3],
    type_name: String,
    big: bool,
    follow: bool,
    quick: bool,
    auto_bg: bool,
    auto_fg: bool,
    array: Option<u64>,
}
impl Default for Extra {
    fn default() -> Self {
        Self {
            fg: [235, 247, 255],
            type_name: String::new(),
            big: false,
            follow: false,
            quick: false,
            auto_bg: false,
            auto_fg: false,
            array: None,
        }
    }
}
pub(super) fn read(data: &[u8], len: u64) -> io::Result<Vec<Mark>> {
    let file: FileData = serde_json::from_slice(data)?;
    file.bookmarks
        .into_iter()
        .enumerate()
        .map(|(i, e)| {
            let start = e.region.address.wrapping_sub(e.base_address);
            let span = span(start, e.region.size, len).map_err(|err| {
                io::Error::other(say!("Signet {} — {err}" => "Bookmark {} — {err}", i + 1))
            })?;
            let [r, g, b, a] = e.color.to_le_bytes();
            let extra = e.hexaforge.unwrap_or_default();
            Ok(Mark {
                name: e.name,
                note: e.comment,
                span,
                bg: [r, g, b],
                fg: extra.fg,
                hidden: !e.highlight_visible.unwrap_or(true),
                locked: e.locked,
                quick: extra.quick,
                follow: extra.follow,
                big: extra.big,
                type_name: extra.type_name,
                attributes: Attributes {
                    id: e.id,
                    alpha: Some(a),
                    auto_bg: extra.auto_bg,
                    auto_fg: extra.auto_fg,
                    array: extra.array,
                },
            })
        })
        .collect()
}
pub(super) fn write(
    out: &mut dyn Write,
    marks: &[Mark],
    base: Base,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<()> {
    let reserved: HashSet<_> = marks.iter().filter_map(|m| m.attributes.id).collect();
    let mut used = HashSet::new();
    let mut next = 0;
    out.write_all(b"{\"bookmarks\":[\n")?;
    for (i, m) in marks.iter().enumerate() {
        checkpoint(i, marks.len(), progress)?;
        if i > 0 {
            out.write_all(b",\n")?;
        }
        let id = m
            .attributes
            .id
            .filter(|id| used.insert(*id))
            .unwrap_or_else(|| {
                while reserved.contains(&next) {
                    next += 1;
                }
                next += 1;
                next - 1
            });
        let [r, g, b] = m.bg;
        let entry = Entry {
            name: m.name.clone(),
            comment: m.note.clone(),
            color: u32::from_le_bytes([r, g, b, m.attributes.alpha.unwrap_or(255)]),
            region: Region {
                address: base.display(m.span.start),
                size: m.span.end - m.span.start,
            },
            locked: m.locked,
            id: Some(id),
            highlight_visible: Some(!m.hidden),
            base_address: base.0,
            hexaforge: Some(Extra {
                fg: m.fg,
                type_name: m.type_name.clone(),
                big: m.big,
                follow: m.follow,
                quick: m.quick,
                auto_bg: m.attributes.auto_bg,
                auto_fg: m.attributes.auto_fg,
                array: m.attributes.array,
            }),
        };
        serde_json::to_writer(&mut *out, &entry)?;
    }
    out.write_all(b"\n]}\n")
}
