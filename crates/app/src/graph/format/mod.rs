//! ImHex .hexnode workspace and standalone custom-node records.
mod kinds;
use super::{data::*, groups::MAX_DEPTH};
use crate::{interface::tr, transfer::format::Format};
use serde_json::{Map, Value as Json, json};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
};

const MAX_FILE: u64 = 2 << 20;

fn invalid() -> String {
    tr("Graphe .hexnode invalide.").into()
}
fn string(v: &Json) -> Result<&str, String> {
    v.as_str().ok_or_else(invalid)
}
fn id(v: &Json) -> Result<Key, String> {
    v.as_u64()
        .and_then(|n| n.try_into().ok())
        .ok_or_else(invalid)
}
fn check_id(key: &str, raw: &Json) -> Result<Key, String> {
    let k = id(&raw["id"])?;
    if k.to_string() != key {
        return Err(invalid());
    }
    Ok(k)
}

fn coordinate(v: &Json) -> Result<f32, String> {
    v.as_f64()
        .filter(|x| x.abs() <= 1_000_000.)
        .map(|n| n as f32)
        .ok_or_else(invalid)
}

impl Node {
    fn pins(&self, k: Key) -> Vec<Pin> {
        if self.kind == Kind::Aes {
            // ImHex reserves an input for the key and places the output before tag/AAD.
            // No graph wire may supply the session key.
            return vec![
                Pin::input(k, usize::MAX),
                Pin::input(k, 0),
                Pin::input(k, 1),
                Pin::input(k, 2),
                Pin::output(k, 0),
                Pin::input(k, 3),
                Pin::input(k, 4),
            ];
        }
        if let Some(inner) = &self.group {
            let mut ports = [0usize; 2];
            return inner
                .terminals()
                .into_iter()
                .map(|(_, output, ..)| {
                    let i = output as usize;
                    let port = ports[i];
                    ports[i] += 1;
                    Pin {
                        key: k,
                        port,
                        output,
                    }
                })
                .collect();
        }
        let s = self.spec();
        (0..s.inputs.len())
            .map(|i| Pin::input(k, i))
            .chain((0..s.outputs.len()).map(|i| Pin::output(k, i)))
            .collect()
    }

    fn json(&self, attrs: Vec<usize>) -> Result<Json, String> {
        let tag = self.kind.full();
        let name = if self.kind == Kind::Group || self.kind.boundary().is_some() {
            self.text.clone()
        } else {
            format!("{tag}.header")
        };
        Ok(json!({"name":name,"type":tag,"attrs":attrs,"data":self.payload()?}))
    }

    fn parse(
        raw: &Json,
        at: [f32; 2],
        depth: usize,
        remaining: &mut usize,
    ) -> Result<Self, String> {
        let kind = Kind::read(string(&raw["type"])?, &raw["data"])?;
        let text = Self::load_text(kind, raw)?;
        let group = if kind == Kind::Group {
            let graph = Sheet::parse(&raw["data"]["nodes"], depth + 1, remaining)?;
            graph.validate_interface()?;
            Some(graph.into())
        } else {
            None
        };
        Ok(Self {
            kind,
            text,
            group,
            at,
        })
    }
}

impl Sheet {
    fn json(&self) -> Result<Json, String> {
        let mut nodes = Map::new();
        let mut links = Map::new();
        let mut ports = BTreeMap::new();
        for (&key, n) in &self.nodes {
            let mut attrs = vec![];
            for pin in n.pins(key) {
                let id = ports.len() + 1;
                ports.insert(pin, id);
                attrs.push(id);
            }
            let mut raw = n.json(attrs)?;
            raw["id"] = json!(key);
            raw["pos"] = json!({"x":n.at[0],"y":n.at[1]});
            nodes.insert(key.to_string(), raw);
        }
        for (i, w) in self.wires.iter().enumerate() {
            let id = i + 1;
            let from = ports.get(&w.from).ok_or_else(invalid)?;
            let to = ports.get(&w.to).ok_or_else(invalid)?;
            links.insert(id.to_string(), json!({"id":id,"from":from,"to":to}));
        }
        Ok(json!({"nodes":nodes,"links":links}))
    }

