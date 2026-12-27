//! An explicit lookup by article title, with no automatic input from the editor.
#[cfg(test)]
mod tests;
mod ui;
use crate::{
    interface::{Language, tr},
    job::Job,
    services::Settings,
};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::Deserialize;
use std::io;

const LIMIT: u64 = 128 << 10;
const LICENSE: &str = "https://creativecommons.org/licenses/by-sa/4.0/";
const EDITIONS: &[(&str, &str)] = &[
    ("fr", "Français"),
    ("en", "English"),
    ("de", "Deutsch"),
    ("es", "Español"),
    ("it", "Italiano"),
    ("pt", "Português"),
    ("nl", "Nederlands"),
    ("ca", "Català"),
    ("cs", "Čeština"),
    ("da", "Dansk"),
    ("fi", "Suomi"),
    ("sv", "Svenska"),
    ("pl", "Polski"),
    ("hu", "Magyar"),
    ("ro", "Română"),
    ("tr", "Türkçe"),
    ("el", "Grec"),
    ("ru", "Russe"),
    ("uk", "Ukrainien"),
    ("ar", "Arabe"),
    ("zh", "Chinois"),
    ("ja", "Japonais"),
    ("ko", "Coréen"),
];

struct Query {
    code: &'static str,
    url: String,
}

impl Query {
    fn new(index: usize, term: &str) -> io::Result<Self> {
        let &(code, _) = EDITIONS
            .get(index)
            .ok_or_else(|| io::Error::other(tr("Édition inconnue")))?;
        let term = term.trim();
        if term.is_empty()
            || term.len() > 255
            || term.contains(['|', '#', '[', ']', '{', '}', '<', '>'])
            || term.chars().any(char::is_control)
        {
            return Err(io::Error::other(tr(
                "Saisissez un seul titre d’article, sans section, de 255 octets maximum.",
            )));
        }
        let title = utf8_percent_encode(term, NON_ALPHANUMERIC);
        Ok(Self {
            code,
            url: format!(
                "https://{code}.wikipedia.org/w/api.php?action=query&format=json&formatversion=2&redirects=1&prop=extracts&exintro=1&explaintext=1&exchars=1200&titles={title}"
            ),
        })
    }

    fn fetch(self, settings: &Settings) -> io::Result<Article> {
        let data = settings.download(&self.url, LIMIT)?;
        self.parse(&data)
    }

    fn parse(&self, bytes: &[u8]) -> io::Result<Article> {
        #[derive(Deserialize)]
        struct Response {
            query: Option<Results>,
            error: Option<serde_json::Value>,
        }
        #[derive(Deserialize)]
        struct Results {
            pages: Vec<Page>,
        }
        #[derive(Deserialize)]
        struct Page {
            pageid: Option<u64>,
            ns: Option<i32>,
            title: String,
            missing: Option<bool>,
            invalid: Option<bool>,
            extract: Option<String>,
        }
        let invalid = || io::Error::other(tr("Réponse de Wikipédia non reconnue"));
        let missing = || {
            io::Error::new(
                io::ErrorKind::NotFound,
                tr("Aucun article pour ce titre. Vérifiez le titre et la langue."),
            )
        };
        if bytes.len() as u64 > LIMIT {
            return Err(invalid());
        }
        let response: Response = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if response.error.is_some() {
            return Err(io::Error::other(tr("Wikipédia a refusé cette recherche.")));
        }
        let Some(results) = response.query else {
            return Err(missing());
        };
        let [page]: [Page; 1] = results.pages.try_into().map_err(|_| invalid())?;
        if page.missing == Some(true) || page.invalid == Some(true) || page.ns != Some(0) {
            return Err(missing());
        }
        let id = page.pageid.filter(|&n| n > 0).ok_or_else(invalid)?;
        if page.title.trim().is_empty()
            || page.title.len() > 1024
            || page.title.chars().any(char::is_control)
        {
            return Err(invalid());
        }
        let extract = page.extract.unwrap_or_default();
        if extract.len() > 16384 {
            return Err(invalid());
        }
        // Never follow a URL supplied in a response. The article, its history
        // and the license remain reachable even for an empty introduction.
        Ok(Article {
            title: page.title,
            text: extract.trim().to_owned(),
            code: self.code,
            url: format!("https://{}.wikipedia.org/w/index.php?curid={id}", self.code),
        })
    }
}

struct Article {
    title: String,
    text: String,
    code: &'static str,
    url: String,
}

impl Article {
    fn citation(&self) -> String {
        format!(
            "{}\n\n{} — {} ({}), {}\n{}\nCC BY-SA 4.0 · {}",
            self.text,
            tr("Extrait de Wikipédia"),
            self.title,
            self.code,
            tr("contributeurs de Wikipédia"),
            self.url,
            LICENSE
        )
    }
}

#[derive(Default)]
pub(crate) struct Tool {
    open: bool,
    edition: Option<usize>,
    term: String,
    loading: Option<Job<Article>>,
    browser: Option<Job<bool>>,
    result: Option<Article>,
    error: String,
    focus: bool,
}

impl Tool {
    pub fn toggle(&mut self) {
        if self.open {
            *self = Self {
                edition: self.edition,
                ..Self::default()
            };
        } else {
            self.open = true;
            self.edition
                .get_or_insert(usize::from(Language::current() == Language::En));
            self.focus = true;
        }
    }

    fn start(&mut self, settings: &Settings) {
        if self.loading.is_some() || !self.open || *settings == Settings::Offline {
            return;
        }
        self.error.clear();
        self.result = None;
        match Query::new(self.edition.unwrap_or_default(), &self.term) {
            Err(e) => self.error = e.to_string(),
            Ok(request) => {
                let settings = settings.clone();
                self.loading = Some(Job::spawn(move |_| request.fetch(&settings)));
            }
        }
    }

    fn poll(&mut self, online: bool) {
        if !online {
            self.loading = None;
        }
        if let Some(result) = Job::poll(&mut self.loading) {
            match result {
                Ok(article) => self.result = Some(article),
                Err(e) => self.error = e.to_string(),
            }
        }
        if let Some(Err(e)) = Job::poll(&mut self.browser) {
            self.error = e.to_string();
        }
    }
}
