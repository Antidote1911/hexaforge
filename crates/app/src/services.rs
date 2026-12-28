use crate::interface::say;
use crate::interface::tr;
use crate::{config, job::Job, theme::*};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{io, time::Duration};
use ureq::{Agent, Proxy, http::uri::Authority};

const PROBE: &str = "https://github.com/";
const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Settings {
    #[default]
    Offline,
    Direct,
    Environment,
    Proxy {
        address: String,
    },
}

fn manual(address: &str) -> io::Result<Proxy> {
    let invalid = || {
        io::Error::other(tr(
            "Indiquez le protocole, l’hôte et le port du proxy, sans identifiant ni chemin.",
        ))
    };
    let (scheme, endpoint) = address.split_once("://").ok_or_else(invalid)?;
    if address.len() > 320
        || !matches!(scheme, "http" | "https" | "socks5" | "socks5h")
        || endpoint.contains(['@', '/', '?', '#', '%', '\\'])
    {
        return Err(invalid());
    }
    let authority = endpoint.parse::<Authority>().map_err(|_| invalid())?;
    if authority.host().is_empty() || authority.port_u16().is_none_or(|port| port == 0) {
        return Err(invalid());
    }
    Proxy::new(address).map_err(|_| invalid())
}

impl Settings {
    pub fn startup(quiet: bool) -> io::Result<(Self, bool)> {
        Self::read_profile(&config::path("services.json")?, quiet)
    }

    fn read_profile(path: &std::path::Path, quiet: bool) -> io::Result<(Self, bool)> {
        if !path.try_exists()? {
            return Ok((Self::Offline, !quiet));
        }
        let settings: Self = config::load(path)?;
        settings.validate()?;
        Ok((settings, false))
    }

    pub fn load() -> io::Result<Self> {
        Ok(Self::startup(true)?.0)
    }

    pub fn validate(&self) -> io::Result<()> {
        if let Self::Proxy { address } = self {
            manual(address)?;
        }
        Ok(())
    }

    // Construct an agent only for an explicitly requested operation. No global
    // environment changes, persistent cookies or redirects to another service.
    pub(crate) fn agent(&self) -> io::Result<Agent> {
        let proxy = match self {
            Self::Offline => return Err(io::Error::other(tr("Services en ligne désactivés"))),
            Self::Direct => None,
            Self::Environment => Some(Proxy::try_from_env().ok_or_else(|| {
                io::Error::other(tr("Aucun proxy valide dans les variables d’environnement"))
            })?),
            Self::Proxy { address } => Some(manual(address)?),
        };
        Ok(Agent::config_builder()
            .proxy(proxy)
            .timeout_global(Some(TIMEOUT))
            .max_redirects(0)
            .https_only(true)
            .user_agent(concat!(
                "HexaForge/",
                env!("CARGO_PKG_VERSION"),
                " (https://github.com/Antidote1911/hexaforge)"
            ))
            .build()
            .new_agent())
    }

    pub(crate) fn download(&self, url: &str, limit: u64) -> io::Result<Vec<u8>> {
        let response = self.agent()?.get(url).call().map_err(connection_error)?;
        download_response(response, limit)
    }

    fn probe(&self, url: &str) -> io::Result<u16> {
        self.agent()?
            .head(url)
            .call()
            .map(|response| response.status().as_u16())
            .map_err(connection_error)
    }
}

fn download_response(
    mut response: ureq::http::Response<ureq::Body>,
    limit: u64,
) -> io::Result<Vec<u8>> {
    use io::Read;
    if response.status().as_u16() != 200 {
        return Err(io::Error::other(say!(
            "Le service a répondu HTTP {}" => "The service returned HTTP {}",
            response.status().as_u16()
        )));
    }
    let mut bytes = vec![];
    response
        .body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| io::Error::other(tr("Téléchargement interrompu")))?;
    if bytes.is_empty() || bytes.len() as u64 > limit {
        return Err(io::Error::other(tr("Réponse vide ou trop volumineuse")));
    }
    Ok(bytes)
}

