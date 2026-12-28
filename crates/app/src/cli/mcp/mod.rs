//! Optional stdio-only MCP server. The process owner grants filenames at
//! startup, before any client input. Client requests never resolve paths.
mod session;
mod tools;

use crate::interface::tr;
use serde_json::{Value, json};
use session::Sources;
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};
use tools::Tool;

const VERSION: &str = "2025-11-25";
const LINE: usize = 2 << 20;
const HELP: &str = "hexaforge --mcp [--share-read FICHIER] [--allow-patterns FICHIER]

Serveur MCP local sur l’entrée et la sortie standard. Un objet JSON par ligne.
Aucun fichier partagé par défaut. Répétez --share-read pour chaque source.
--allow-patterns autorise aussi le langage Pattern sur un fichier déjà partagé.
Le client et la version du protocole sont affichés sur la sortie d’erreur.
Aucun port réseau. Fin du service à la fermeture de l’entrée.";

pub(super) fn dispatch(args: &[OsString], out: &mut dyn Write) -> io::Result<()> {
    if matches!(args, [flag] if flag == "--help" || flag == "-h") {
        return writeln!(out, "{}", crate::interface::tr(HELP));
    }
    let mut server = Server {
        sources: Sources::parse(args)?,
        phase: Phase::New,
    };
    server.serve(&mut io::stdin().lock(), out, &mut io::stderr().lock())
}

#[derive(PartialEq, Eq)]
enum Phase {
    New,
    Negotiated,
    Ready,
}

struct Server {
    phase: Phase,
    sources: Sources,
}

fn error(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn label(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= 128 && !s.chars().any(char::is_control))
}

impl Server {
    fn serve(
        &mut self,
        input: &mut impl BufRead,
        out: &mut dyn Write,
        log: &mut dyn Write,
    ) -> io::Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            if input
                .by_ref()
                .take((LINE + 1) as u64)
                .read_until(b'\n', &mut line)?
                == 0
            {
                return Ok(());
            }
            let response = if line.len() > LINE {
                if line.last() != Some(&b'\n') {
                    input.skip_until(b'\n')?;
                }
                Some(error(&Value::Null, -32600, tr("Message supérieur à 2 Mio")))
            } else {
                match serde_json::from_slice::<Value>(&line) {
                    Ok(request) => self.respond(&request, log)?,
                    Err(_) => Some(error(&Value::Null, -32700, tr("JSON illisible"))),
                }
            };
            if let Some(value) = response {
                serde_json::to_writer(&mut *out, &value)?;
                writeln!(out)?;
                out.flush()?;
            }
        }
    }

    fn respond(&mut self, msg: &Value, log: &mut dyn Write) -> io::Result<Option<Value>> {
        let invalid = || {
            Some(error(
                &Value::Null,
                -32600,
                tr("Requête JSON-RPC incorrecte"),
            ))
        };
        if msg["jsonrpc"] != "2.0" {
            return Ok(invalid());
        }
        let Some(method) = msg["method"].as_str() else {
            return Ok(invalid());
        };
        // A notification has no id. In particular a mislabelled tools/call
        // notification must neither run the operation nor receive a response.
        let Some(id) = msg.get("id") else {
            if method == "notifications/initialized"
                && self.phase == Phase::Negotiated
                && msg.get("params").is_none_or(Value::is_object)
            {
                self.phase = Phase::Ready;
            }
            return Ok(None);
        };
        if !(id.is_i64() || id.is_u64() || id.as_str().is_some_and(|s| s.len() <= 256)) {
            return Ok(invalid());
        }
        let fail = |code, msg| Ok(Some(error(id, code, msg)));
        let empty = json!({});
        let params = msg.get("params").unwrap_or(&empty);
        if !params.is_object() {
            return fail(-32602, tr("Objet params attendu"));
        }
        let result = match method {
            "ping" => json!({}),
            "initialize" if self.phase == Phase::New => {
                let info = &params["clientInfo"];
                let (Some(name), Some(version), Some(protocol)) = (
                    label(&info["name"]),
                    label(&info["version"]),
                    label(&params["protocolVersion"]),
                ) else {
                    return fail(-32602, tr("Client ou version de protocole absents"));
                };
                if !params["capabilities"].is_object() {
                    return fail(-32602, tr("Capacités du client attendues"));
                }
                let agreed = match protocol {
                    "2025-06-18" | VERSION => protocol,
                    _ => VERSION,
                };
                writeln!(
                    log,
                    "{}",
                    hexaforge_core::say!("MCP · client {name} {version} · protocole {agreed} · {} source(s) partagée(s)" => "MCP · client {name} {version} · protocol {agreed} · shared sources: {}",
                        self.sources.len()
                    )
                )?;
                self.phase = Phase::Negotiated;
                json!({"protocolVersion":agreed, "capabilities":{"tools":{"listChanged":false}},
                    "serverInfo":{"name":"hexaforge","version":env!("CARGO_PKG_VERSION")},
                    "instructions":tr("Seules les sources partagées au lancement sont accessibles. Les modèles demandent un droit distinct.")})
            }
            "initialize" => return fail(-32600, tr("Session déjà initialisée")),
            _ if self.phase != Phase::Ready => {
                return fail(-32002, tr("Initialisation MCP incomplète"));
            }
            "tools/list" => {
                if params.get("cursor").is_some() {
                    return fail(-32602, tr("Curseur inconnu"));
                }
                json!({"tools":Tool::ALL.map(Tool::schema)})
            }
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return fail(-32602, tr("Nom d’outil attendu"));
                };
                let Some(tool) = Tool::ALL.into_iter().find(|t| t.name() == name) else {
                    return fail(-32602, tr("Outil inconnu"));
                };
                let args = params.get("arguments").unwrap_or(&empty);
                if !tool.valid(args) {
                    return fail(-32602, tr("Arguments de l’outil incorrects"));
                }
                match self.sources.call(tool, args) {
                    Ok(data) => {
                        json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data,"isError":false})
                    }
                    Err(e) => {
                        json!({"content":[{"type":"text","text":e.to_string()}],"isError":true})
                    }
                }
            }
            _ => return fail(-32601, tr("Méthode inconnue")),
        };
        Ok(Some(json!({"jsonrpc":"2.0","id":id,"result":result})))
    }
}
