//! Headless Pattern Language commands. Output files are published only on success.
mod describe;
mod format;
pub(super) use format::object;
mod resources;
use crate::addressing::Base;
use crate::interface::say;
use crate::interface::tr;
use hexaforge_core::Snapshot;
use hexaforge_models::language::{self, EnvValue, Environment, Language, Request};
use std::{
    ffi::{OsStr, OsString},
    fs::File,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const HELP: &str = "hexaforge --pl COMMANDE -p MODÈLE [options]
  run      Exécuter le modèle et écrire sa console
  format   Exporter les champs visibles du fichier principal
  info     Lister les déclarations sans exécution, -f pretty ou json
  docs     Créer la documentation Markdown, -n masque les détails

  -p, --pattern MODÈLE       Modèle local UTF-8 de 1 Mio au maximum
  -P, --pattern-dir DOSSIER  Inspecter les .hexpat et .pat de ce dossier (info)
  -I, --include-dir DOSSIER  Autoriser les imports et inclusions sous ce dossier
  -i, --input FICHIER        Données en lecture seule (run, format)
  -b, --base ADRESSE         Base affichée et valeur de base_address()
      --env NOM=VALEUR       Variable d’environnement du modèle
      --in NOM=VALEUR        Paramètre d’entrée du modèle
      --file NOM CHEMIN      Monter une copie dans les fichiers virtuels
      --response URL CHEMIN  Fournir la réponse locale pour cette URL exacte
      --fetch URL            Télécharger cette URL HTTPS pour cette exécution
      --extract NOM          Sortir un fichier virtuel au lieu de la console (run)
  -v, --verbose              Diagnostics sur la sortie d’erreur
  -f, --formatter FORMAT     default, json, yaml, csv, html ou xml (format)
  -m, --metadata             Ajouter les détails des champs (texte, JSON, YAML)
  -o, --output CHEMIN        Créer un nouveau fichier au lieu de la sortie standard

Les arguments positionnels sont le modèle, puis les données pour run et format,
ou le fichier de sortie pour docs. Sans données, le modèle lit un document vide.";

#[derive(Default)]
struct Options {
    resources: resources::Plan,
    extract: Option<String>,
    pattern: Option<PathBuf>,
    directory: Option<PathBuf>,
    include: Option<PathBuf>,
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    base: Option<u64>,
    formatter: Option<String>,
    verbose: bool,
    metadata: bool,
    noimpls: bool,
    env: Environment,
    inputs: Environment,
}

fn variable(map: &mut Environment, arg: &str) -> io::Result<()> {
    let (key, raw) = arg
        .split_once('=')
        .ok_or_else(|| io::Error::other(tr("Variable attendue sous la forme NOM=VALEUR")))?;
    let value = match raw {
        "true" => EnvValue::Boolean(true),
        "false" => EnvValue::Boolean(false),
        _ if raw.starts_with('"') => EnvValue::Text(serde_json::from_str(raw)?),
        _ if let Ok(n) = raw.parse::<i128>() => EnvValue::Integer(n),
        _ if let Ok(n) = raw.parse::<u128>() => EnvValue::Unsigned(n),
        _ if let Ok(n) = raw.parse::<f64>() => EnvValue::Float(n),
        _ => EnvValue::Text(raw.into()),
    };
    value.validate(key).map_err(io::Error::other)?;
    if map.insert(key.into(), value).is_some() {
        return Err(io::Error::other(
            say!("Variable en double · {key}" => "Duplicate variable · {key}"),
        ));
    }
    Ok(())
}

fn parse(cmd: &str, args: &[OsString]) -> io::Result<Options> {
    let mut opt = Options::default();
    let mut args = args.iter();
    let mut positional = false;
    let execute = matches!(cmd, "run" | "format");
    while let Some(arg) = args.next() {
        let flag = if positional {
            ""
        } else {
            arg.to_str().unwrap_or("")
        };
        let mut next = || {
            args.next().ok_or_else(|| {
                io::Error::other(
                    say!("Valeur attendue après {flag}" => "Expected a value after {flag}"),
                )
            })
        };
        let duplicate = || {
            io::Error::other(say!(
                "Argument en double ou superflu · {}" => "Duplicate or unexpected argument · {}",
                arg.to_string_lossy()
            ))
        };
        match flag {
            "--" => positional = true,
            "-p" | "--pattern" if opt.pattern.is_none() => opt.pattern = Some(next()?.into()),
            "-I" | "--include-dir" if opt.include.is_none() => opt.include = Some(next()?.into()),
            "-P" | "--pattern-dir" if cmd == "info" && opt.directory.is_none() => {
                opt.directory = Some(next()?.into())
            }
            "-o" | "--output" if opt.output.is_none() => opt.output = Some(next()?.into()),
            "-i" | "--input" if execute && opt.input.is_none() => opt.input = Some(next()?.into()),
            "-b" | "--base" if execute && opt.base.is_none() => {
                opt.base = Some(hexaforge_editor::number(super::tools::text(next()?)?)?)
            }
            "-f" | "--formatter" if matches!(cmd, "info" | "format") && opt.formatter.is_none() => {
                opt.formatter = Some(super::tools::text(next()?)?.to_ascii_lowercase())
            }
            "-n" | "--noimpls" if cmd == "docs" => opt.noimpls = true,
            "-m" | "--metadata" if cmd == "format" => opt.metadata = true,
            "-v" | "--verbose" if execute => opt.verbose = true,
            "--env" if execute => variable(&mut opt.env, super::tools::text(next()?)?)?,
            "--in" if execute => variable(&mut opt.inputs, super::tools::text(next()?)?)?,
            "--file" if execute => {
                let name = super::tools::text(next()?)?;
                opt.resources.file(name, next()?.into())?;
            }
            "--response" | "--fetch" if execute => {
                let url = super::tools::text(next()?)?;
                let path = if flag == "--response" {
                    Some(next()?.into())
                } else {
                    None
                };
                opt.resources.response(url, path)?;
            }
            "--extract" if cmd == "run" && opt.extract.is_none() => {
                let name = super::tools::text(next()?)?;
                if !language::valid_virtual_name(name) {
                    return Err(io::Error::other(tr("Nom de fichier virtuel incorrect")));
                }
                opt.extract = Some(name.into());
            }
            s if s.starts_with('-') => {
                return Err(io::Error::other(say!(
                    "Option invalide ou répétée pour --pl {cmd} · {s}" => "Invalid or repeated option for --pl {cmd} · {s}"
                )));
            }
            _ if opt.pattern.is_none() => opt.pattern = Some(arg.into()),
            _ if execute && opt.input.is_none() => opt.input = Some(arg.into()),
            _ if cmd == "docs" && opt.output.is_none() => opt.output = Some(arg.into()),
            _ => return Err(duplicate()),
        }
    }
    if opt.pattern.is_some() == opt.directory.is_some() {
        return Err(io::Error::other(tr(
            "Précisez un seul modèle -p ou un seul dossier -P pour info",
        )));
    }
    Ok(opt)
}

pub(crate) fn source(path: &Path) -> io::Result<String> {
    let mut code = String::new();
    if !path.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier de modèle ordinaire attendu")));
    }
    File::open(path)?
        .take(language::MAX_SOURCE as u64 + 1)
        .read_to_string(&mut code)?;
    if code.len() > language::MAX_SOURCE {
        return Err(io::Error::other(tr("Source du modèle limitée à 1 Mio")));
    }
    Ok(code)
}

