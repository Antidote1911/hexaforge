use super::*;
use std::fs;

fn version(text: &str) -> Version {
    Version::parse(text).unwrap()
}

const RESULTS: &[u8] = br#"[
    {"tag_name":"v0.9.0", "prerelease":false, "draft":false},
    {"tag_name":"v0.10.0", "prerelease":false, "draft":false, "body":"Version stable",
        "html_url":"https://example.invalid/ignore", "published_at":"2026-11-25T05:10:20Z"},
    {"tag_name":"v0.11.0-beta.3", "prerelease":false, "draft":false, "body":"![img](https://example.invalid/ignore)"},
    {"tag_name":"v0.11.0-beta.12", "prerelease":true, "draft":false},
    {"tag_name":"0.10.1", "prerelease":true, "draft":false},
    {"tag_name":"v2.0.0", "prerelease":false, "draft":true},
    {"tag_name":"v8.8.8?url=other", "prerelease":false, "draft":false},
    {"tag_name":"nightly", "prerelease":true, "draft":false}
]"#;

#[test]
fn channels_exclude_drafts_and_choose_versions_by_precedence() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(CACHE);
    let list = check(&path, |url, limit| {
        assert_eq!(
            url,
            "https://api.github.com/repos/Antidote1911/hexaforge/releases?per_page=100"
        );
        assert_eq!(limit, 4 << 20);
        Ok(RESULTS.to_vec())
    })?;
    let tags = |dev| {
        list.visible(dev)
            .map(|r| r.tag_name.as_str())
            .collect::<Vec<_>>()
    };
    assert_eq!(tags(false), ["v0.10.0", "v0.9.0"]);
    assert_eq!(
        tags(true),
        [
            "v0.11.0-beta.12",
            "v0.11.0-beta.3",
            "0.10.1",
            "v0.10.0",
            "v0.9.0"
        ]
    );
    assert_eq!(
        list.status(&version("0.10.0+build.2"), false),
        Some(Status::Same)
    );
    assert_eq!(
        list.status(&version("0.11.0-beta.12"), false),
        Some(Status::StableReturn)
    );
    assert_eq!(list.status(&version("0.10.0"), true), Some(Status::Newer));
    assert_eq!(list.status(&version("0.12.0"), true), Some(Status::Older));
    let stored = Feed::read(&path)?;
    let first = stored.visible(false).next().unwrap();
    assert_eq!(
        first.url().unwrap(),
        "https://github.com/Antidote1911/hexaforge/releases/tag/v0.10.0"
    );
    assert_eq!(first.body.as_deref(), Some("Version stable"));
    assert!(!fs::read_to_string(path)?.contains("html_url"));
    Ok(())
}

#[test]
fn bad_responses_preserve_the_last_complete_feed() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(CACHE);
    check(&path, |_, _| Ok(RESULTS.to_vec()))?;
    let before = fs::read(&path)?;
    for response in [
        "oops",
        "{}",
        "[{}]",
        r#"[{"draft":false,"tag_name":"v1.0.0/../","prerelease":false}]"#,
    ] {
        assert!(check(&path, |_, _| Ok(response.as_bytes().to_vec())).is_err());
    }
    assert!(check(&path, |_, _| Err(io::Error::other("indisponible"))).is_err());
    assert_eq!(before, fs::read(&path)?);
    let empty = check(&path, |_, _| Ok(b"[]".to_vec()))?;
    assert_eq!(empty.status(&installed(), true), None);
    assert!(Feed::read(&path)?.releases.is_empty());
    let f = File::create(&path)?;
    f.set_len(LIMIT + 1)?;
    assert!(Feed::read(&path).is_err());
    Ok(())
}

#[test]
fn daily_checks_require_both_permissions_and_honor_the_last_check() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut u = Updates::default();
    u.restore_from(dir.path().into())?;
    assert_eq!(u.delay(&Settings::Direct, now()), None);
    u.start(&Settings::Offline);
    assert!(u.working.is_none());
    u.store(Preferences {
        development: true,
        daily: true,
    })?;
    u.feed = check(&dir.path().join(CACHE), |_, _| Ok(RESULTS.to_vec()))?;
    let mut u = Updates::default();
    u.restore_from(dir.path().into())?;
    assert!(u.prefs.development);
    let last = u.feed.checked;
    assert_eq!(u.delay(&Settings::Offline, last + DAY), None);
    assert_eq!(u.delay(&Settings::Direct, last + DAY - 1), Some(1));
    assert_eq!(u.delay(&Settings::Direct, last + DAY), Some(0));
    u.retry = last + DAY * 2;
    assert_eq!(u.delay(&Settings::Direct, last + DAY), Some(DAY));
    u.selected = 2;
    u.store(Preferences::default())?;
    assert_eq!(u.selected, 0);
    assert_eq!(u.delay(&Settings::Direct, last + DAY * 4), None);
    Ok(())
}
