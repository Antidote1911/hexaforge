use super::{Tool, Value, json};
use crate::interface::tr;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use hexaforge_core::Snapshot;
use hexaforge_models::language::{self, Language, Request};
use std::{ffi::OsString, io, path::Path};

const MAX_FILES: usize = 16;
const MAX_READ: u64 = 65536;
const MAX_REPORT: usize = 1 << 20;
const MAX_CONSOLE: usize = 128 << 10;

struct ResultSet {
    console: String,
    fields: Option<String>,
}

struct Source {
    shared_as: String,
    name: String,
    handle: u64,
    data: Snapshot,
    patterns: bool,
    last: Option<ResultSet>,
}

impl Source {
    fn info(&self) -> Value {
        json!({"handle":self.handle,"name":self.name,"type":"file","size":self.data.len(),
               "is_writable":false,"can_execute_patterns":self.patterns})
    }

    fn execute(&mut self, code: &str) -> io::Result<Value> {
        self.last = None;
        if !self.patterns {
            return Err(io::Error::other(tr(
                "Exécution de modèles non autorisée sur cette source",
            )));
        }
        if code.len() > language::MAX_SOURCE {
            return Err(io::Error::other(tr("Modèle limité à 1 Mio")));
        }
        let mut request = Request::new(Language::Pattern, 0..self.data.len());
        request.limits.fields = 4096;
        // The default host is intentionally empty: no includes, downloads,
        // other tabs, native consent, debugger or persistent environment.
        let mut console = String::new();
        let fields = match language::evaluate(code, &self.data, request, &mut |_, _| true) {
            Ok(report) => {
                let v = &report.variables;
                for line in v.warnings.iter().chain(&v.output.warnings) {
                    console.push_str(line);
                    console.push('\n');
                }
                console.push_str(&v.output.text);
                if report.has_pages() {
                    return Err(io::Error::other(tr(
                        "Le résultat contient des tableaux différés. Réduisez le modèle.",
                    )));
                }
                let fields = crate::cli::pl::object(&report.root)?.to_string();
                if fields.len() > MAX_REPORT {
                    return Err(io::Error::other(tr(
                        "Résultat limité à 1 Mio. Réduisez le modèle.",
                    )));
                }
                Some(fields)
            }
            Err(error) => {
                if let Some(output) = &error.output {
                    for line in &output.warnings {
                        console.push_str(line);
                        console.push('\n');
                    }
                    console.push_str(&output.text);
                    if !console.ends_with('\n') {
                        console.push('\n');
                    }
                }
                console.push_str(&error.to_string());
                None
            }
        };
        if console.len() > MAX_CONSOLE {
            console.truncate(console.floor_char_boundary(MAX_CONSOLE));
            console.push_str(tr("\n… console limitée à 128 Kio"));
        }
        self.data.check_sources()?;
        let code = u8::from(fields.is_none());
        self.last = Some(ResultSet { console, fields });
        Ok(json!({"handle":self.handle,"result_code":code}))
    }

    fn read(&self, address: u64, size: u64) -> io::Result<Value> {
        if size > MAX_READ || address > self.data.len() {
            return Err(io::Error::other(tr(
                "Adresse hors source ou lecture supérieure à 64 Kio",
            )));
        }
        let count = size.min(self.data.len() - address);
        let bytes = self.data.slice(address..address + count)?;
        self.data.check_sources()?;
        Ok(json!({"handle":self.handle, "data":STANDARD.encode(bytes), "data_size":count}))
    }

    fn results(&self, tool: Tool) -> io::Result<Value> {
        let Some(last) = &self.last else {
            return Err(io::Error::other(tr("Aucune évaluation sur cette source")));
        };
        if matches!(tool, Tool::Console) {
            Ok(json!({"handle":self.handle,"content":last.console}))
        } else {
            let raw = last
                .fields
                .as_ref()
                .ok_or_else(|| io::Error::other(tr("Dernière évaluation en erreur")))?;
            let fields: Value = serde_json::from_str(raw)?;
            Ok(json!({"handle":self.handle,"patterns":fields}))
        }
    }
}

pub(super) struct Sources {
    files: Vec<Source>,
    index: usize,
}