pub(crate) fn connection_error(e: ureq::Error) -> io::Error {
    match e {
        ureq::Error::Timeout(_) => {
            io::Error::new(io::ErrorKind::TimedOut, tr("Délai de connexion dépassé"))
        }
        ureq::Error::HostNotFound => io::Error::other(tr("Hôte introuvable")),
        ureq::Error::ConnectProxyFailed(_) => {
            io::Error::other(tr("Connexion refusée par le proxy"))
        }
        ureq::Error::StatusCode(code) => io::Error::other(
            say!("Le service a répondu HTTP {code}" => "The service returned HTTP {code}"),
        ),
        // Error details from a proxy or the environment can include private data.
        _ => io::Error::other(tr(
            "Connexion impossible. Vérifiez le réseau, le proxy et les certificats.",
        )),
    }
}

impl crate::App {
    pub(crate) fn services_notice(&mut self, ui: &mut Ui) {
        if !self.first_services {
            return;
        }
        Panel::bottom("network-notice").frame(strip(colors().surface)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(colors().value, tr("Hors ligne"));
                ui.label(tr("Aucune recherche de mise à jour, statistique d’usage ou transmission de rapport de plantage."));
                if ui.button(tr("Aperçu et réglages…")).clicked() {
                    self.settings_manager = Some(crate::preferences::Manager::services(self));
                }
                if ui.button(tr("Rester hors ligne")).clicked() {
                    match config::path("services.json").and_then(|path| config::save(&path, &Settings::Offline)) {
                        Ok(()) => {
                            self.services = Settings::Offline;
                            self.first_services = false;
                        }
                        Err(e) => self.message = e.to_string(),
                    }
                }
            });
        });
    }
}

fn preview(ui: &mut Ui) {
    ui.separator();
    ui.label(small(tr("APERÇU DES ÉCHANGES RÉSEAU")));
    for (name, description) in [
        (
            "Mises à jour",
            "HexaForge consulte api.github.com pour ses versions et le serveur choisi pour le catalogue. Chaque vérification quotidienne est facultative.",
        ),
        (
            "Statistiques d’usage",
            "Aucune collecte. Aucun identifiant de suivi.",
        ),
        (
            "Rapports de plantage",
            "Aucun envoi automatique de rapport, de journal ou de document.",
        ),
        (
            "Éditeur de sauvegardes",
            "Un Gist public demandé en ligne transmet son identifiant à api.github.com.",
        ),
        (
            "Fichiers distants",
            "OpenSSH reçoit l’hôte, le compte et le chemin choisis. Sa configuration est indépendante du proxy HTTP.",
        ),
        (
            "Réception UDP",
            "L’écoute ouvre le port choisi jusqu’à l’arrêt ou la fermeture de la fenêtre. Aucune réponse n’est envoyée.",
        ),
        (
            "Requêtes HTTP et TCP",
            "Seul un envoi manuel transmet les données choisies. Le serveur TCP accepte une connexion locale par démarrage.",
        ),
        (
            "Wikipédia",
            "Une recherche transmet le titre saisi à l’édition de Wikipédia choisie. Aucun contenu de l’éditeur n’est joint.",
        ),
        (
            "Carte",
            "Quand vous ouvrez la carte, le navigateur reçoit les coordonnées affichées pour Google Maps.",
        ),
        (
            "Palette de commandes",
            "Après confirmation, le navigateur reçoit uniquement l’adresse affichée dans la palette.",
        ),
        (
            "Interface locale",
            "La réception de modèles écoute uniquement sur cet ordinateur après activation. Aucun document n’est transmis.",
        ),
        (
            "Test de connexion",
            "Une requête HEAD vers github.com, uniquement si vous cliquez sur Tester la connexion.",
        ),
    ] {
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr(name));
            ui.label(tr(description));
        });
    }
    ui.label(small(tr("Une requête HTTPS communique l’adresse IP de connexion et la version d’HexaForge au serveur. Les paramètres du navigateur sont indépendants.")));
}

