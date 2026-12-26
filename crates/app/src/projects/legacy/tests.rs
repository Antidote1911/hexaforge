use super::*;
use crate::{App, projects::storage};
use eframe::egui::Context;

const FILE: &str =
    r#"{"type":"hex.builtin.provider.file","settings":{"path":"station.bin","baseAddress":4096}}"#;
const INDEX: &str = r#"{"providers":[7]}"#;

fn pack(dir: &Path, entries: &[(&str, &str)]) -> io::Result<PathBuf> {
    let path = dir.join("station.HEXpRoJ");
    let mut tar = tar::Builder::new(fs::File::create(&path)?);
    for &(name, text) in entries {
        let mut h = tar::Header::new_ustar();
        h.set_mode(0o644);
        h.set_size(text.len() as u64);
        h.set_cksum();
        tar.append_data(&mut h, name, text.as_bytes())?;
    }
    tar.finish()?;
    Ok(path)
}

fn example(dir: &Path) -> io::Result<PathBuf> {
    fs::write(dir.join("station.bin"), b"abcd")?;
    pack(
        dir,
        &[
            ("IMHEX_METADATA", "HEX\n1.37"),
            ("providers/providers.json", INDEX),
            ("providers/7.json", FILE),
            (
                "7/patches.json",
                r#"{"patches":{"4095":42,"4096":65,"4098":67,"4099":300,"4100":90,"bad":17}}"#,
            ),
            ("7/pattern_source_code.hexpat", "u8 first @ 0x1000;"),
            ("7/bookmarks.json", "{}"),
            ("7/other.json", "ignored"),
        ],
    )
}

#[test]
fn copies_only_selected_files_and_reopens_a_relocated_project() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let file = example(root.path())?;
    let before = fs::read(&file)?;
    let dest = tempfile::tempdir()?;
    let mut plan = Plan::read(&file, &mut |_, _| true)?;
    assert!(!plan.sources[0].selected);
    assert_eq!(plan.sources[0].assets.len(), 3);
    plan.sources[0].selected = true;
    let result = plan.write(dest.path(), &mut |_, _| true)?;
    assert_eq!(result.copied, 1);
    assert!(result.lines[0].0 && result.lines[0].1.contains("Non repris · 4"));
    assert_eq!(fs::read(root.path().join("station.bin"))?, b"abcd");
    assert_eq!(fs::read(&file)?, before);
    let json = fs::read_to_string(&result.project)?;
    assert!(!json.contains(root.path().to_str().unwrap()));
    assert!(!json.contains(dest.path().to_str().unwrap()));
    let moved = root.path().join("portable");
    fs::rename(dest.path(), &moved)?;
    let project = moved.join("hexaforge.hfproj");
    let (manifest, _) = storage::read(&project)?;
    assert_eq!(manifest.members.len(), 5);
    assert!(
        manifest
            .members
            .iter()
            .all(|m| m.path.starts_with(&moved) && m.path.is_file())
    );
    assert_eq!(fs::read(&manifest.members[0].path)?, b"AbCd");
    let mut app = App::new(&Context::default());
    app.open(project);
    let loaded = app.projects.loading.take().unwrap().join()?;
    app.restore_project(loaded)?;
    assert_eq!(app.tabs[app.active].base.0, 4096);
    assert!(app.models.link().is_none());
    Ok(())
}

