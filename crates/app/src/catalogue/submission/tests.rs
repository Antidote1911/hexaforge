use super::*;
use zip::ZipArchive;

const EXAMPLE: &[u8] = include_bytes!("../../../../../examples/catalogue/thermo.bt");

fn draft(dir: &Path) -> io::Result<Draft> {
    let path = dir.join("thermo.bt");
    fs::write(&path, EXAMPLE)?;
    let mut draft = Draft::read(&path)?;
    draft.info.changes = "1.0 · Lecture initiale.\nValidation de la version.".into();
    draft.permissions = " Lire la cible \n\n Lire un modèle ".into();
    Ok(draft)
}

#[test]
fn export_is_a_frozen_attachment_with_no_siblings_or_profile_data() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let draft = draft(dir.path())?;
    fs::write(dir.path().join("autre.bt"), b"ignorer")?;
    fs::write(dir.path().join("thermo.bt"), b"version non relue")?;
    let package = draft.package()?;
    let path = dir.path().join("lecture.hfpkg");
    assert!(!package.manifest.contains(dir.path().to_str().unwrap()));
    assert!(!path.exists());
    assert!(Package::export(&package.bytes, path.clone(), false).is_err());
    assert!(Package::export(&package.bytes, path.with_extension("bt"), true).is_err());
    assert!(!path.exists());
    Package::export(&package.bytes, path.clone(), true)?;
    assert!(Package::export(b"remplacement", path.clone(), true).is_err());
    let mut zip = ZipArchive::new(fs::File::open(&path)?)?;
    assert_eq!(zip.len(), 2);
    assert_eq!(
        read_limited(zip.by_name("catalogue.json")?, MAX_MANIFEST)?,
        package.manifest.as_bytes()
    );
    assert_eq!(
        read_limited(zip.by_name("files/models/thermo.bt")?, 4096)?,
        EXAMPLE
    );
    let list = Source::File(path).load()?;
    let release = &list[0].releases[0];
    let i = &release.info;
    assert_eq!(release.read(Kind::Model)?, EXAMPLE);
    assert_eq!(i.authors, "HexaForge");
    assert_eq!(i.version, "1.0");
    assert_eq!(i.category, "Mesures");
    assert!(i.description.contains("température"));
    assert_eq!(i.changes, draft.info.changes);
    assert_eq!(i.permissions, ["Lire la cible", "Lire un modèle"]);
    let sample =
        Snapshot::bytes(include_bytes!("../../../../../examples/catalogue/thermo.hfm").to_vec());
    let matches = |s: &str, data: &Snapshot| {
        crate::identify::catalogue_reason(&i.masks, &i.signature, s, data, 0).is_some()
    };
    assert!(matches("sonde.hfm", &sample));
    assert!(!matches("sonde.txt", &sample));
    assert!(!matches("sonde.hfm", &Snapshot::bytes(vec![0; 5])));
    Ok(())
}

#[test]
fn every_required_field_and_every_recognition_alternative_is_checked() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let d = draft(dir.path())?;
    for index in 0..6 {
        let mut bad = d.clone();
        let i = &mut bad.info;
        [
            &mut i.authors,
            &mut i.version,
            &mut i.date,
            &mut i.description,
            &mut i.category,
            &mut i.changes,
        ][index]
            .clear();
        assert!(bad.package().is_err());
    }
    for (m, s) in [
        ("../*.hfm", ""),
        ("*.hfm,", ""),
        ("", "AA BB,XX"),
        ("", "4"),
        ("", "AA\nBB"),
        ("", "AA [+8090] 01"),
    ] {
        assert!(!crate::identify::valid_catalogue_criteria(m, s), "{m} {s}");
    }
    assert!(crate::identify::valid_catalogue_criteria(
        "*.hfm;*.dat",
        "48 [+2] 01, 48 46 ??"
    ));
    assert!(crate::identify::valid_catalogue_criteria("", ""));
    let mut bad = d.clone();
    bad.info.date = "2026-02-29".into();
    assert!(bad.validate().is_err());
    let mut bad = d.clone();
    bad.key.filename = "../escape.bt".into();
    assert!(bad.validate().is_err());
    let mut bad = d;
    bad.permissions = "a\n".repeat(33);
    assert!(bad.validate().is_err());
    Ok(())
}

#[test]
fn types_are_explicit_and_never_derived_from_unrelated_file_contents() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("mesures.hexpat");
    fs::write(
        &file,
        "#pragma author \"Lou\"\n#pragma filename *.hfm\n#pragma description Un capteur\nu8 x @ 0;",
    )?;
    let d = Draft::read(&file)?;
    assert_eq!(d.info.authors, "Lou");
    assert_eq!(d.info.description, "Un capteur");
    assert_eq!(d.info.masks, "*.hfm");
    let file = file.with_extension("json");
    fs::write(&file, "{}")?;
    let mut d = Draft::read(&file)?;
    d.info = draft(dir.path())?.info;
    d.key.kind = Kind::Theme;
    assert_eq!(
        source::checked_package(&d.package()?.bytes)?[0].key.kind,
        Kind::Theme
    );
    d.key.kind = Kind::Script;
    assert!(d.package().is_err());
    fs::write(&file, [])?;
    assert!(Draft::read(&file).is_err());
    let unknown = file.with_extension("txt");
    fs::write(&unknown, EXAMPLE)?;
    assert!(Draft::read(&unknown).is_err());
    #[cfg(unix)]
    {
        let link = file.with_extension("bt");
        std::os::unix::fs::symlink(&unknown, &link)?;
        assert!(Draft::read(&link).is_err());
    }
    Ok(())
}
