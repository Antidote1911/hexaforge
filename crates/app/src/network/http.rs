use super::*;
use std::io::Read;
use ureq::{
    Agent,
    http::{HeaderName, HeaderValue, Request},
};
use url::Url;

pub(super) const METHODS: &[&str] = &["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];
pub(super) const MAX_HEADERS: usize = 16 << 10;
pub(super) const MAX_URL: usize = 4096;

pub(super) struct Client {
    pub method: &'static str,
    pub url: String,
    pub headers: String,
    pub payload: Payload,
    pub error: String,
    pub reply: Option<Reply>,
    pub hex: bool,
    pending: Option<Exchange>,
}

impl Default for Client {
    fn default() -> Self {
        Self {
            method: METHODS[0],
            url: String::new(),
            headers: String::new(),
            payload: Payload::default(),
            error: String::new(),
            reply: None,
            hex: false,
            pending: None,
        }
    }
}

pub(super) struct Reply {
    pub status: String,
    pub headers: String,
    pub bytes: Vec<u8>,
}

struct Exchange {
    agent: Agent,
    job: Job<Reply>,
}

impl Drop for Exchange {
    fn drop(&mut self) {
        self.agent.clone().shutdown();
    }
}

impl Client {
    pub(super) fn has_body(&self) -> bool {
        !matches!(self.method, "HEAD" | "GET")
    }

    pub(super) fn request(&self) -> io::Result<Request<Vec<u8>>> {
        let bad_url = || {
            io::Error::other(tr(
                "Adresse HTTP ou HTTPS attendue, sans identifiant ni fragment.",
            ))
        };
        let input = self.url.trim();
        let url = Url::parse(input).map_err(|_| bad_url())?;
        if !matches!(url.scheme(), "http" | "https")
            || !input.split_once("://").is_some_and(|(scheme, rest)| {
                scheme.eq_ignore_ascii_case(url.scheme()) && !rest.starts_with('/')
            })
            || !url.has_host()
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || input.chars().any(char::is_control)
            || input.contains('\\')
            || url.port() == Some(0)
            || self.url.len() > MAX_URL
        {
            return Err(bad_url());
        }
        let mut builder = Request::builder().method(self.method).uri(url.as_str());
        if self.headers.len() > MAX_HEADERS {
            return Err(io::Error::other(tr("En-têtes limités à 16 Kio.")));
        }
        for (index, line) in self.headers.lines().enumerate() {
            if line.is_empty() {
                continue;
            }
            let invalid = || {
                io::Error::other(format!(
                    "{} {}",
                    tr("En-tête incorrect à la ligne"),
                    index + 1
                ))
            };
            let (name, value) = line.split_once(':').ok_or_else(invalid)?;
            let name = HeaderName::from_bytes(name.as_bytes()).map_err(|_| invalid())?;
            // Let the transport own routing, connection state and body framing.
            if matches!(
                name.as_str(),
                "host"
                    | "content-length"
                    | "transfer-encoding"
                    | "connection"
                    | "proxy-connection"
                    | "proxy-authorization"
                    | "upgrade"
                    | "trailer"
                    | "expect"
            ) {
                return Err(io::Error::other(format!(
                    "{} · {name}",
                    tr("En-tête réservé au transport")
                )));
            }
            let value =
                HeaderValue::from_str(value.trim_matches([' ', '\t'])).map_err(|_| invalid())?;
            builder = builder.header(name, value);
        }
        let data = if self.has_body() {
            self.payload.bytes()?
        } else {
            Vec::new()
        };
        builder.body(data).map_err(|_| bad_url())
    }

    pub(super) fn start(&mut self, settings: &Settings) -> io::Result<()> {
        if self.busy() {
            return Ok(());
        }
        self.error.clear();
        self.reply = None;
        let request = self.request()?;
        let agent = settings.agent()?;
        let worker = agent.clone();
        let job = Job::spawn(move |_| execute(worker, request));
        self.pending = Some(Exchange { agent, job });
        Ok(())
    }

    pub(super) fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub(super) fn cancel(&mut self) {
        self.pending = None;
    }

    pub(super) fn poll(&mut self, online: bool) {
        if !online {
            self.cancel();
        } else if let Some(result) = self.pending.as_mut().and_then(|p| p.job.finished()) {
            self.pending = None;
            match result {
                Ok(reply) => self.reply = Some(reply),
                Err(e) => self.error = e.to_string(),
            }
        }
    }
}

fn execute(agent: Agent, request: Request<Vec<u8>>) -> io::Result<Reply> {
    // Only this explicit exchange may use plain HTTP and inspect error pages.
    // Other services retain the agent's HTTPS-only policy.
    let request = agent
        .configure_request(request)
        .https_only(false)
        .http_status_as_error(false)
        .build();
    let mut response = if request.body().is_empty()
        && matches!(
            request.method().as_str(),
            "GET" | "HEAD" | "OPTIONS" | "DELETE"
        ) {
        agent.run(request.map(|_| ()))
    } else {
        agent.run(request)
    }
    .map_err(crate::services::connection_error)?;
    let status = format!("{:?} {}", response.version(), response.status());
    let mut headers = String::new();
    for (name, value) in response.headers() {
        headers.push_str(name.as_str());
        headers.push_str(": ");
        headers.push_str(&String::from_utf8_lossy(value.as_bytes()));
        headers.push('\n');
    }
    let mut bytes = vec![];
    response
        .body_mut()
        .as_reader()
        .take(MAX_RECEIVE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| io::Error::other(tr("Lecture de la réponse interrompue.")))?;
    if bytes.len() > MAX_RECEIVE {
        return Err(io::Error::other(tr("La réponse dépasse 8 Mio.")));
    }
    Ok(Reply {
        status,
        headers,
        bytes,
    })
}