#[test]
fn reports_missing_unsupported_and_unselected_sources_without_losing_assets() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let path = pack(
        root.path(),
        &[
            ("IMHEX_METADATA", "HEX"),
            ("providers/providers.json", r#"{"providers":[7,8,9,10]}"#),
            ("providers/7.json", FILE),
            (
                "providers/8.json",
                r#"{"type":"hex.builtin.provider.view","settings":{"id":7}}"#,
            ),
            ("providers/9.json", FILE),
            ("7/patches.json", r#"{"patches":{"4096":2}}"#),
            ("8/custom_encoding.tbl", "01=a"),
        ],
    )?;
    let mut plan = Plan::read(&path, &mut |_, _| true)?;
    plan.sources[0].selected = true;
    let dest = tempfile::tempdir()?;
    let result = plan.write(dest.path(), &mut |_, _| true)?;
    assert_eq!(result.copied, 0);
    assert!(result.lines.iter().all(|(warning, _)| *warning));
    let (data, _) = storage::read(&result.project)?;
    assert_eq!(data.members.len(), 3);
    let log = fs::read_to_string(&data.members.last().unwrap().path)?;
    for s in [
        "inaccessible",
        "Correctifs non appliqués",
        "non pris en charge",
        "Copie non demandée",
        "Descripteur absent",
    ] {
        assert!(log.contains(s), "{s}");
    }
    assert_eq!(fs::read_to_string(&data.members[1].path)?, "01=a");
    Ok(())
}

#[test]
fn rejects_bad_signatures_duplicate_sources_and_ambiguous_archives() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let magic = ("IMHEX_METADATA", "HEX");
    let index = ("providers/providers.json", INDEX);
    for entries in [
        vec![index],
        vec![magic, magic, index],
        vec![
            magic,
            ("providers/providers.json", r#"{"providers":[7,7]}"#),
        ],
        vec![magic, ("providers/providers.json", r#"{"providers":[]}"#)],
        vec![
            magic,
            index,
            ("providers/7.json", FILE),
            ("providers/7.json", FILE),
        ],
    ] {
        let path = pack(dir.path(), &entries)?;
        assert!(Plan::read(&path, &mut |_, _| true).is_err());
    }
    let path = example(dir.path())?;
    fs::OpenOptions::new()
        .write(true)
        .open(&path)?
        .set_len(1630)?;
    assert!(Plan::read(&path, &mut |_, _| true).is_err());
    Ok(())
}

#[test]
fn cancel_or_destination_conflict_leaves_no_partial_migration() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let path = example(root.path())?;
    let mut plan = Plan::read(&path, &mut |_, _| true)?;
    plan.sources[0].selected = true;
    let dest = tempfile::tempdir()?;
    assert!(plan.write(dest.path(), &mut |n, total| n < total).is_err());
    assert!(fs::read_dir(dest.path())?.next().is_none());
    let conflict = dest.path().join("hexaforge.hfproj");
    fs::write(&conflict, b"existing")?;
    assert!(plan.write(dest.path(), &mut |_, _| true).is_err());
    assert_eq!(fs::read(&conflict)?, b"existing");
    assert_eq!(fs::read_dir(dest.path())?.count(), 1);
    Ok(())
}

#[test]
fn invalid_patch_json_is_reported_and_kept_with_the_relocated_copy() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let path = example(root.path())?;
    let mut plan = Plan::read(&path, &mut |_, _| true)?;
    let updated = root.path().join("recent.bin");
    fs::write(&updated, b"efgh")?;
    let src = &mut plan.sources[0];
    src.selected = true;
    src.path = Some(updated);
    src.assets
        .insert("patches.json", Arc::from(b"invalid".as_slice()));
    let dest = tempfile::tempdir()?;
    let result = plan.write(dest.path(), &mut |_, _| true)?;
    let (data, _) = storage::read(&result.project)?;
    assert!(result.lines[0].0 && result.lines[0].1.contains("liste invalide"));
    assert_eq!(fs::read(&data.members[0].path)?, b"efgh");
    assert_eq!(
        fs::read(
            &data
                .members
                .iter()
                .find(|m| m.path.ends_with("patches.json"))
                .unwrap()
                .path
        )?,
        b"invalid"
    );
    Ok(())
}

#[test]
fn regular_open_requests_confirmation_instead_of_replacing_the_session() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let path = example(root.path())?;
    let mut app = App::new(&Context::default());
    app.open(root.path().join("station.bin"));
    let id = app.tabs[app.active].id;
    app.open(path);
    assert!(app.projects.migration.is_some() && app.projects.busy());
    assert!(app.projects.loading.is_none());
    assert_eq!(id, app.tabs[app.active].id);
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_are_never_copied_as_sources() -> io::Result<()> {
    let root = tempfile::tempdir()?;
    let link = root.path().join("station.bin");
    std::os::unix::fs::symlink("missing.bin", &link)?;
    let src = Source {
        selected: true,
        path: Some(link),
        ..Default::default()
    };
    assert!(matches!(src.open(), Err(reason) if reason.contains("Lien")));
    Ok(())
}

#[test]
fn patch_addresses_are_unambiguous_and_bounded_even_at_the_end_of_u64() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("data.bin");
    fs::write(&file, b"abc")?;
    for bytes in [
        br#"{"patches":{"0":65,"0":66}}"#.as_slice(),
        &vec![b' '; (2 << 20) + 1],
    ] {
        let (_, warning) = patches::apply(bytes, 0, &file, &mut |_, _| true)?;
        assert!(warning);
        assert_eq!(fs::read(&file)?, b"abc");
    }
    let (_, warning) = patches::apply(
        br#"{"patches":{"18446744073709551615":66,"0":88}}"#,
        u64::MAX - 1,
        &file,
        &mut |_, _| true,
    )?;
    assert!(warning);
    assert_eq!(fs::read(&file)?, b"aBc");
    Ok(())
}
