use super::*;
use crate::interface::say;
use crate::interface::tr;
use boreal::{
    Compiler, MetadataValue,
    compiler::CompilerParams,
    scanner::{CallbackEvents, ScanCallbackResult, ScanEvent, ScanParams},
};
use std::{fs, io::Read, path::Path, sync::Arc, time::Duration};

const MAX_INPUT: u64 = 64 << 20;
const MAX_RULE_TEXT: u64 = 512 << 10;
const MAX_RULES: usize = 512;
const MAX_RANGES: usize = 32_768;
const MAX_PER_STRING: u32 = 4096;

fn label(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

fn rule_source(path: &Path, remaining: &mut u64) -> io::Result<String> {
    if !fs::metadata(path)?.is_file() {
        return Err(io::Error::other(tr("Fichier de règles ordinaire attendu")));
    }
    let mut text = String::new();
    fs::File::open(path)?
        .take(*remaining + 1)
        .read_to_string(&mut text)?;
    *remaining = remaining
        .checked_sub(text.len() as u64)
        .ok_or_else(|| io::Error::other(tr("Les règles YARA dépassent 512 Kio au total")))?;
    Ok(text)
}

fn compile(paths: &[PathBuf]) -> io::Result<boreal::Scanner> {
    let mut remaining = MAX_RULE_TEXT;
    let mut compiler = Compiler::new();
    compiler.set_params(
        CompilerParams::default()
            .disable_includes(true)
            .max_strings_per_rule(128),
    );
    for (i, path) in paths.iter().enumerate() {
        let context = |s: String| {
            io::Error::other(format!(
                "{} — {}",
                label(path),
                s.chars().take(512).collect::<String>()
            ))
        };
        let src = rule_source(path, &mut remaining).map_err(|e| context(e.to_string()))?;
        compiler
            .add_rules_str_in_namespace(src.trim_start_matches('\u{feff}'), i.to_string())
            .map_err(|e| context(e.to_string()))?;
    }
    let mut scanner = compiler.finalize();
    let count = scanner.rules().count();
    if !(1..=MAX_RULES).contains(&count) {
        return Err(io::Error::other(tr(
            "Choisissez entre 1 et 512 règles YARA",
        )));
    }
    scanner.set_scan_params(
        ScanParams::default()
            .compute_full_matches(true)
            .match_max_length(0)
            .string_max_nb_matches(MAX_PER_STRING)
            .timeout_duration(Some(Duration::from_secs(8)))
            .callback_events(
                CallbackEvents::RULE_MATCH | CallbackEvents::STRING_REACHED_MATCH_LIMIT,
            ),
    );
    Ok(scanner)
}

fn yara(paths: &[PathBuf], data: &[u8], start: u64) -> io::Result<Vec<Rule>> {
    let scanner = compile(paths)?;
    let mut rules = Vec::new();
    for rule in scanner.rules().filter(|r| !r.is_private) {
        let index = rule.namespace.parse::<usize>().map_err(io::Error::other)?;
        let description = rule
            .metadatas
            .iter()
            .find_map(|m| match m.value {
                MetadataValue::Bytes(v) if scanner.get_string_symbol(m.name) == "description" => {
                    Some(
                        String::from_utf8_lossy(scanner.get_bytes_symbol(v))
                            .chars()
                            .take(240)
                            .collect::<String>(),
                    )
                }
                _ => None,
            })
            .unwrap_or_default();
        let tags = rule
            .tags
            .iter()
            .map(|&s| scanner.get_string_symbol(s))
            .collect::<Vec<_>>()
            .join(", ");
        rules.push(Rule {
            file: label(&paths[index]),
            index,
            name: rule.name.to_owned(),
            description,
            tags,
            matched: false,
            hits: vec![],
        });
    }
    let mut count = 0usize;
    let mut failure = None;
    let scan = scanner.scan_mem_with_callback(data, |event| {
        let result = match event {
            ScanEvent::RuleMatch(m) => m,
            ScanEvent::StringReachedMatchLimit(id) => {
                let variable = id.string_name.trim_start_matches('$');
                failure = Some(say!(
                    "{} · ${variable} atteint la limite de {MAX_PER_STRING} occurrences. Réduisez la sélection." => "{} · ${variable} reached the limit of {MAX_PER_STRING} matches. Reduce the selection.",
                    id.rule_name
                ));
                return ScanCallbackResult::Abort;
            }
            _ => return ScanCallbackResult::Continue,
        };
        let index = result.namespace.parse::<usize>().ok();
        let Some(rule) = rules.iter_mut().find(|r| Some(r.index) == index && r.name == result.name)
        else {
            return ScanCallbackResult::Continue;
        };
        rule.matched = true;
        for var in result.matches {
            let name: Arc<str> = format!("${}", var.name.trim_start_matches('$')).into();
            for hit in var.matches {
                if hit.length == 0 { continue; }
                count += 1;
                if count > MAX_RANGES {
                    failure = Some(tr("Plus de 32 768 plages YARA. Réduisez la sélection.").into());
                    return ScanCallbackResult::Abort;
                }
                let begin = start + hit.offset as u64;
                rule.hits.push(Hit {
                    variable: name.clone(),
                    range: begin..begin + hit.length as u64,
                });
            }
        }
        rule.hits.sort_by_key(|h| h.range.start);
        ScanCallbackResult::Continue
    });
    if let Some(reason) = failure {
        return Err(io::Error::other(reason));
    }
    scan.map_err(|e| {
        io::Error::other(say!("Analyse YARA interrompue — {e}" => "YARA scan interrupted — {e}"))
    })?;
    rules.sort_by_key(|r| !r.matched);
    Ok(rules)
}

fn database(path: &Path, data: &[u8]) -> io::Result<String> {
    // file interprets its -m argument as a list, even when passed as one argument.
    if std::env::split_paths(path).count() != 1 {
        return Err(io::Error::other(tr(
            "Le chemin de la base contient un séparateur de liste",
        )));
    }
    let meta = fs::metadata(path)?;
    if !meta.is_file() || meta.len() > 64 << 20 {
        return Err(io::Error::other(tr(
            "Base Magic de 64 Mio maximum attendue",
        )));
    }
    let mut header = [0; 4];
    fs::File::open(path)?.read_exact(&mut header)?;
    const MAGIC: u32 = 0xf11e041c;
    if header != MAGIC.to_le_bytes() && header != MAGIC.to_be_bytes() {
        return Err(io::Error::other(tr(
            "En-tête de base Magic compilée invalide",
        )));
    }
    let mut details = vec![];
    for option in [
        None,
        Some("--mime-type"),
        Some("--extension"),
        Some("--apple"),
    ] {
        let value = super::super::magic(data, option, Some(path))?;
        if !value.is_empty() && value != "application/octet-stream" && value != "data" {
            details.push(value);
        }
    }
    if details.is_empty() {
        details.push(tr("Aucune signature reconnue").into());
    }
    Ok(details.join(" · "))
}

pub(super) fn analyze(
    source: &Snapshot,
    range: Range<u64>,
    files: &Files,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Report> {
    if range.start > range.end || range.end > source.len() || files.is_empty() {
        return Err(io::Error::other(tr(
            "Vérifiez la plage et les fichiers de classification",
        )));
    }
    let check = |progress: &mut dyn FnMut(u64, u64) -> bool, n: u64| {
        if progress(n, 100) {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Classification annulée"),
            ))
        }
    };
    check(progress, 0)?;
    source.check_sources()?;
    let size = range.end - range.start;
    let data = if files.rules.is_empty() {
        source.preview(range.start, size.min(super::super::SAMPLE))?
    } else {
        if size > MAX_INPUT {
            return Err(io::Error::other(tr(
                "YARA accepte 64 Mio au maximum. Choisissez une sélection plus petite.",
            )));
        }
        if source.has_gaps()
            && !range.is_empty()
            && source.mapped_ranges(range.clone())? != [range.clone()]
        {
            return Err(io::Error::other(tr(
                "YARA attend une plage continue. Sélectionnez une région sans trou.",
            )));
        }
        source.slice(range.clone())?
    };
    let mut report = Report {
        range: range.start..range.start + data.len() as u64,
        ..Default::default()
    };
    let prefix = &data[..data.len().min(super::super::SAMPLE as usize)];
    for (i, path) in files.magic.iter().enumerate() {
        check(progress, 10 + (i * 40 / files.magic.len()) as u64)?;
        let details = database(path, prefix)
            .map_err(|e| io::Error::other(format!("{} — {e}", label(path))))?;
        report.bases.push(format!("{} · {details}", label(path)));
    }
    check(progress, 55)?;
    if !files.rules.is_empty() {
        report.rules = yara(&files.rules, &data, range.start)?;
        report.index();
    }
    check(progress, 100)?;
    source.check_sources()?;
    Ok(report)
}
