mod structured;
mod style;
#[cfg(test)]
mod tests;
mod ui;

use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, documents::Completion, job::Job};
use hexaforge_core::Snapshot;
use hexaforge_editor::text::{Decoder, Encoding};
use std::{
    io::{self, Read, Write},
    ops::Range,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub use style::Profiles;
use style::{Language, Style};
pub use ui::Form;

const MAX_INPUT: u64 = 1 << 20;
const MAX_OUTPUT: usize = 8 << 20;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

fn check(progress: Progress<'_>, percent: u64) -> io::Result<()> {
    if progress(percent, 100) {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            tr("Formatage annulé"),
        ))
    }
}
fn read_limited(reader: impl Read, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::other(tr(
            "Sortie de clang-format trop volumineuse",
        )));
    }
    Ok(bytes)
}
fn clang(text: &str, filename: &str, style: Style, progress: Progress<'_>) -> io::Result<String> {
    let mut child = Command::new("clang-format")
        .arg("--fail-on-incomplete-format")
        .arg(format!("--assume-filename={filename}"))
        .arg(format!("--style={}", style.clang()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            io::Error::other(say!(
                "Impossible de lancer clang-format depuis le PATH · {e}" => "Unable to run clang-format from PATH · {e}"
            ))
        })?;
    let mut input = child.stdin.take().unwrap();
    let output = child.stdout.take().unwrap();
    let error = child.stderr.take().unwrap();
    thread::scope(|scope| {
        let writer = scope.spawn(move || input.write_all(text.as_bytes()));
        let reader = scope.spawn(move || read_limited(output, MAX_OUTPUT));
        let diagnostic = scope.spawn(move || read_limited(error, 8192));
        let start = Instant::now();
        let status = loop {
            if let Err(e) = check(progress, 50).and_then(|_| {
                if start.elapsed() > Duration::from_secs(8) {
                    Err(io::Error::other(tr("Délai de clang-format dépassé")))
                } else {
                    Ok(())
                }
            }) {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) => thread::sleep(Duration::from_millis(12)),
                Err(e) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(e);
                }
            }
        };
        let interrupted = |_| io::Error::other(tr("Communication avec clang-format interrompue"));
        let stderr = diagnostic.join().map_err(interrupted)??;
        if !status.success() {
            return Err(io::Error::other(format!(
                "clang-format · {status} · {}",
                String::from_utf8_lossy(&stderr).trim()
            )));
        }
        writer.join().map_err(interrupted)??;
        let bytes = reader.join().map_err(interrupted)??;
        String::from_utf8(bytes).map_err(io::Error::other)
    })
}

