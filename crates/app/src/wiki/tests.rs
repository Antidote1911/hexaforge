use super::*;
use serde_json::json;
use std::io::ErrorKind;

fn fixture(page: serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"query":{"pages":[page]}})).unwrap()
}

fn sample() -> Vec<u8> {
    fixture(
        json!({"pageid":42,"ns":0,"title":"Octet","extract":"Un groupe de huit bits.\n\nExemple local.",
        "fullurl":"https://example.invalid/ignore","image":{"source":"https://example.invalid/image"}}),
    )
}

#[test]
fn one_percent_encoded_title_and_a_fixed_edition() {
    let q = Query::new(0, " C++ & café ? ").unwrap();
    assert!(q.url.starts_with("https://fr.wikipedia.org/w/api.php?"));
    assert!(q.url.ends_with("&titles=C%2B%2B%20%26%20caf%C3%A9%20%3F"));
    assert_eq!(q.url.matches("titles=").count(), 1);
    assert!(q.url.contains("&explaintext=1"));
    assert!(q.url.contains("&formatversion=2"));
    assert!(
        Query::new(1, "Byte")
            .unwrap()
            .url
            .starts_with("https://en.wikipedia.org/")
    );
    for (index, (code, _)) in EDITIONS.iter().enumerate() {
        assert!(code.bytes().all(|c| c.is_ascii_lowercase()));
        assert!(Query::new(index, "a").is_ok());
    }
    for term in ["   ", "a|b", "a#b", "a\nb", "<html>", &"é".repeat(128)] {
        assert!(Query::new(0, term).is_err());
    }
    assert!(Query::new(EDITIONS.len(), "x").is_err());
}

#[test]
fn source_and_license_follow_the_resolved_page_and_ignore_supplied_links() {
    let q = Query::new(0, "octet").unwrap();
    let article = q.parse(&sample()).unwrap();
    let citation = article.citation();
    assert!(citation.starts_with("Un groupe de huit bits."));
    assert!(citation.contains("Octet (fr)"));
    assert!(citation.contains("https://fr.wikipedia.org/w/index.php?curid=42"));
    assert!(citation.contains(LICENSE));
    assert!(!citation.contains("example.invalid"));
    let empty = q
        .parse(&fixture(json!({"pageid":72,"ns":0,"title":"Exemple"})))
        .unwrap();
    assert!(empty.text.is_empty() && empty.url.ends_with("curid=72"));
}

#[test]
fn missing_restricted_and_malformed_results_never_become_an_article() {
    let q = Query::new(1, "demo").unwrap();
    for page in [
        json!({"ns":0,"title":"x","missing":true}),
        json!({"title":"x","invalid":true}),
        json!({"title":"x","ns":2,"pageid":123,"extract":"user page"}),
    ] {
        assert_eq!(
            q.parse(&fixture(page)).err().unwrap().kind(),
            ErrorKind::NotFound
        );
    }
    for bytes in [
        b"{}".to_vec(),
        br#"{"error":{"code":"badvalue"}}"#.to_vec(),
        br#"{"query":{"pages":[]}}"#.to_vec(),
        br#"{"query":{"pages":[{"title":"a"},{"title":"b"}]}}"#.to_vec(),
        fixture(json!({"ns":0,"title":"x","pageid":0})),
        fixture(json!({"ns":0,"title":"x","pageid":7,"extract":"X".repeat(18000)})),
        vec![0; LIMIT as usize + 1],
    ] {
        assert!(q.parse(&bytes).is_err());
    }
}

#[test]
fn offline_never_starts_a_request_and_close_forgets_the_term() {
    let _scope = Language::En.enter();
    let mut t = Tool::default();
    t.toggle();
    assert_eq!(t.edition, Some(1));
    t.term = "byte".into();
    t.start(&Settings::Offline);
    assert!(t.loading.is_none());
    assert!(
        Query::new(1, &t.term)
            .unwrap()
            .fetch(&Settings::Offline)
            .is_err()
    );
    t.edition = Some(0);
    t.loading = Some(Job::spawn(|_| Query::new(0, "octet")?.parse(&sample())));
    t.poll(false);
    assert!(t.loading.is_none() && t.result.is_none());
    t.toggle();
    t.toggle();
    assert_eq!(t.edition, Some(0));
    assert!(t.term.is_empty());
}

#[test]
fn detached_result_renders_as_text_offline() {
    use eframe::egui::*;
    let ctx = Context::default();
    let mut t = Tool {
        open: true,
        edition: Some(0),
        term: "octet".into(),
        result: Some(Query::new(0, "octet").unwrap().parse(&sample()).unwrap()),
        ..Tool::default()
    };
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(738., 411.))),
            ..Default::default()
        },
        |ui| {
            assert!(!t.content(ui, &Settings::Offline));
        },
    );
    out.textures_delta.clear();
    let text = out
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(label) => Some(label.galley.text()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ");
    for label in [
        "Octet",
        "Un groupe de huit bits.",
        "CC BY-SA 4.0",
        "curid=42",
        "Hors ligne",
    ] {
        assert!(text.contains(label), "{label} absent de {text}");
    }
    assert!(t.browser.is_none() && t.loading.is_none());
}
