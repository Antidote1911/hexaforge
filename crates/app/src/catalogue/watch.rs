//! One explicitly chosen source, a verified offline snapshot, and an
//! independent opt-in for daily checks. Checks never install resources.
use super::*;
use crate::interface::tr;
use crate::services::Settings;
use std::{
    io::{BufRead, BufReader, Write},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
#[cfg(test)]
mod tests;
mod ui;

const CACHE: &str = "catalogue-source.cache";
const AUTOMATIC: &str = "catalogue-quotidien.json";
const HEADER_LIMIT: u64 = 16384;
const DAY: u64 = 86_400;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Origin {
    File(#[serde(with = "config::portable")] PathBuf),
    Https(String),
}

impl Origin {
    fn parse(value: &str) -> io::Result<Self> {
        let value = value.trim();
        if value.is_empty() || value.len() > 4096 || value.chars().any(char::is_control) {
            return Err(invalid(tr("Indiquez un fichier ou une adresse HTTPS")));
        }
        let source = if value.contains("://") {
            Self::Https(value.to_owned())
        } else {
            Self::File(std::path::absolute(value)?)
        };
        source.extension()?;
        Ok(source)
    }
    fn label(&self) -> String {
        match self {
            Self::File(path) => path.display().to_string(),
            Self::Https(url) => url.clone(),
        }
    }
    fn extension(&self) -> io::Result<String> {
        let bad = || {
            invalid(tr(
                "Adresse HTTPS attendue, sans identifiant, paramètres ni fragment",
            ))
        };
        let suffix = match self {
            Self::File(path) if path.is_absolute() => path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase(),
            Self::File(_) => return Err(invalid(tr("Chemin de catalogue incomplet"))),
            Self::Https(url) => {
                let uri = url.parse::<ureq::http::Uri>().map_err(|_| bad())?;
                if uri.scheme_str() != Some("https")
                    || url.len() > 4096
                    || uri.host().is_none_or(str::is_empty)
                    || uri
                        .authority()
                        .is_none_or(|a| a.as_str().contains(['@', '%']))
                    || url.contains(['?', '#', '\\'])
                    || uri.port_u16() == Some(0)
                {
                    return Err(bad());
                }
                Path::new(uri.path())
                    .extension()
                    .and_then(|v| v.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase()
            }
        };
        match suffix.as_str() {
            "hfpkg" | "hflist" | "xml" => Ok(suffix),
            _ => Err(invalid(tr("Choisissez une source .hfpkg, .hflist ou .xml"))),
        }
    }

    fn max(&self) -> io::Result<u64> {
        Ok(if self.extension()? == "xml" {
            MAX_MANIFEST
        } else {
            MAX_SOURCE
        })
    }

    fn entries(&self, bytes: &[u8]) -> io::Result<Vec<Entry>> {
        if bytes.is_empty() || bytes.len() as u64 > self.max()? {
            return Err(invalid(tr("Catalogue vide ou trop volumineux")));
        }
        let entries = match self.extension()?.as_str() {
            "hflist" => lists::decode(bytes)?,
            "xml" => legacy::parse(
                std::str::from_utf8(bytes)
                    .map_err(|_| invalid(tr("Catalogue XML UTF-8 attendu")))?,
                None,
            )?,
            _ => source::checked_package(bytes)?,
        };
        if entries.is_empty() {
            return Err(invalid(tr("Catalogue vide")));
        }
        Ok(entries)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    origin: Origin,
    checked: u64,
    sha256: String,
    count: usize,
    updates: usize,
}

impl Header {
    fn read(profile: &Path) -> io::Result<(Self, impl Read)> {
        let path = profile.join(CACHE);
        let meta = path.symlink_metadata()?;
        if !meta.is_file() || meta.len() > MAX_SOURCE + HEADER_LIMIT {
            return Err(invalid(tr("Copie du catalogue incorrecte")));
        }
        let mut input = BufReader::new(fs::File::open(path)?);
        let mut line = Vec::new();
        input
            .by_ref()
            .take(HEADER_LIMIT)
            .read_until(b'\n', &mut line)?;
        if line.pop() != Some(b'\n') {
            return Err(invalid(tr("En-tête de catalogue incomplet")));
        }
        let header: Self = serde_json::from_slice(&line)?;
        header.origin.extension()?;
        if header.count > MAX_ITEMS || header.updates > header.count || header.sha256.len() != 64 {
            return Err(invalid(tr("En-tête de catalogue incorrect")));
        }
        Ok((header, input))
    }

    fn write(&self, profile: &Path, bytes: &[u8]) -> io::Result<()> {
        let line = serde_json::to_vec(self)?;
        if line.len() as u64 >= HEADER_LIMIT {
            return Err(invalid(tr("En-tête de catalogue trop long")));
        }
        config::write_atomic(&profile.join(CACHE), |out| {
            out.write_all(&line)?;
            out.write_all(b"\n")?;
            out.write_all(bytes)
        })
    }

    fn due(
        &self,
        automatic: &Option<Origin>,
        settings: &Settings,
        current: u64,
        retry: u64,
    ) -> bool {
        automatic.as_ref() == Some(&self.origin)
            && current >= self.checked.saturating_add(DAY).max(retry)
            && !(matches!(self.origin, Origin::Https(_)) && *settings == Settings::Offline)
    }
}

pub(super) fn cached(roots: &Roots) -> io::Result<Vec<Entry>> {
    let (header, input) = Header::read(&roots.profile)?;
    let bytes = read_limited(input, header.origin.max()?)?;
    if digest(&bytes, Algorithm::Sha256)? != header.sha256 {
        return Err(invalid(tr("La copie du catalogue a changé sur disque")));
    }
    header.origin.entries(&bytes)
}

fn check(
    roots: Roots,
    origin: Origin,
    fetch: impl FnOnce(&str, u64) -> io::Result<Vec<u8>>,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Header> {
    let cancelled = || io::Error::new(io::ErrorKind::Interrupted, tr("Vérification interrompue"));
    if !progress(0, 100) {
        return Err(cancelled());
    }
    let max = origin.max()?;
    let bytes = match &origin {
        Origin::File(path) => read_file(path, max)?,
        Origin::Https(url) => fetch(url, max)?,
    };
    if !progress(20, 100) {
        return Err(cancelled());
    }
    let entries = origin.entries(&bytes)?;
    let data = Contents::inspect(Source::Saved, roots, entries, &mut |n, total| {
        progress(40 + n * 59 / total.max(1), 100)
    })?;
    let saved = Header {
        checked: now(),
        origin,
        count: data.rows.len(),
        updates: data
            .rows
            .iter()
            .filter(|r| r.local.status == Status::Update)
            .count(),
        sha256: digest(&bytes, Algorithm::Sha256)?,
    };
    if !progress(99, 100) {
        return Err(cancelled());
    }
    saved.write(&data.roots.profile, &bytes)?;
    progress(100, 100);
    Ok(saved)
}

#[derive(Default)]
pub(super) struct Monitor {
    pub open: bool,
    input: String,
    last: Option<Header>,
    automatic: Option<Origin>,
    retry: u64,
    pending: Option<Job<Header>>,
    error: String,
}

impl Monitor {
    pub fn restore(&mut self, profile: &Path) -> io::Result<()> {
        match Header::read(profile) {
            Ok((header, _)) => {
                self.input = header.origin.label();
                self.last = Some(header);
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => self.error = e.to_string(),
        }
        self.automatic = config::load(&profile.join(AUTOMATIC))?;
        Ok(())
    }

    fn start(&mut self, settings: &Settings, origin: Origin) {
        let roots = Roots::current();
        let settings = settings.clone();
        self.error.clear();
        self.pending = Some(Job::named("Vérification du catalogue", move |progress| {
            check(
                roots?,
                origin,
                |url, max| settings.download(url, max),
                progress,
            )
        }));
    }

    fn set_daily(&mut self, profile: &Path, origin: Option<Origin>) -> io::Result<()> {
        config::save(&profile.join(AUTOMATIC), &origin)?;
        self.automatic = origin;
        self.retry = 0;
        Ok(())
    }

    pub fn poll(&mut self, ctx: &Context, settings: &Settings, message: &mut String) {
        if let Some(result) = Job::poll(&mut self.pending) {
            match result {
                Ok(header) => {
                    self.retry = 0;
                    if self
                        .automatic
                        .as_ref()
                        .is_some_and(|origin| origin != &header.origin)
                        && let Err(e) =
                            config::path("").and_then(|path| self.set_daily(&path, None))
                    {
                        self.error = e.to_string();
                    }
                    if header.updates > 0 {
                        *message = format!(
                            "{} · {} {}",
                            crate::interface::tr("Catalogue de ressources"),
                            header.updates,
                            crate::interface::tr(if header.updates == 1 {
                                "mise à jour disponible"
                            } else {
                                "mises à jour disponibles"
                            })
                        );
                    }
                    self.last = Some(header);
                }
                Err(e) => {
                    self.retry = now().saturating_add(3600);
                    self.error = e.to_string();
                }
            }
        }
        if self.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        } else if let Some(header) = &self.last
            && self.automatic.as_ref() == Some(&header.origin)
        {
            if header.due(&self.automatic, settings, now(), self.retry) {
                self.start(settings, header.origin.clone());
                ctx.request_repaint_after(Duration::from_millis(100));
            } else {
                ctx.request_repaint_after(Duration::from_secs(60));
            }
        }
    }
}
