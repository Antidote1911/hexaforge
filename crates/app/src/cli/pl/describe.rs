use super::*;
use crate::interface::tr;
use hexaforge_models::language::Description;
use serde::Serialize;

#[derive(Serialize)]
struct Entry {
    file: String,
    #[serde(flatten)]
    description: Description,
}

fn patterns(opt: &Options) -> io::Result<Vec<PathBuf>> {
    if let Some(path) = &opt.pattern {
        return Ok(vec![path.clone()]);
    }
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(opt.directory.as_ref().unwrap())? {
        let entry = entry?;
        let path = entry.path();
        if Language::from_path(&path) == Some(Language::Pattern) && entry.file_type()?.is_file() {
            if paths.len() >= 256 {
                return Err(io::Error::other(tr("Dossier limité à 256 modèles")));
            }
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

// Keep user comments and metadata literal in rendered Markdown.
fn literal(text: &str) -> String {
    let mut result = String::new();
    for ch in text.chars() {
        if ch.is_ascii_punctuation() {
            result.push('\\');
        }
        result.push(if ch.is_control() { ' ' } else { ch });
    }
    result
}

fn markdown(out: &mut dyn Write, entry: &Entry, brief: bool) -> io::Result<()> {
    writeln!(out, "# {}\n", literal(&entry.file))?;
    for (key, value) in &entry.description.metadata {
        writeln!(out, "**{}**  {}\n", literal(key), literal(value))?;
    }
    for s in &entry.description.symbols {
        if brief && matches!(s.kind, "local" | "const") {
            continue;
        }
        writeln!(out, "## {}\n", literal(&s.signature))?;
        if !s.documentation.is_empty() {
            writeln!(out, "{}\n", literal(&s.documentation))?;
        }
        if !brief {
            if let Some(path) = &s.source {
                write!(out, "{} · ", literal(&path.to_string_lossy()))?;
            }
            writeln!(
                out,
                "{}",
                hexaforge_core::say!("Ligne {}\n" => "Line {}\n", s.line)
            )?;
            for m in &s.members {
                writeln!(
                    out,
                    "- **{}**  {}",
                    literal(&m.signature),
                    literal(&m.documentation)
                )?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}

pub(super) fn write(cmd: &str, opt: &Options, out: &mut dyn Write) -> io::Result<()> {
    let format = opt.formatter.as_deref().unwrap_or("pretty");
    if !matches!(format, "pretty" | "json") {
        return Err(io::Error::other(tr(
            "Format attendu pour info · pretty ou json",
        )));
    }
    let mut entries = Vec::new();
    let mut bytes = 0;
    for path in patterns(opt)? {
        let code = prepare(&path, opt.include.as_deref())?;
        bytes += code.code.len();
        if bytes > 8 << 20 {
            return Err(io::Error::other(tr("Dossier de modèles limité à 8 Mio")));
        }
        let file = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let description = language::describe_prepared(&code)
            .map_err(|e| io::Error::other(format!("{file} · {e}")))?;
        entries.push(Entry { file, description });
    }
    if format == "json" {
        if opt.directory.is_some() {
            serde_json::to_writer_pretty(&mut *out, &entries)?;
        } else {
            serde_json::to_writer_pretty(&mut *out, &entries[0])?;
        }
        return writeln!(out);
    }
    for entry in entries {
        if cmd == "docs" {
            markdown(out, &entry, opt.noimpls)?;
            continue;
        }
        writeln!(out, "{}", entry.file)?;
        for (key, value) in entry.description.metadata {
            writeln!(out, "  {key} · {value}")?;
        }
        for symbol in entry.description.symbols {
            if let Some(path) = &symbol.source {
                write!(out, "  {} · ", path.display())?;
            }
            writeln!(out, "{:>5}  {}", symbol.line, symbol.signature)?;
            for m in symbol.members {
                writeln!(out, "{:>5}    {}", m.line, m.signature)?;
            }
        }
    }
    Ok(())
}
