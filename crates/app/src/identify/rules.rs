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
            info.push(format!("masque {m}"));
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

pub fn load(folder: &Path, progress: &mut dyn FnMut(u64, u64) -> bool) -> io::Result<Vec<Rule>> {
    if !folder.exists() {
        return Ok(vec![]);
    }
    let mut rules = Vec::new();
    let mut bytes = Vec::new();
    for (i, entry) in fs::read_dir(folder)?.take(2048).enumerate() {
        if !progress(i as u64, 2048) {
            return Err(io::Error::other("Lecture des modèles interrompue"));
        }
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_ok_and(|f| f.is_file())
            || Language::from_path(&entry.path()).is_none()
        {
            continue;
        }
        bytes.clear();
        let Ok(f) = fs::File::open(entry.path()) else {
            continue;
        };
        if f.take(16384).read_to_end(&mut bytes).is_err() {
            continue;
        }
        if let Some(r) = Rule::parse(&entry.path(), &String::from_utf8_lossy(&bytes)) {
            rules.push(r);
        }
    }
    rules.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(rules)
}

#[cfg(test)]
mod tests {
    use super::*;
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
