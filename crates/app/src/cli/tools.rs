//! Run before configuration, recovery and the display server are initialized.
use crate::interface::say;
use crate::interface::tr;
use crate::{
    checksums,
    converters::symbols,
    identify,
    transfer::format::{Format, Render, Style},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hexaforge_core::{Snapshot, checksum};
use hexaforge_editor::{calculator, number};
use hexaforge_models::language::{
    Language,
    include::{self, Expanded},
    native,
};
use std::path::Path;
use std::{
    ffi::{OsStr, OsString},
    io::{self, Read, Write},
};

const LIMIT: usize = 32 << 20;

pub(super) fn text(arg: &OsStr) -> io::Result<&str> {
    arg.to_str()
        .ok_or_else(|| io::Error::other(tr("Argument UTF-8 attendu")))
}

fn convert(decode: bool, format: &OsStr, data: &OsStr, out: &mut dyn Write) -> io::Result<()> {
    let format = match text(format)?.to_ascii_lowercase().as_str() {
        "hex" => Format::Hex,
        "base64" => Format::Base64,
        _ => return Err(io::Error::other(tr("Précisez hex ou base64"))),
    };
    let bytes = if data == "-" {
        let mut bytes = vec![];
        io::stdin()
            .lock()
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut bytes)?;
        bytes
    } else {
        text(data)?.as_bytes().to_vec()
    };
    if bytes.len() > LIMIT {
        return Err(io::Error::other(tr("Entrée supérieure à 32 Mio")));
    }
    if decode {
        let data = std::str::from_utf8(&bytes).map_err(io::Error::other)?;
        out.write_all(&format.decode(data)?)
    } else if format == Format::Base64 {
        writeln!(out, "{}", STANDARD.encode(bytes))
    } else {
        for byte in bytes {
            write!(out, "{byte:02X}")?;
        }
        writeln!(out)
    }
}

fn dump(path: &OsStr, begin: &OsStr, count: &OsStr, out: &mut dyn Write) -> io::Result<()> {
    let start = number(text(begin)?)?;
    let count = number(text(count)?)?;
    let source = Snapshot::open_read_only(path)?;
    let end = start
        .checked_add(count)
        .filter(|&end| end <= source.len())
        .ok_or_else(|| io::Error::other(tr("Plage hors du fichier")))?;
    if count > 0 {
        Render {
            format: Format::Dump,
            style: Style::default(),
            start,
        }
        .write(&source.subrange(start..end)?, out, &mut |_, _| true)?;
        writeln!(out)?;
    }
    Ok(())
}

pub(super) fn prepare_010(path: &Path, script: bool) -> io::Result<Expanded> {
    let code = super::pl::source(path)?;
    let source = code.trim_start_matches('\u{feff}');
    let files = include::Sources::new();
    if script {
        include::prepare_script(source, &files)
    } else {
        include::prepare(source, &files, Language::Template)
    }
    .map_err(|issue| match issue {
        include::Issue::Invalid(e) => io::Error::other(e),
        include::Issue::Include(m) => io::Error::other(say!(
            "Ligne {} · inclusion non fournie à la commande · {}" => "Line {} · include not provided to the command · {}",
            m.line,
            m.file.display()
        )),
    })
}

fn inspect_native(path: &OsStr, out: &mut dyn Write) -> io::Result<()> {
    let path = Path::new(path);
    let ext = path.extension().and_then(OsStr::to_str).unwrap_or_default();
    let script = ext.eq_ignore_ascii_case("1sc");
    if !script && !ext.eq_ignore_ascii_case("bt") {
        return Err(io::Error::other(tr(
            "--inspect-native attend un modèle .bt ou un script .1sc",
        )));
    }
    let source = prepare_010(path, script)?;
    let report = native::inspect(&source, script).map_err(io::Error::other)?;
    serde_json::to_writer_pretty(&mut *out, &report)?;
    writeln!(out)
}

