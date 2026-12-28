use crate::interface::tr;
use crate::{cli::pl, services::Settings};
use hexaforge_models::language::{self, MAX_SOURCE};
use serde::Deserialize;
use std::{collections::BTreeMap, io, path::PathBuf, sync::Arc};

pub(crate) enum Source {
    File(PathBuf),
    Gist(String),
}

pub(crate) struct Launch {
    pub source: Source,
    pub file: Option<PathBuf>,
}

#[derive(Clone)]
pub(super) struct Model {
    pub path: PathBuf,
    pub code: Arc<str>,
    pub remote: Option<String>,
}

#[derive(Deserialize)]
struct Gist {
    public: bool,
    #[serde(default)]
    truncated: bool,
    files: BTreeMap<String, Item>,
}
#[derive(Deserialize)]
struct Item {
    truncated: bool,
    content: String,
}

fn gist_code(bytes: &[u8]) -> io::Result<String> {
    let gist: Gist = serde_json::from_slice(bytes)
        .map_err(|_| io::Error::other(tr("Réponse Gist invalide ou incomplète")))?;
    if !gist.public || gist.truncated || gist.files.len() != 1 {
        return Err(io::Error::other(tr(
            "Gist public complet avec un seul fichier attendu",
        )));
    }
    let item = gist.files.into_values().next().unwrap();
    if item.truncated || item.content.len() > MAX_SOURCE {
        return Err(io::Error::other(tr(
            "Modèle Gist tronqué ou supérieur à 1 Mio",
        )));
    }
    Ok(item.content)
}

impl Source {
    pub(crate) fn gist(id: &str) -> io::Result<Self> {
        if id.is_empty() || id.len() > 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::other(tr(
                "Identifiant hexadécimal de Gist attendu",
            )));
        }
        Ok(Self::Gist(id.into()))
    }

    pub(super) fn load(self, settings: io::Result<Settings>) -> io::Result<Model> {
        let (path, code, remote) = match self {
            Self::File(path) => {
                let code = pl::source(&path)?;
                (path, code, None)
            }
            Self::Gist(id) => {
                let data =
                    settings?.download(&format!("https://api.github.com/gists/{id}"), 4 << 20)?;
                // No filename, raw_url, link or other resource from the response is followed.
                ("gist.hexpat".into(), gist_code(&data)?, Some(id))
            }
        };
        if code.trim().is_empty() {
            return Err(io::Error::other(tr("Modèle vide")));
        }
        language::describe_pattern(&code).map_err(io::Error::other)?;
        Ok(Model {
            path,
            code: code.into(),
            remote,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gist_is_opt_in_and_accepts_only_a_single_complete_public_file() {
        for id in ["", "http://localhost", "a?b", "../a", "123g"] {
            assert!(Source::gist(id).is_err());
        }
        assert!(
            Source::gist("ac31")
                .unwrap()
                .load(Ok(Settings::Offline))
                .is_err()
        );
        let good = serde_json::json!({"public":true, "files":{"../ignored":{"truncated":false,"content":"u8 x @ 0;"}}});
        let read = |j: &serde_json::Value| gist_code(&serde_json::to_vec(j).unwrap());
        assert_eq!(read(&good).unwrap(), "u8 x @ 0;");
        for (field, flag) in [("public", false), ("truncated", true)] {
            let mut j = good.clone();
            j[field] = flag.into();
            assert!(read(&j).is_err());
        }
        let mut j = good.clone();
        j["files"]["second"] = good["files"]["../ignored"].clone();
        assert!(read(&j).is_err());
        let mut j = good;
        j["files"]["../ignored"]["truncated"] = true.into();
        assert!(read(&j).is_err());
        assert!(gist_code(br#"{"public":true,"files":{}}"#).is_err());
    }
}
