use super::*;
use crate::catalogue::tests::{apply, packet, roots};

const URL: &str = "https://example.invalid/resources/data.hfpkg";

#[test]
fn a_rebuild_recovers_local_files_installed_versions_and_restore_points() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = roots(dir.path());
    let package = packet(&dir.path().join("test.hfpkg"), "1.2", b"data", b"data")?
        .load()?
        .remove(0);
    apply(&r, &package, Action::Install)?;
    let sys = dir.path().join("sys");
    let other = dir.path().join("resources");
    fs::create_dir_all(sys.join("themes"))?;
    fs::write(sys.join("themes/day.json"), "{}")?;
    fs::create_dir_all(&other)?;
    fs::write(
        other.join("report.1sc"),
        "// Author: Rose\n// Version: 2.4\n// Category: Outils\n",
    )?;
    fs::write(other.join("ignore.json"), "{}")?;
    fs::write(other.join("ignore.exe"), "ignored")?;
    #[cfg(unix)]
    std::os::unix::fs::symlink(other.join("report.1sc"), other.join("lien.1sc"))?;
    r.other = vec![(other, false), (sys, true)];
    fs::write(
        r.profile.join("models/user.bt"),
        "// File Mask: *.foo\n// ID Bytes: AA 81\n",
    )?;
    let rebuild = || Contents::load(Source::Inventory, r.clone(), &mut |_, _| true);
    let list = rebuild()?;
    assert_eq!(list.rows.len(), 4);
    let row = |index: usize| &list.rows[index];
    assert_eq!(row(0).local.status, Status::System);
    assert_eq!(row(1).local.status, Status::Installed);
    assert_eq!(row(1).entry.releases[0].info.version, "1.2");
    assert_eq!(row(2).local.status, Status::External);
    assert_eq!(row(2).entry.releases[0].info.authors, "Rose");
    assert_eq!(row(2).entry.releases[0].info.category, "Outils");
    assert_eq!(row(3).local.status, Status::Local);
    assert_eq!(row(3).entry.releases[0].info.signature, "AA 81");
    assert!(
        list.rows
            .iter()
            .all(|row| row.local.sha256.is_some() && !row.entry.releases[0].available())
    );
    apply(&r, &package, Action::Remove)?;
    let removed = &rebuild()?.rows[1];
    assert_eq!(removed.local.status, Status::Removed);
    apply(&r, &removed.entry, Action::Restore)?;
    assert_eq!(fs::read(r.profile.join(package.key.relative()))?, b"data");
    Ok(())
}

#[test]
fn the_saved_source_works_without_its_original_and_never_installs_an_update() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let r = roots(dir.path());
    let p = dir.path().join("test.hfpkg");
    let v1 = packet(&p, "1", b"v1", b"v1")?.load()?.remove(0);
    apply(&r, &v1, Action::Install)?;
    packet(&p, "2", b"v2", b"v2")?;
    let header = check(
        r.clone(),
        Origin::File(p.clone()),
        |_, _| panic!("local"),
        &mut |_, _| true,
    )?;
    assert_eq!((header.count, header.updates), (1, 1));
    fs::rename(&p, p.with_extension("moved"))?;
    let data = Contents::load(Source::Saved, r.clone(), &mut |_, _| true)?;
    assert_eq!(data.rows[0].local.status, Status::Update);
    assert_eq!(fs::read(r.profile.join(v1.key.relative()))?, b"v1");
    assert_eq!(data.rows[0].entry.releases[0].read(Kind::Model)?, b"v2");
    let mut monitor = Monitor::default();
    monitor.restore(&r.profile)?;
    assert_eq!(monitor.last.unwrap().origin, Origin::File(p));
    assert_eq!(monitor.automatic, None);
    Ok(())
}