pub(crate) struct Editor {
    pub settings: Settings,
    pending: Option<Job<u16>>,
    result: Option<io::Result<u16>>,
}

impl Editor {
    pub fn new(settings: &Settings) -> Self {
        Self {
            settings: settings.clone(),
            pending: None,
            result: None,
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        if let Some(result) = Job::poll(&mut self.pending) {
            self.result = Some(result);
        }
        ui.label(small(tr("ACCÈS AUX SERVICES EN LIGNE")));
        ui.label(tr("Le mode hors ligne désactive HTTP, HTTPS, TCP, les fichiers distants et l’écoute UDP. Le proxy concerne uniquement HTTP et HTTPS."));
        let before = self.settings.clone();
        ui.add_enabled_ui(self.pending.is_none(), |ui|{
            ui.horizontal_wrapped(|ui|{
                ui.selectable_value(&mut self.settings,Settings::Offline,tr("Hors ligne"));
                ui.selectable_value(&mut self.settings,Settings::Direct,tr("Connexion directe"));
                ui.selectable_value(&mut self.settings,Settings::Environment,tr("Environnement"));
                let manual = matches!(self.settings, Settings::Proxy{..});
                if ui.selectable_label(manual,tr("Proxy manuel")).clicked() && !manual {
                    self.settings=Settings::Proxy{address:String::new()};
                }
            });
            match &mut self.settings {
                Settings::Offline => { ui.label(small(tr("Aucune requête vers un service en ligne."))); }
                Settings::Direct => { ui.label(small(tr("Connexion sans proxy, même si les variables d’environnement en indiquent un."))); }
                Settings::Environment => {
                    ui.label(small(tr("Lecture de ALL_PROXY, HTTPS_PROXY ou HTTP_PROXY et des exceptions NO_PROXY. Les valeurs restent dans l’environnement.")));
                }
                Settings::Proxy{address} => {
                    ui.add(TextEdit::singleline(address).hint_text("http://proxy.example:8080").char_limit(320).desired_width(f32::INFINITY));
                    ui.label(small(tr("HTTP, HTTPS, SOCKS5 ou SOCKS5H avec port obligatoire. Utilisez l’environnement pour un proxy avec authentification.")));
                }
            }
        });
        if before != self.settings {
            self.result = None;
        }
        preview(ui);
        if self.settings == Settings::Offline {
            return;
        }
        ui.separator();
        let validation = self.settings.validate();
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    validation.is_ok() && self.pending.is_none(),
                    Button::new(tr("Tester la connexion")),
                )
                .clicked()
            {
                let settings = self.settings.clone();
                self.result = None;
                self.pending = Some(Job::spawn(move |_| settings.probe(PROBE)));
            }
            if self.pending.is_some() {
                ui.spinner();
                ui.label(small(tr("Connexion en cours…")));
                ui.ctx().request_repaint_after(Duration::from_millis(100));
            } else if let Err(e) = validation {
                ui.colored_label(colors().warning, e.to_string());
            } else if let Some(result) = &self.result {
                match result {
                    Ok(code) => {
                        ui.colored_label(colors().value, say!("Connexion établie · HTTP {code}" => "Connection established · HTTP {code}"))
                    }
                    Err(e) => ui.colored_label(colors().warning, e.to_string()),
                };
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::Instant,
    };
    use ureq::ProxyProtocol;

    #[test]
    fn first_visit_stays_offline_until_a_choice_is_saved() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("services.json");
        assert_eq!(
            Settings::read_profile(&path, false)?,
            (Settings::Offline, true)
        );
        assert_eq!(
            Settings::read_profile(&path, true)?,
            (Settings::Offline, false)
        );
        assert!(!path.exists());
        for choice in [Settings::Offline, Settings::Direct, Settings::Environment] {
            config::save(&path, &choice)?;
            assert_eq!(Settings::read_profile(&path, false)?, (choice, false));
        }
        std::fs::write(&path, "invalid")?;
        assert!(Settings::read_profile(&path, false).is_err());
        Ok(())
    }

