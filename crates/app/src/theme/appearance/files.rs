//! Themes kept as separate JSON files, next to the built-in ones.
//!
//! A file can define all twelve colours, or only a few on top of a built-in
//! theme named in `base`. Files are read again while the page is open, so an
//! edit in a text editor shows up without a restart.
use super::*;
use crate::interface::say;
use crate::interface::{Language, tr};
use std::{cell::RefCell, collections::BTreeMap};

pub(super) const LIMIT: u64 = 64 << 10;
const MAX_FILES: usize = 128;
const REFRESH: Duration = Duration::from_secs(2);
pub(super) const KEYS: [&str; 12] = [
    "background",
    "panel",
    "surface",
    "border",
    "text",
    "muted",
    "accent",
    "selection",
    "warning",
    "value",
    "row",
    "zero",
];

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Definition {
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<String>,
    colors: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    corners: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    compact: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sizes: Option<[u8; 4]>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn color(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim().strip_prefix('#')?;
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(hex, 16).ok().map(rgb)
}

impl Definition {
    fn palette(&self) -> io::Result<Swatches> {
        let base = self
            .base
            .as_ref()
            .map(|name| {
                THEMES
                    .iter()
                    .find(|t| {
                        let name = name.trim().to_lowercase();
                        let _english = Language::En.enter();
                        t.0.to_lowercase() == name || tr(t.0).to_lowercase() == name
                    })
                    .map(|t| t.1)
                    .ok_or_else(|| {
                        invalid(
                            say!("Thème de base inconnu · {name}" => "Unknown base theme · {name}"),
                        )
                    })
            })
            .transpose()?;
        if let Some(key) = self.colors.keys().find(|k| !KEYS.contains(&k.as_str())) {
            return Err(invalid(
                say!("Couleur inconnue · {key}" => "Unknown color · {key}"),
            ));
        }
        let mut palette = base.unwrap_or_default();
        for (slot, key) in palette.iter_mut().zip(KEYS) {
            match self.colors.get(key) {
                Some(text) => {
                    *slot = color(text).ok_or_else(|| {
                        invalid(say!("{key} · couleur #RRVVBB attendue, {text} trouvé" => "{key} · expected a #RRGGBB color, found {text}"))
                    })?;
                }
                None if base.is_none() => {
                    return Err(invalid(say!(
                        "{key} manquant · ajoutez-le ou indiquez un thème « base »" => "{key} missing · add it or specify a “base” theme"
                    )));
                }
                None => {}
            }
        }
        Ok(palette)
    }
}

pub(super) fn parse(bytes: &[u8], current: &ThemeFile) -> io::Result<(String, ThemeFile)> {
    let raw: serde_json::Value = serde_json::from_slice(bytes)?;
    // Files exported before named themes hold the raw palette.
    let (name, theme) = if raw.get("palette").is_some() {
        (String::new(), serde_json::from_value(raw)?)
    } else {
        let d: Definition = serde_json::from_value(raw)?;
        let theme = ThemeFile {
            palette: d.palette()?,
            corners: d.corners.unwrap_or(current.corners),
            compact: d.compact.unwrap_or(current.compact),
            sizes: d.sizes.unwrap_or(current.sizes),
        };
        (d.name.trim().chars().take(48).collect(), theme)
    };
    theme.validate()?;
    Ok((name, theme))
}

pub(super) fn read(path: &Path, current: &ThemeFile) -> io::Result<(String, ThemeFile)> {
    let file = fs::File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() || meta.len() > LIMIT {
        return Err(invalid(tr("Fichier de thème invalide")));
    }
    let mut bytes = Vec::new();
    file.take(LIMIT).read_to_end(&mut bytes)?;
    let (mut name, theme) = parse(&bytes, current)?;
    if name.is_empty() {
        name = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    Ok((name, theme))
}

pub(super) fn write(name: &str, theme: &ThemeFile) -> io::Result<Vec<u8>> {
    let colors = KEYS
        .iter()
        .zip(theme.palette)
        .map(|(key, [r, g, b])| ((*key).to_owned(), format!("#{r:02x}{g:02x}{b:02x}")))
        .collect();
    let mut bytes = serde_json::to_vec_pretty(&Definition {
        name: name.trim().to_owned(),
        colors,
        corners: Some(theme.corners),
        compact: Some(theme.compact),
        sizes: Some(theme.sizes),
        ..Default::default()
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub(super) fn folder() -> io::Result<PathBuf> {
    config::path("themes")
}

/// Add a theme to the user's folder without replacing an existing file.
pub(super) fn add(dir: &Path, name: &str, theme: &ThemeFile) -> io::Result<PathBuf> {
    let stem = name
        .trim()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .to_lowercase();
    if stem.trim_matches('-').is_empty() {
        return Err(invalid(tr("Donnez un nom au thème")));
    }
    fs::create_dir_all(dir)?;
    // The prefix avoids the names reserved by Windows.
    let path = dir.join(format!("theme-{stem}.json"));
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    io::Write::write_all(&mut tmp, &write(name, theme)?)?;
    tmp.persist_noclobber(&path).map_err(|e| {
        if e.error.kind() == io::ErrorKind::AlreadyExists {
            invalid(say!("Un thème porte déjà ce nom · {}" => "A theme already has this name · {}", path.display()))
        } else {
            e.error
        }
    })?;
    Ok(path)
}

#[derive(Clone)]
pub(super) struct External {
    pub name: String,
    pub path: PathBuf,
    pub theme: Result<Swatches, String>,
}

pub(super) fn scan(dirs: &[PathBuf]) -> Vec<External> {
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<_> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| matches!(e.to_lowercase().as_str(), "json" | "hextheme"))
            })
            .collect();
        paths.sort();
        for path in paths {
            if found.len() == MAX_FILES {
                return found;
            }
            let (name, theme) = match read(&path, &ThemeFile::default()) {
                Ok((name, theme)) => (name, Ok(theme.palette)),
                Err(e) => (
                    path.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                    Err(e.to_string()),
                ),
            };
            found.push(External { name, path, theme });
        }
    }
    found.sort_by_key(|t| t.name.to_lowercase());
    found
}

thread_local! {
    static LIST: RefCell<(Option<Instant>, Vec<External>)> = const { RefCell::new((None, Vec::new())) };
}

pub(super) fn refresh() {
    LIST.with_borrow_mut(|list| list.0 = None);
}

pub(super) fn list(ctx: &Context) -> Vec<External> {
    ctx.request_repaint_after(REFRESH);
    LIST.with_borrow_mut(|(last, list)| {
        if last.is_none_or(|t| t.elapsed() >= REFRESH) {
            let dirs: Vec<_> = folder()
                .into_iter()
                .chain(
                    crate::locations::resources()
                        .into_iter()
                        .map(|p| p.join("themes")),
                )
                .collect();
            *list = scan(&dirs);
            *last = Some(Instant::now());
        }
        list.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_and_full_themes_are_read_and_mistakes_are_named() {
        let current = ThemeFile::default();
        let (name, t) = parse(
            br##"{"name":"Mien","base":"papier","colors":{"accent":"#B00020"}}"##,
            &current,
        )
        .unwrap();
        let paper = THEMES.iter().find(|t| t.0 == "Papier").unwrap().1;
        assert_eq!((name.as_str(), t.palette[6]), ("Mien", [0xb0, 0, 0x20]));
        assert_eq!(t.palette[..6], paper[..6]);
        assert_eq!(t.sizes, current.sizes);
        for (json, message) in [
            (r##"{"colors":{"text":"#ffffff"}}"##, "background"),
            (
                r##"{"base":"Papier","colors":{"texte":"#ffffff"}}"##,
                "texte",
            ),
            (r##"{"base":"Papier","colors":{"text":"blanc"}}"##, "blanc"),
            (r##"{"base":"Inconnu"}"##, "Inconnu"),
            (r##"{"base":"Papier","corners":99}"##, "Arrondi"),
            (r##"{"base":"Papier","couleurs":{}}"##, "couleurs"),
        ] {
            let error = parse(json.as_bytes(), &current).err().unwrap().to_string();
            assert!(error.contains(message), "{error}");
        }
    }

    #[test]
    fn saved_themes_round_trip_and_never_replace_a_file() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let folder = dir.path().join("themes");
        let mut theme = ThemeFile {
            corners: 7,
            ..Default::default()
        };
        theme.palette[0] = [1, 2, 3];
        let path = add(&folder, " Été / nuit ", &theme)?;
        assert_eq!(path.parent(), Some(folder.as_path()));
        assert!(read(&path, &ThemeFile::default())? == ("Été / nuit".into(), theme.clone()));
        let before = fs::read(&path)?;
        assert!(add(&folder, "Été / nuit", &ThemeFile::default()).is_err());
        assert_eq!(fs::read(&path)?, before);
        assert!(add(&folder, " ../ ", &theme).is_err());
        // The former export format stays readable.
        let old = folder.join("ancien.json");
        fs::write(&old, serde_json::to_vec(&theme)?)?;
        assert!(read(&old, &ThemeFile::default())? == ("ancien".into(), theme));
        fs::write(folder.join("cassé.json"), "{")?;
        fs::write(folder.join("notes.txt"), "{")?;
        let list = scan(&[folder, dir.path().join("absent")]);
        assert_eq!(list.len(), 3);
        assert_eq!(list.iter().filter(|t| t.theme.is_err()).count(), 1);
        Ok(())
    }

    #[test]
    fn shipped_examples_are_valid() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/themes");
        let list = scan(&[dir]);
        assert_eq!(list.len(), 2);
        for t in list {
            assert!(t.theme.is_ok(), "{} · {:?}", t.name, t.theme);
        }
    }
}