fn prepare(path: &Path, root: Option<&Path>) -> io::Result<language::include::Expanded> {
    use language::include::{self, Issue, Sources};
    let code = source(path)?;
    let mut files = Sources::new();
    loop {
        match include::prepare(&code, &files, Language::Pattern) {
            Ok(source) => return Ok(source),
            Err(Issue::Invalid(e)) => return Err(io::Error::other(e)),
            Err(Issue::Include(m)) => {
                let Some(root) = root else {
                    return Err(io::Error::other(say!(
                        "Ligne {} · lecture de {} à autoriser avec -I DOSSIER" => "Line {} · reading {} must be allowed with -I FOLDER",
                        m.root_line,
                        m.file.display()
                    )));
                };
                crate::models::load_source(root, &m.file, &mut files).map_err(|e| {
                    io::Error::new(e.kind(), format!("{} · {e}", root.join(&m.file).display()))
                })?;
            }
        }
    }
}

pub(crate) fn request(path: Option<&Path>, model: &Path, len: u64) -> Request {
    let mut request = Request::new(Language::Pattern, 0..len);
    let editor = Arc::make_mut(&mut request.editor);
    editor.template = model.to_string_lossy().into_owned();
    if let Some(path) = path {
        editor.document = path.to_string_lossy().into_owned();
    }
    editor.information.insert(
        "provider_type".into(),
        EnvValue::Text(if path.is_some() { "file" } else { "memory" }.into()),
    );
    request
}