    #[test]
    fn offline_is_the_default_and_direct_ignores_environment() -> io::Result<()> {
        assert!(Settings::default().agent().is_err());
        let direct = Settings::Direct.agent()?;
        assert!(direct.config().proxy().is_none());
        assert!(direct.config().https_only());
        assert_eq!(direct.config().max_redirects(), 0);
        assert!(Settings::Direct.probe("http://example.invalid/").is_err());
        Ok(())
    }

    #[test]
    fn manual_proxy_protocols_and_ports_round_trip() -> io::Result<()> {
        for (address, protocol, resolve) in [
            ("http://127.0.0.1:8080", ProxyProtocol::Http, false),
            ("https://proxy.example:3128", ProxyProtocol::Https, false),
            ("socks5://[::1]:1080", ProxyProtocol::Socks5, true),
            ("socks5h://localhost:1080", ProxyProtocol::Socks5h, false),
        ] {
            let settings = Settings::Proxy {
                address: address.to_string(),
            };
            let copy: Settings = serde_json::from_slice(&serde_json::to_vec(&settings)?)?;
            let agent = copy.agent()?;
            let proxy = agent.config().proxy().unwrap();
            assert_eq!(proxy.protocol(), protocol);
            assert_eq!(proxy.resolve_target(), resolve);
            assert_eq!(
                proxy.port(),
                address.rsplit_once(':').unwrap().1.parse::<u16>().unwrap()
            );
        }
        Ok(())
    }

    #[test]
    fn proxy_rejects_credentials_invalid_ports_and_paths_without_echoing_input() {
        for address in [
            "http://secret:private@example.org:8080",
            "http://secret@example.org:8080",
            "http://:8080",
            "proxy.invalid:1234",
            "https://proxy.invalid",
            "http://localhost:0",
            "http://localhost:65536",
            "ftp://localhost:1234",
            "http://localhost:1234/",
            "http://localhost:1234?private",
            "http://localhost:1234#secret",
            "http://user%40example.org:8080",
            "http://host name:80",
        ] {
            let error = manual(address).unwrap_err().to_string();
            assert!(!error.contains("secret") && !error.contains("private"));
        }
    }

    #[test]
    fn only_a_complete_bounded_download_response_is_accepted() {
        let response = |status: u16, content: &str| {
            ureq::http::Response::builder()
                .status(status)
                .body(ureq::Body::builder().data(content))
                .unwrap()
        };
        assert_eq!(download_response(response(200, "all"), 3).unwrap(), b"all");
        for (status, data) in [
            (200, ""),
            (200, "long"),
            (206, "cut"),
            (302, "url"),
            (404, "err"),
        ] {
            assert!(download_response(response(status, data), 3).is_err());
        }
    }

    #[test]
    fn explicit_https_request_goes_to_the_local_proxy() -> io::Result<()> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let settings = Settings::Proxy {
            address: format!("http://{}", listener.local_addr()?),
        };
        listener.set_nonblocking(true)?;
        let client = thread::spawn(move || settings.probe("https://example.invalid/"));
        let start = Instant::now();
        let mut socket = loop {
            match listener.accept() {
                Ok((socket, _)) => break socket,
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        && start.elapsed() < Duration::from_secs(3) =>
                {
                    thread::sleep(Duration::from_millis(5))
                }
                Err(e) => return Err(e),
            }
        };
        socket.set_read_timeout(Some(Duration::from_secs(2)))?;
        let mut request = Vec::new();
        let mut buf = [0; 512];
        while request.len() < 4096 && !request.ends_with(b"\r\n\r\n") {
            let n = socket.read(&mut buf)?;
            if n == 0 {
                break;
            }
            request.extend_from_slice(&buf[..n]);
        }
        socket.write_all(
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        drop(socket);
        assert!(client.join().unwrap().is_err());
        assert!(request.starts_with(b"CONNECT example.invalid:443 HTTP/"));
        Ok(())
    }
}