#[test]
fn failed_cancelled_and_invalid_checks_preserve_the_last_verified_snapshot() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let r = roots(dir.path());
    let p = dir.path().join("test.hfpkg");
    packet(&p, "1", b"ok", b"ok")?;
    let good = fs::read(&p)?;
    let url = Origin::parse(URL)?;
    let fetch = |s: &str, limit| {
        assert_eq!(s, URL);
        assert_eq!(limit, MAX_SOURCE);
        Ok(good.clone())
    };
    check(r.clone(), url.clone(), fetch, &mut |_, _| true)?;
    let path = r.profile.join(CACHE);
    let mut original = fs::read(&path)?;
    assert!(check(r.clone(), url.clone(), fetch, &mut |n, _| n < 99).is_err());
    assert!(
        check(
            r.clone(),
            url.clone(),
            |_, _| Err(io::Error::other("réseau")),
            &mut |_, _| true
        )
        .is_err()
    );
    packet(&p, "2", b"bad", b"ok")?;
    assert!(
        check(r.clone(), url.clone(), |_, _| fs::read(&p), &mut |_, _| {
            true
        })
        .is_err()
    );
    assert!(
        check(
            r.clone(),
            url,
            |s, n| Settings::Offline.download(s, n),
            &mut |_, _| true
        )
        .is_err()
    );
    assert_eq!(original, fs::read(&path)?);
    assert_eq!(cached(&r)?[0].releases[0].read(Kind::Model)?, b"ok");
    *original.last_mut().unwrap() ^= 1;
    fs::write(&path, original)?;
    assert!(cached(&r).is_err());
    Ok(())
}

#[test]
fn daily_checks_are_bound_to_the_selected_source_and_honour_offline_mode() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let r = roots(dir.path());
    let url = Origin::parse("https://example.invalid/models.hflist")?;
    let list = br#"{"format":1,"records":[{"key":{"kind":"model","filename":"x.bt"},"info":{"version":"1"}}]}"#;
    let h = check(
        r.clone(),
        url.clone(),
        |_, _| Ok(list.to_vec()),
        &mut |_, _| true,
    )?;
    let deadline = h.checked + DAY;
    let mut monitor = Monitor::default();
    monitor.set_daily(&r.profile, Some(url.clone()))?;
    let mut m = Monitor::default();
    m.restore(&r.profile)?;
    assert!(!h.due(&m.automatic, &Settings::Direct, deadline - 1, 0));
    assert!(!h.due(&m.automatic, &Settings::Offline, deadline, 0));
    assert!(h.due(&m.automatic, &Settings::Direct, deadline, 0));
    assert!(!h.due(&m.automatic, &Settings::Direct, deadline, deadline + 60));
    assert!(!h.due(&Some(Origin::parse(URL)?), &Settings::Direct, deadline, 0));
    m.set_daily(&r.profile, None)?;
    let mut m = Monitor::default();
    m.restore(&r.profile)?;
    assert!(!h.due(&m.automatic, &Settings::Direct, deadline, 0));
    assert!(!cached(&r)?[0].releases[0].available());
    Ok(())
}

#[test]
fn only_complete_https_catalogue_urls_and_bounded_standalone_xml_are_accepted() -> io::Result<()> {
    for s in [
        "http://localhost/test.xml",
        "ftp://server/test.hfpkg",
        "https://user@example.com/db.hflist",
        "https://user:pw@example.com/db.xml",
        "https://example.com/db.xml?key=data",
        "https://example.com/db.xml#part",
        "https://example.com/db.exe",
        "https://example.com:0/db.xml",
        "file:///tmp/x.xml",
        "",
    ] {
        assert!(Origin::parse(s).is_err(), "{s}");
    }
    let xml = Origin::parse("https://example.invalid/010Repository.xml")?;
    let data = format!(
        "<template><id>1</id><filename>a.bt</filename><version>1</version><hash>{}</hash></template>",
        "a".repeat(40)
    );
    let entry = xml.entries(data.as_bytes())?.remove(0);
    assert!(!entry.releases[0].available());
    assert!(xml.entries(&vec![0; MAX_MANIFEST as usize + 1]).is_err());
    assert!(xml.entries(b"<notacatalogue/>").is_err());
    Ok(())
}
