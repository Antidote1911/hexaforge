use crate::interface::say;
use crate::interface::tr;
use crate::query::Pattern;
use hexaforge_core::Snapshot;
use hexaforge_models::language::Language;
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub struct Rule {
    pub path: PathBuf,
    language: Language,
    masks: Vec<String>,
    signatures: Vec<Signature>,
    mime: Vec<String>,
    requires_bytes: bool,
}
struct Signature {
    end: bool,
    offset: u64,
    pattern: Pattern,
    label: String,
}
impl Signature {
    fn pattern(txt: &str) -> Option<Self> {
        let (bytes, at) = txt.trim().strip_prefix('[')?.split_once(']')?;
        let pos = at.trim().strip_prefix('@')?.trim();
        let end = pos.starts_with('-');
        let offset = hexaforge_editor::number(pos.strip_prefix('-').unwrap_or(pos)).ok()?;
        Some(Self {
            end,
            offset,
            pattern: Pattern::signature(bytes).ok()?,
            label: txt.to_string(),
        })
    }
    fn template(txt: &str) -> Option<Self> {
        let mut bytes = String::new();
        let mut rest = txt;
        while let Some((before, skip)) = rest.split_once("[+") {
            let (n, after) = skip.split_once(']')?;
            let n = hexaforge_editor::number(n).ok()?;
            if n > 2048 || bytes.len() + before.len() + n as usize * 2 > 8192 {
                return None;
            }
            bytes.push_str(before);
            bytes.push_str(&"??".repeat(n as usize));
            rest = after;
        }
        bytes.push_str(rest);
        Some(Self {
            end: false,
            offset: 0,
            pattern: Pattern::signature(&bytes).ok()?,
            label: txt.to_string(),
        })
    }
    fn matches(&self, source: &Snapshot, origin: u64) -> bool {
        let at = if self.end {
            source.len().checked_sub(self.offset)
        } else {
            origin.checked_add(self.offset)
        };
        at.is_some_and(|at| at >= origin && self.pattern.matches_at(source, at))
    }
}
pub(crate) fn matches_name(pattern: &str, name: &str) -> bool {
    let pattern: Vec<_> = pattern.to_lowercase().chars().collect();
    let name: Vec<_> = name.to_lowercase().chars().collect();
    let (mut i, mut j) = (0, 0);
    let mut star = None;
    while i < name.len() {
        if pattern.get(j) == Some(&'*') {
            star = Some((j, i));
            j += 1;
        } else if pattern.get(j).is_some_and(|&c| c == '?' || c == name[i]) {
            i += 1;
            j += 1;
        } else if let Some((a, b)) = star {
            i = b + 1;
            j = a + 1;
            star = Some((a, i));
        } else {
            return false;
        }
    }
    pattern[j..].iter().all(|&c| c == '*')
}
/// Check every alternative before publishing a new catalogue entry. Legacy
/// catalogues may contain unsupported alternatives, which the reader skips.
pub(crate) fn valid_catalogue_criteria(masks: &str, signature: &str) -> bool {
    if [masks, signature]
        .iter()
        .any(|s| s.len() > 4096 || s.contains("//") || s.chars().any(char::is_control))
    {
        return false;
    }
    let mut count = 0;
    if !masks.trim().is_empty() {
        for mask in masks.split([',', ';']) {
            if mask.trim().is_empty() || mask.contains(['/', '\\']) {
                return false;
            }
            count += 1;
        }
    }
    if !signature.trim().is_empty() {
        for value in signature.split(',') {
            if Signature::template(value.trim()).is_none() {
                return false;
            }
            count += 1;
        }
    }
    count <= 64
}