fn execute(cmd: &str, opt: Options, out: &mut dyn Write) -> io::Result<()> {
    if matches!(cmd, "docs" | "info") {
        return describe::write(cmd, &opt, out);
    }
    let pattern = opt.pattern.as_ref().unwrap();
    let code = prepare(pattern, opt.include.as_deref())?;
    let source = match &opt.input {
        Some(path) => Snapshot::open_read_only(path)?,
        None => Snapshot::bytes(vec![]),
    };
    let base = Base(opt.base.unwrap_or_default());
    let mut req = request(opt.input.as_deref(), pattern, source.len());
    Arc::make_mut(&mut req.editor).starting_address = base.0;
    req.environment = Arc::new(opt.env);
    req.inputs = Arc::new(opt.inputs);
    req.resources = Arc::new(
        opt.resources
            .load(|url, limit| crate::services::Settings::Direct.download(url, limit))?,
    );
    let report =
        language::evaluate_prepared(&code, &source, req, &mut |_, _| true, None).map_err(|e| {
            if let Some(console) = e.output.as_ref() {
                eprint!("{}", console.text);
            }
            io::Error::other(e)
        })?;
    let vars = &report.variables;
    for msg in vars.warnings.iter().chain(&vars.output.warnings) {
        eprintln!("{msg}");
    }
    if opt.verbose {
        eprintln!(
            "{}",
            hexaforge_core::say!("{} · {} octets · {} variables" => "{} · {} bytes · {} variables",
                pattern.display(),
                source.len(),
                vars.locals.len()
            )
        );
        if cmd == "format" || opt.extract.is_some() {
            eprint!("{}", vars.output.text);
        }
    }
    if let Some(name) = opt.extract {
        let file = vars.sections.files.get(&name).ok_or_else(|| {
            io::Error::other(
                say!("Fichier virtuel absent « {name} »" => "Virtual file “{name}” not found"),
            )
        })?;
        return out.write_all(&file.data);
    }
    if cmd == "run" {
        return out.write_all(vars.output.text.as_bytes());
    }
    format::write(
        out,
        &report,
        base,
        opt.formatter.as_deref().unwrap_or("default"),
        opt.metadata,
    )
}

pub(super) fn dispatch(args: &[OsString], out: &mut dyn Write) -> io::Result<()> {
    let Some((cmd, rest)) = args.split_first() else {
        return writeln!(out, "{}", crate::interface::tr(HELP));
    };
    let cmd = super::tools::text(cmd)?;
    if matches!(cmd, "--help" | "-h") || matches!(rest, [flag] if flag == "--help" || flag == "-h")
    {
        return writeln!(out, "{}", crate::interface::tr(HELP));
    }
    if !matches!(cmd, "run" | "info" | "docs" | "format") {
        return Err(io::Error::other(tr(
            "Commande attendue · --pl run, info, docs ou format",
        )));
    }
    let mut opt = parse(cmd, rest)?;
    let Some(path) = opt.output.take().filter(|p| p != OsStr::new("-")) else {
        return execute(cmd, opt, out);
    };
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let mut writer = io::BufWriter::new(tmp.as_file_mut());
    execute(cmd, opt, &mut writer)?;
    writer.flush()?;
    drop(writer);
    tmp.persist_noclobber(&path)
        .map_err(|e| io::Error::new(e.error.kind(), format!("{} · {}", path.display(), e.error)))?;
    Ok(())
}