#[derive(Clone)]
struct Input {
    source: Snapshot,
    range: Range<u64>,
    encoding: Encoding,
    selected: bool,
}
impl Input {
    fn new(t: &Tab, selection: Option<Range<u64>>) -> io::Result<Self> {
        if t.save.is_some()
            || !t.text.visible
            || t.columns.active()
            || t.doc.is_empty()
            || !t.doc.capabilities().overwrite
        {
            return Err(io::Error::other(tr(
                "Ouvrez une vue texte modifiable avec une plage continue",
            )));
        }
        let source = t.doc.snapshot();
        let encoding = t.text.encoding;
        let selected = selection.is_some();
        let mut range = selection.unwrap_or(0..source.len());
        let bom = encoding.bom();
        if !bom.is_empty()
            && source.len() >= bom.len() as u64
            && source.slice(0..bom.len() as u64)? == bom
        {
            if range.start > 0 && range.start < bom.len() as u64 {
                return Err(io::Error::other(tr("La sélection coupe le BOM")));
            }
            range.start = range.start.max(bom.len() as u64);
        }
        if range.is_empty() {
            return Err(io::Error::other(tr("Plage de texte vide")));
        }
        let unit = match encoding {
            Encoding::Utf16Le | Encoding::Utf16Be => 2,
            Encoding::Utf32Le | Encoding::Utf32Be => 4,
            _ => 1,
        };
        if !range.start.is_multiple_of(unit) || !range.end.is_multiple_of(unit) {
            return Err(io::Error::other(tr("La sélection coupe un caractère")));
        }
        if range.end - range.start > MAX_INPUT {
            return Err(io::Error::other(tr(
                "Formatage limité à 1 Mio. Sélectionnez une plage plus courte.",
            )));
        }
        Ok(Self {
            source: source.clone(),
            range,
            encoding,
            selected,
        })
    }
    fn prepare(self, lang: Language, style: Style, progress: Progress<'_>) -> io::Result<Prepared> {
        style.validate()?;
        check(progress, 0)?;
        let mut reader = Decoder::new(&self.source, self.range.clone(), self.encoding)?;
        let mut text = String::new();
        while let Some(c) = reader.character()? {
            if c == '\0' {
                return Err(io::Error::other(tr("Le texte contient un caractère nul")));
            }
            text.push(c);
        }
        if text.trim().is_empty() {
            return Err(io::Error::other(tr("Aucun texte à formater")));
        }
        let original = self.source.slice(self.range.clone())?;
        if self.encoding.bytes(&text)? != original {
            return Err(io::Error::other(tr(
                "Impossible de reproduire les octets d’origine dans cet encodage",
            )));
        }
        check(progress, 30)?;
        let eol = match text.find(['\r', '\n']).map(|p| &text[p..]) {
            Some(s) if s.starts_with("\r\n") => "\r\n",
            Some(s) if s.starts_with('\r') => "\r",
            _ => "\n",
        };
        let mut formatted = match lang {
            Language::Json => structured::json(&text, style, eol)?,
            Language::Xml | Language::Html => {
                structured::markup(&text, style, lang == Language::Html, eol)?
            }
            _ => {
                let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
                let out = clang(&normalized, lang.filename().unwrap(), style, progress)?;
                out.replace("\r\n", "\n").replace('\n', eol)
            }
        };
        if text.ends_with(['\n', '\r']) && !formatted.ends_with(['\n', '\r']) {
            formatted.push_str(eol);
        }
        if !text.ends_with(['\n', '\r']) {
            formatted.truncate(formatted.trim_end_matches(['\r', '\n']).len());
        }
        if formatted.trim().is_empty() || formatted.len() > MAX_OUTPUT {
            return Err(io::Error::other(tr("Résultat vide ou supérieur à 8 Mio")));
        }
        check(progress, 85)?;
        let bytes = self.encoding.bytes(&formatted)?;
        if bytes.len() > MAX_OUTPUT {
            return Err(io::Error::other(tr("Résultat encodé supérieur à 8 Mio")));
        }
        check(progress, 100)?;
        Ok(Prepared {
            input: self,
            changed: bytes != original,
            bytes,
            formatted,
        })
    }
}

pub struct Prepared {
    input: Input,
    bytes: Vec<u8>,
    formatted: String,
    changed: bool,
}
impl Prepared {
    fn validate(&self, t: &Tab) -> io::Result<()> {
        if t.save.is_some()
            || t.text.encoding != self.input.encoding
            || !self.input.source.same_root(t.doc.snapshot())
        {
            return Err(io::Error::other(tr("La source est occupée ou a changé")));
        }
        if !self.changed {
            return Err(io::Error::other(tr("Ce texte est déjà formaté")));
        }
        t.doc.capabilities().check_edit(
            self.input.range.end - self.input.range.start,
            self.bytes.len() as u64,
        )
    }
    pub fn apply(&self, t: &mut Tab) -> io::Result<()> {
        self.validate(t)?;
        let start = self.input.range.start;
        t.doc.replace(
            self.input.range.clone(),
            self.bytes.clone(),
            tr("Formatage du texte"),
        )?;
        t.clear_columns();
        if self.input.selected {
            t.cursor.select(start..start + self.bytes.len() as u64);
        } else {
            t.cursor.go(start, false, t.doc.len());
        }
        t.invalidate();
        Ok(())
    }
}
impl Profiles {
    pub fn repeat(&self, t: &mut Tab) -> io::Result<()> {
        let lang = self.last.ok_or_else(|| {
            io::Error::other(tr("Appliquez un premier formatage dans le menu Édition"))
        })?;
        let style = self.get(lang);
        let input = Input::new(t, t.cursor.selection(t.doc.len()))?;
        t.save = Some(Job::blocking(
            say!("Formatage · {}" => "Formatting · {}", lang.name()),
            move |progress| {
                input
                    .prepare(lang, style, progress)
                    .map(Completion::Formatted)
            },
        ));
        Ok(())
    }
}