/// A catalogue mask and signature must both match when both are supplied.
/// Never treat a generic wildcard as a reason to interrupt the editor.
pub(crate) fn catalogue_reason(
    masks: &str,
    signature: &str,
    name: &str,
    source: &Snapshot,
    origin: u64,
) -> Option<String> {
    if [masks, signature]
        .iter()
        .any(|s| s.len() > 4096 || s.contains(['\n', '\r']))
    {
        return None;
    }
    let masks = masks
        .split([',', ';'])
        .map(str::trim)
        .filter(|m| {
            !matches!(
                m.to_ascii_lowercase().as_str(),
                "" | "*" | "*.*" | "*.dat" | "*.bin"
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let signature = signature.split("//").next()?.trim();
    if masks.is_empty() && signature.is_empty() {
        return None;
    }
    let header = format!("// File Mask: {masks}\n// ID Bytes: {signature}");
    Rule::parse(Path::new("catalogue.bt"), &header)?.reason(name, source, origin, "")
}

impl Rule {
    pub fn parse(path: &Path, header: &str) -> Option<Self> {
        let language = Language::from_path(path)?;
        let mut rule = Self {
            language,
            path: path.to_owned(),
            masks: vec![],
            mime: vec![],
            signatures: vec![],
            requires_bytes: false,
        };
        for line in header.trim_start_matches('\u{FEFF}').lines().take(128) {
            let line = line.trim();
            if line.len() > 4096 {
                continue;
            }
            if language == Language::Template {
                let Some((key, value)) = line.strip_prefix("//").and_then(|s| s.split_once(':'))
                else {
                    continue;
                };
                let value = value.split("//").next()?.trim();
                match key.trim().to_ascii_lowercase().as_str() {
                    "file mask" => rule.masks.extend(
                        value
                            .split([',', ';'])
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned),
                    ),
                    "id bytes" if !value.is_empty() => {
                        rule.requires_bytes = true;
                        rule.signatures.extend(
                            value
                                .split(',')
                                .map(str::trim)
                                .filter_map(Signature::template),
                        );
                    }
                    _ => {}
                }
            } else if let Some((key, value)) = pragma(line) {
                match key {
                    "MIME" if value.contains('/') && value != "application/octet-stream" => {
                        rule.mime.push(value.into())
                    }
                    "filename" if !matches!(value, "*.bin" | "*.dat" | "*.*" | "*") => {
                        rule.masks.push(value.into())
                    }
                    "magic" => rule.signatures.extend(Signature::pattern(value)),
                    _ => {}
                }
            }
        }
        if rule.masks.len() + rule.mime.len() + rule.signatures.len() > 64 {
            return None;
        }
        (!rule.masks.is_empty() || !rule.mime.is_empty() || !rule.signatures.is_empty())
            .then_some(rule)
    }
    pub fn reason(&self, name: &str, source: &Snapshot, origin: u64, mime: &str) -> Option<String> {
        let mut info = Vec::new();
        if let Some(m) = self.masks.iter().find(|m| matches_name(m, name)) {
            info.push(say!("masque {m}" => "mask {m}"));
        } else if !self.masks.is_empty() && self.language == Language::Template {
            return None;
        }
        if let Some(s) = self.signatures.iter().find(|s| s.matches(source, origin)) {
            info.push(format!("signature {}", s.label));
        } else if self.requires_bytes {
            return None;
        }
        if self.mime.iter().any(|m| m == mime) {
            info.push(format!("MIME {mime}"));
        }
        (!info.is_empty()).then(|| info.join(" · "))
    }
}
fn pragma(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line
        .strip_prefix("#pragma")?
        .trim()
        .split_once(char::is_whitespace)?;
    Some((name, value.trim().trim_matches('"')))
}

#[derive(Default)]
pub(super) struct Catalog {
    pub installed: Vec<PathBuf>,
    pub rules: Vec<Rule>,
}

pub(super) fn load_all(
    primary: &Path,
    resources: &[PathBuf],
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Catalog> {
    let mut folders = vec![primary.to_owned()];
    for dir in resources {
        folders.push(dir.clone());
        let models = dir.join("models");
        if models.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            folders.push(models);
        }
    }
    let mut catalog = Catalog::default();
    let mut seen = std::collections::BTreeSet::new();
    let total = folders.len() as u64 * 4096;
    let mut bytes = Vec::new();
    for (i, dir) in folders.iter().enumerate() {
        if !dir.exists() || !seen.insert(dir.canonicalize().unwrap_or_else(|_| dir.clone())) {
            continue;
        }
        let mut paths = Vec::new();
        for (index, entry) in fs::read_dir(dir)?.take(2048).enumerate() {
            if !progress(i as u64 * 4096 + index as u64, total) {
                return Err(io::Error::other(tr("Lecture des modèles interrompue")));
            }
            let Ok(entry) = entry else {
                continue;
            };
            let path = entry.path();
            if entry.file_type().is_ok_and(|f| f.is_file()) && Language::from_path(&path).is_some()
            {
                paths.push(path);
            }
        }
        paths.sort();
        for (index, path) in paths.into_iter().enumerate() {
            if !progress(i as u64 * 4096 + 2048 + index as u64, total) {
                return Err(io::Error::other(tr("Lecture des modèles interrompue")));
            }
            bytes.clear();
            if let Ok(file) = fs::File::open(&path)
                && file.take(16384).read_to_end(&mut bytes).is_ok()
                && let Some(rule) = Rule::parse(&path, &String::from_utf8_lossy(&bytes))
            {
                catalog.rules.push(rule);
            }
            // A template without detection metadata is still available for manual use.
            catalog.installed.push(path);
            if catalog.installed.len() == 2048 {
                return Ok(catalog);
            }
        }
    }
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resources_extend_the_library_in_order_without_repeating_roots() -> io::Result<()> {
        let d = tempfile::tempdir()?;
        let root = d.path();
        let other = root.join("pack");
        let models = other.join("models");
        fs::create_dir_all(&models)?;
        for (dir, name) in [(root, "z.bt"), (&other, "b.bt"), (&models, "a.bt")] {
            fs::write(dir.join(name), "// File Mask: *.foo")?;
        }
        fs::write(models.join("manuel.hexpat"), "u8 valeur @ 0;")?;
        let catalog = load_all(
            root,
            &[other.clone(), models.clone(), other.clone()],
            &mut |_, _| true,
        )?;
        assert_eq!(
            catalog
                .rules
                .into_iter()
                .map(|r| r.path)
                .collect::<Vec<_>>(),
            [root.join("z.bt"), other.join("b.bt"), models.join("a.bt")]
        );
        assert_eq!(catalog.installed.len(), 4);
        assert_eq!(catalog.installed[3], models.join("manuel.hexpat"));
        assert!(load_all(root, &[other], &mut |_, _| false).is_err());
        Ok(())
    }
    #[test]
    fn template_masks_require_one_of_the_supplied_signatures() {
        let src = Snapshot::bytes(b"RIFF1234WAVE".to_vec());
        let r=Rule::parse(Path::new("audio.bt"),"// File Mask: *.wav, ?.snd\n// ID Bytes: 52 49 46 46 [+0x4] 57 41 56 45, 80 FE // wave").unwrap();
        assert!(
            r.reason("A.WAV", &src, 0, "")
                .unwrap()
                .contains("signature")
        );
        assert!(r.reason("é.snd", &src, 0, "").is_some());
        assert!(r.reason("cd.snd", &src, 0, "").is_none());
        assert!(
            r.reason("a.wav", &Snapshot::bytes(vec![0x80, 0xfe]), 0, "")
                .is_some()
        );
        assert!(
            r.reason("a.wav", &Snapshot::bytes(vec![0; 4]), 0, "")
                .is_none()
        );
        assert!(matches_name("a*bbb?*c", "axxxbbbec"));
    }
    #[test]
    fn pattern_metadata_uses_offsets_and_ignores_generic_fallbacks() {
        let src = Snapshot::bytes(b"foo-XYZ".to_vec());
        let r = Rule::parse(
            Path::new("x.pat"),
            "#pragma MIME image/png\n#pragma magic [58 5? 5A] @ -3\n#pragma filename *.xyz",
        )
        .unwrap();
        assert_eq!(
            r.reason("a.xyz", &src, 0, "image/png")
                .unwrap()
                .split(" · ")
                .count(),
            3
        );
        assert!(r.reason("a.bin", &src, 0, "").is_some());
        assert!(
            Rule::parse(
                Path::new("x.hexpat"),
                "#pragma MIME application/octet-stream\n#pragma filename *.bin"
            )
            .is_none()
        );
        assert!(Rule::parse(Path::new("x.hexpat"), "#pragma magic [?? ??] @ 0").is_none());
        assert!(Rule::parse(Path::new("x.bt"), "// ID Bytes: [+999999999] 00").is_none());
    }
}
