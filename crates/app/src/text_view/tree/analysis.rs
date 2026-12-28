use super::{Index, worker};
use crate::interface::say;
use crate::interface::tr;
use hexaforge_editor::text::Decoder;
use std::{
    io::{self, Read, Write},
    ops::Range,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use worker::Report;
pub const LIMIT: u64 = 1 << 20;
type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;
/// Not a failure: the activity list tells them apart.
pub(super) fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, tr("Analyse annulée"))
}

pub(super) fn parse(
    dir: Option<&Path>,
    key: &str,
    text: &str,
    progress: Progress<'_>,
) -> io::Result<Report> {
    // The test program cannot serve as a worker.
    if cfg!(test) && dir.is_none() {
        return worker::analyze(None, key, text.as_bytes());
    }
    let mut child = Command::new(std::env::current_exe()?)
        .args([worker::FLAG])
        .arg(dir.unwrap_or(Path::new("")))
        .arg(key)
        .env(
            crate::cli::LANGUAGE,
            crate::interface::Language::current().code(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().unwrap();
    let output = thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(24 << 20).read_to_end(&mut bytes)?;
        Ok::<_, io::Error>(bytes)
    });
    let started = Instant::now();
    let result = (|| {
        child.stdin.take().unwrap().write_all(text.as_bytes())?;
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(io::Error::other(say!(
                        "Échec de la grammaire {key} ({status})" => "Grammar {key} failed ({status})"
                    )));
                }
                break;
            }
            if !progress(50, 100) {
                return Err(cancelled());
            }
            if started.elapsed().as_secs() >= 8 {
                return Err(io::Error::other(tr(
                    "Délai d’analyse de huit secondes dépassé",
                )));
            }
            thread::sleep(Duration::from_millis(15));
        }
        let bytes = output
            .join()
            .map_err(|_| io::Error::other(tr("Lecture de l’arbre interrompue")))??;
        Ok(serde_json::from_slice(&bytes)?)
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}
pub(super) fn analyze(
    dir: Option<&Path>,
    key: &str,
    idx: &Index,
    progress: Progress<'_>,
) -> io::Result<Report> {
    if idx.source.len() > LIMIT {
        return Err(io::Error::other(tr("Arbre limité à 1 Mio")));
    }
    let mut reader = Decoder::new(
        &idx.source,
        idx.start..idx.source.len(),
        idx.layout.encoding,
    )?;
    let mut text = String::new();
    let mut offsets = vec![idx.start as u32];
    let mut next = 0;
    while let Some(c) = reader.character()? {
        if reader.position() >= next {
            if !progress(reader.position(), idx.source.len() * 3) {
                return Err(cancelled());
            }
            next += 65536;
        }
        if text.len() + c.len_utf8() > worker::MAX_INPUT {
            return Err(io::Error::other(tr("Texte décodé supérieur à 2 Mio")));
        }
        text.push(c);
        offsets.resize(text.len() + 1, reader.position() as u32);
    }
    let report = parse(dir, key, &text, progress)?;
    if !progress(90, 100) {
        return Err(cancelled());
    }
    translate(report, &offsets, idx.source.len() as usize)
}
fn translate(mut report: Report, map: &[u32], size: usize) -> io::Result<Report> {
    let invalid = || io::Error::other(tr("Coordonnées de l’arbre invalides"));
    if map.len() != report.colors.len() + 1 {
        return Err(invalid());
    }
    let range = |r: &mut Range<u32>| -> io::Result<()> {
        if r.start > r.end {
            return Err(invalid());
        }
        r.start = *map.get(r.start as usize).ok_or_else(invalid)?;
        r.end = *map.get(r.end as usize).ok_or_else(invalid)?;
        Ok(())
    };
    for n in &mut report.nodes {
        range(&mut n.span)?;
    }
    for r in &mut report.folds {
        range(r)?;
    }
    for [a, b] in &mut report.pairs {
        range(a)?;
        range(b)?;
    }
    let mut colors = vec![0; size];
    for (pair, &c) in map.windows(2).zip(&report.colors) {
        colors[pair[0] as usize..pair[1] as usize].fill(c);
    }
    report.colors = colors;
    report
        .folds
        .sort_unstable_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    report.folds.dedup();
    Ok(report)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offsets_include_bom_and_multibyte_glyphs() -> io::Result<()> {
        let data = Report {
            colors: vec![2, 2, 2, 0, 1],
            folds: vec![0..5, 0..5],
            pairs: vec![[0..3, 4..5]],
            ..Default::default()
        };
        let result = translate(data, &[2, 4, 4, 4, 6, 8], 8)?;
        assert_eq!(result.pairs[0], [2..4, 6..8]);
        assert_eq!(result.folds[0], 2..8);
        assert_eq!(result.folds.len(), 1);
        assert_eq!(result.colors, [0, 0, 2, 2, 0, 0, 1, 1]);
        Ok(())
    }
}