pub(super) fn dispatch(args: &[OsString]) -> io::Result<bool> {
    let Some((option, args)) = args.split_first() else {
        return Ok(false);
    };
    let Some(option) = option.to_str() else {
        return Ok(false);
    };
    let mut out = io::BufWriter::new(io::stdout().lock());
    match (option, args) {
        ("--mcp", args) => super::mcp::dispatch(args, &mut out)?,
        ("--context-menu", [action]) => super::explorer::dispatch(text(action)?, &mut out)?,
        ("--inspect-native", [path]) => inspect_native(path, &mut out)?,
        ("--batch", args) => super::batch::dispatch(args, &mut out)?,
        ("--pl", args) => super::pl::dispatch(args, &mut out)?,
        ("--version-long", []) => super::diagnostics::version(&mut out)?,
        ("--version" | "-V", [arg]) if arg == "--long" => super::diagnostics::version(&mut out)?,
        ("--list-extensions", [dir]) => super::diagnostics::list(dir, &mut out)?,
        ("--validate-extension", [dir, key]) => {
            super::diagnostics::validate(dir, text(key)?, &mut out)?
        }
        ("--ui-test", []) => super::ui_test::run(&mut out)?,
        ("--calc", [value]) => {
            let result = calculator::evaluate(text(value)?, Default::default())?;
            writeln!(out, "{result}")?;
        }
        ("--demangle", [name]) => {
            let name = symbols::name(text(name)?).ok_or_else(|| {
                io::Error::other(tr("Symbole non reconnu ou format non pris en charge."))
            })?;
            writeln!(out, "{name}")?;
        }
        ("--hexdump", [path, begin, count]) => dump(path, begin, count, &mut out)?,
        ("--hash-list", []) => {
            for (_, label) in checksums::fixed_algorithms() {
                writeln!(out, "{label}")?;
            }
        }
        ("--hash", [label, path]) => {
            let algorithm = checksums::fixed_algorithm(text(label)?)?;
            let source = Snapshot::open_read_only(path)?;
            let report =
                checksum::calculate(&source, 0..source.len(), &[], &[algorithm], &mut |_, _| {
                    true
                })?;
            writeln!(out, "{}", report.values[0].format(false))?;
        }
        ("--encode" | "--decode", [codec, data]) => {
            convert(option == "--decode", codec, data, &mut out)?
        }
        ("--identify", [path]) => {
            let (description, mime) = identify::describe_file(Snapshot::open_read_only(path)?)?;
            writeln!(out, "{description}\n{mime}")?;
        }
        ("--magic", [field, path]) if field == "mime" || field == "desc" => {
            let (description, mime) = identify::describe_file(Snapshot::open_read_only(path)?)?;
            writeln!(out, "{}", if field == "mime" { mime } else { description })?;
        }
        (
            "--calc"
            | "--demangle"
            | "--hexdump"
            | "--hash-list"
            | "--hash"
            | "--encode"
            | "--decode"
            | "--identify"
            | "--magic"
            | "--inspect-native"
            | "--context-menu"
            | "--version-long"
            | "--list-extensions"
            | "--validate-extension"
            | "--ui-test",
            _,
        ) => {
            return Err(io::Error::other(say!(
                "Arguments incorrects pour {option}" => "Invalid arguments for {option}"
            )));
        }
        _ => return Ok(false),
    }
    out.flush()?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_advertised_algorithm_round_trips_without_keys() -> io::Result<()> {
        let mut algorithms = Vec::new();
        for (_, name) in checksums::fixed_algorithms() {
            let algorithm = checksums::fixed_algorithm(name)?;
            assert!(!algorithms.contains(&algorithm), "{name}");
            algorithms.push(algorithm);
        }
        assert!(algorithms.len() > 70);
        let source = Snapshot::bytes(b"abc".to_vec());
        let report = checksum::calculate(&source, 0..3, &[], &algorithms, &mut |_, _| true)?;
        assert_eq!(report.values.len(), algorithms.len());
        assert_eq!(
            checksums::fixed_algorithm("Sha_256")?,
            checksum::Algorithm::Sha256
        );
        assert!(checksums::fixed_algorithm("HMAC-SHA-256").is_err());
        Ok(())
    }
}