impl Sources {
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn parse(args: &[OsString]) -> io::Result<Self> {
        let mut shares: Vec<(&str, bool)> = Vec::new();
        let (pairs, extra) = args.as_chunks::<2>();
        if !extra.is_empty() {
            return Err(io::Error::other(tr("Chemin attendu après l’option MCP")));
        }
        for pair in pairs {
            let path = crate::cli::tools::text(&pair[1])?;
            if path.is_empty() || path.len() > 4096 || path.chars().any(char::is_control) {
                return Err(io::Error::other(tr("Chemin de partage incorrect")));
            }
            let previous = shares.iter_mut().find(|(p, _)| *p == path);
            if pair[0] == "--share-read" {
                if previous.is_some() || shares.len() >= MAX_FILES {
                    return Err(io::Error::other(tr(
                        "Partage répété ou limite de 16 fichiers atteinte",
                    )));
                }
                shares.push((path, false));
            } else if pair[0] == "--allow-patterns" {
                let (_, permission) = previous.ok_or_else(|| {
                    io::Error::other(tr("Partagez d’abord ce chemin avec --share-read"))
                })?;
                if *permission {
                    return Err(io::Error::other(tr("Permission d’exécution répétée")));
                }
                *permission = true;
            } else {
                return Err(io::Error::other(tr(
                    "Option MCP inconnue. Consultez --mcp --help",
                )));
            }
        }
        let mut files = vec![];
        for (path, patterns) in shares {
            let p = Path::new(path);
            let name = p
                .file_name()
                .and_then(|f| f.to_str())
                .ok_or_else(|| io::Error::other(tr("Fichier à partager attendu")))?;
            if !p.symlink_metadata()?.is_file() {
                return Err(io::Error::other(tr(
                    "Seuls les fichiers ordinaires peuvent être partagés",
                )));
            }
            files.push(Source {
                shared_as: path.to_owned(),
                name: name.to_owned(),
                handle: files.len() as u64 + 1,
                data: Snapshot::open_read_only(p)?,
                patterns,
                last: None,
            });
        }
        Ok(Self { files, index: 0 })
    }

    pub fn call(&mut self, tool: Tool, args: &Value) -> io::Result<Value> {
        if matches!(tool, Tool::List) {
            return Ok(
                json!({"data_sources":self.files.iter().map(Source::info).collect::<Vec<_>>()}),
            );
        }
        if matches!(tool, Tool::Open | Tool::Select) {
            let i = self
                .files
                .iter()
                .position(|f| match tool {
                    Tool::Open => args["file_path"].as_str() == Some(&f.shared_as),
                    _ => args["handle"].as_u64() == Some(f.handle),
                })
                .ok_or_else(|| io::Error::other(tr("Source non partagée")))?;
            let source = &self.files[i];
            source.data.check_sources()?;
            self.index = i;
            return Ok(if matches!(tool, Tool::Open) {
                source.info()
            } else {
                json!({"selected_handle":source.handle})
            });
        }
        let f = self
            .files
            .get_mut(self.index)
            .ok_or_else(|| io::Error::other(tr("Aucune source partagée")))?;
        f.data.check_sources()?;
        match tool {
            Tool::Read => f.read(
                args["address"].as_u64().unwrap(),
                args["size"].as_u64().unwrap(),
            ),
            Tool::Run => f.execute(args["source_code"].as_str().unwrap()),
            Tool::Console | Tool::Patterns => f.results(tool),
            _ => unreachable!(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn file_changes_revoke_cached_fields_console_and_reads() -> io::Result<()> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("test.hfm");
        fs::write(&path, b"HF")?;
        let mut sources = Sources::parse(&[
            "--share-read".into(),
            path.clone().into_os_string(),
            "--allow-patterns".into(),
            path.clone().into_os_string(),
        ])?;
        let result = sources.call(Tool::Run, &json!({"source_code":"u8 code @ 0;"}))?;
        assert_eq!(result["result_code"], 0);
        let empty = json!({});
        assert_eq!(
            sources.call(Tool::Patterns, &empty)?["patterns"]["code"],
            72
        );
        fs::write(&path, b"ABC")?;
        for tool in [Tool::Patterns, Tool::Console, Tool::Read, Tool::Run] {
            assert!(
                sources
                    .call(
                        tool,
                        &json!({"address":0,"size":2,"source_code":"u8 code @ 0;"})
                    )
                    .is_err()
            );
        }
        Ok(())
    }
}
