//! An explicit, finite set of command-line inputs. Only the spelled-out --fetch
//! arguments can make a network request. Patterns receive no network client.
use super::*;
use crate::interface::say;
use crate::interface::tr;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Plan {
    files: BTreeMap<String, PathBuf>,
    responses: BTreeMap<String, Option<PathBuf>>,
}

const MAX_FILE: u64 = 8 << 20;
const MAX_RESPONSE: u64 = 64 << 10;
const MAX_TOTAL: usize = 32 << 20;

fn read(path: &Path, limit: u64) -> io::Result<Vec<u8>> {
    if !path.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier ordinaire attendu")));
    }
    let input = File::open(path)?;
    if !input.metadata()?.is_file() {
        return Err(io::Error::other(tr("Fichier ordinaire attendu")));
    }
    let mut bytes = Vec::new();
    input.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::other(say!(
            "Ressource limitée à {limit} octets" => "Resource limited to {limit} bytes"
        )));
    }
    Ok(bytes)
}

impl Plan {
    fn check(&self) -> io::Result<()> {
        if self.files.len() + self.responses.len() >= 64 {
            return Err(io::Error::other(tr("Au plus 64 ressources")));
        }
        Ok(())
    }

    pub fn file(&mut self, name: &str, path: PathBuf) -> io::Result<()> {
        self.check()?;
        if !language::valid_virtual_name(name)
            || self.files.keys().any(|key| {
                name == key
                    || key.starts_with(&format!("{name}/"))
                    || name.starts_with(&format!("{key}/"))
            })
        {
            return Err(io::Error::other(tr(
                "Nom de fichier virtuel incorrect ou déjà occupé",
            )));
        }
        self.files.insert(name.into(), path);
        Ok(())
    }

    pub fn response(&mut self, url: &str, path: Option<PathBuf>) -> io::Result<()> {
        self.check()?;
        let invalid = || {
            io::Error::other(tr(
                "URL HTTPS absolue attendue, sans identifiant ni fragment",
            ))
        };
        if url.len() > 2048
            || url.contains(['#', '\\'])
            || url.chars().any(|c| c.is_control() || c.is_whitespace())
        {
            return Err(invalid());
        }
        let uri = url.parse::<ureq::http::Uri>().map_err(|_| invalid())?;
        if uri.scheme_str() != Some("https")
            || uri
                .authority()
                .is_none_or(|a| a.host().is_empty() || a.as_str().contains('@'))
        {
            return Err(invalid());
        }
        if self.responses.contains_key(url) {
            return Err(io::Error::other(tr(
                "Réponse fournie en double pour la même URL",
            )));
        }
        self.responses.insert(url.into(), path);
        Ok(())
    }

    pub fn load(
        self,
        mut fetch: impl FnMut(&str, u64) -> io::Result<Vec<u8>>,
    ) -> io::Result<language::Resources> {
        let mut result = language::Resources::default();
        let mut remaining = MAX_TOTAL;
        let mut add = |bytes: Vec<u8>| -> io::Result<Arc<[u8]>> {
            remaining = remaining
                .checked_sub(bytes.len())
                .ok_or_else(|| io::Error::other(tr("Ressources limitées à 32 Mio au total")))?;
            Ok(bytes.into())
        };
        for (name, path) in self.files {
            result.files.insert(name, add(read(&path, MAX_FILE)?)?);
        }
        // Validate every local input before making the first explicit request.
        let mut pending = Vec::new();
        for (url, path) in self.responses {
            if let Some(path) = path {
                result
                    .responses
                    .insert(url, add(read(&path, MAX_RESPONSE)?)?);
            } else {
                pending.push(url);
            }
        }
        for url in pending {
            let bytes = fetch(&url, MAX_RESPONSE)?;
            if bytes.len() as u64 > MAX_RESPONSE {
                return Err(io::Error::other(tr("Réponse limitée à 64 Kio")));
            }
            result.responses.insert(url, add(bytes)?);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_explicit_https_requests_are_scheduled_once() {
        let local = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(local.path(), b"offline").unwrap();
        let mut plan = Plan::default();
        let url = "https://example.invalid/releve?q=2";
        for bad in [
            "http://example.invalid/",
            "https://user@example.invalid/x",
            "file:///test",
            "/relative",
            "https://example.invalid/#f",
        ] {
            assert!(plan.response(bad, None).is_err());
        }
        plan.response(url, None).unwrap();
        assert!(plan.response(url, Some(local.path().into())).is_err());
        plan.response("https://example.invalid/local", Some(local.path().into()))
            .unwrap();
        let mut calls = vec![];
        let r = plan
            .load(|u, n| {
                calls.push(u.to_string());
                assert_eq!(n, 65536);
                Ok(b"granted".to_vec())
            })
            .unwrap();
        assert_eq!(calls, [url]);
        assert_eq!(&*r.responses[url], b"granted");
        assert_eq!(&*r.responses["https://example.invalid/local"], b"offline");
    }

    #[test]
    fn no_fetch_after_an_invalid_local_input_and_no_oversized_reply() {
        let mut plan = Plan::default();
        let url = "https://example.invalid/test";
        plan.response(url, None).unwrap();
        plan.response("https://example.invalid/test2", Some(PathBuf::from(".")))
            .unwrap();
        assert!(plan.load(|_, _| panic!()).is_err());
        let mut plan = Plan::default();
        plan.response(url, None).unwrap();
        assert!(plan.load(|_, _| Ok(vec![0; 65537])).is_err());
    }
}