    fn parse(raw: &Json, depth: usize, remaining: &mut usize) -> Result<Self, String> {
        if depth > MAX_DEPTH {
            return Err(tr("Limite de quatre niveaux de sous-graphes.").into());
        }
        let nodes = raw["nodes"].as_object().ok_or_else(invalid)?;
        let links = raw["links"].as_object().ok_or_else(invalid)?;
        *remaining = remaining
            .checked_sub(nodes.len())
            .ok_or(tr("Limite de 256 nœuds par graphe."))?;
        let mut sheet = Self::default();
        let mut ports = BTreeMap::new();
        for (name, node) in nodes {
            let k = check_id(name, node)?;
            let pos = &node["pos"];
            let n = Node::parse(
                node,
                [coordinate(&pos["x"])?, coordinate(&pos["y"])?],
                depth,
                remaining,
            )?;
            let pins = n.pins(k);
            let attrs = node["attrs"].as_array().ok_or_else(invalid)?;
            if pins.len() != attrs.len() {
                return Err(format!("#{k} · {}", tr("Nombre de ports incorrect.")));
            }
            for (p, a) in pins.into_iter().zip(attrs) {
                if ports.insert(id(a)?, p).is_some() {
                    return Err(tr("Identifiant de port répété.").into());
                }
            }
            sheet.nodes.insert(k, n);
        }
        if links.len() > ports.len() {
            return Err(invalid());
        }
        let mut ordered = links
            .iter()
            .map(|(key, v)| Ok((check_id(key, v)?, v)))
            .collect::<Result<Vec<_>, String>>()?;
        ordered.sort_by_key(|(k, _)| *k);
        let port = |v: &Json| {
            let pin = ports
                .get(&id(v)?)
                .copied()
                .ok_or_else(|| tr("Port inconnu.").to_owned())?;
            if pin.port == usize::MAX {
                return Err(tr(
                    "Débranchez la clé AES avant l’import. Saisissez-la dans HexaForge.",
                )
                .to_owned());
            }
            Ok(pin)
        };
        for (_, wire) in ordered {
            sheet.connect(port(&wire["from"])?, port(&wire["to"])?)?;
        }
        Ok(sheet)
    }

    pub fn encode(&self, group: Option<Key>) -> Result<Vec<u8>, String> {
        self.validate_size(0)?;
        let raw = if let Some(k) = group {
            let n = self
                .nodes
                .get(&k)
                .filter(|n| n.kind == Kind::Group)
                .ok_or_else(invalid)?;
            n.json((1..=n.pins(k).len()).collect())?
        } else {
            self.json()?
        };
        let bytes = serde_json::to_vec_pretty(&raw).map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_FILE {
            return Err(tr("Fichier .hexnode limité à 2 Mio.").into());
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_FILE {
            return Err(tr("Fichier .hexnode limité à 2 Mio.").into());
        }
        let raw: Json = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let mut remaining = MAX_NODES;
        if raw.get("type").is_some() {
            let n = Node::parse(&raw, [32., 32.], 0, &mut remaining)?;
            if n.kind != Kind::Group {
                return Err(invalid());
            }
            let mut sheet = Self::default();
            sheet.nodes.insert(1, n);
            sheet.validate_size(0)?;
            return Ok(sheet);
        }
        Self::parse(&raw, 0, &mut remaining)
    }

    pub fn read(path: &Path) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        if !file.metadata().map_err(|e| e.to_string())?.is_file() {
            return Err(invalid());
        }
        let mut bytes = vec![];
        file.take(MAX_FILE + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        Self::decode(&bytes)
    }

    pub fn write(&self, path: &Path, group: Option<Key>) -> Result<(), String> {
        let bytes = self.encode(group)?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        tmp.persist_noclobber(path)
            .map_err(|e| e.error.to_string())?;
        Ok(())
    }
}
