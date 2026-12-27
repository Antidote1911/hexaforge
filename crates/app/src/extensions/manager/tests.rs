use super::*;
use std::fs;

#[test]
fn profile_activation_is_explicit_and_safe_mode_ignores_saved_options() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("extensions.json");
    let default = Settings::read(&path, false)?;
    assert!(!default.dotnet && !default.pairs);
    assert_eq!(default.registry()?.entries().count(), 7);
    let opt = Settings {
        atelier: false,
        pairs: true,
        dotnet: true,
    };
    config::save(&path, &opt)?;
    let saved = Settings::read(&path, false)?;
    assert_eq!(saved, opt);
    assert_eq!(saved.registry()?.entries().count(), 0);
    assert_eq!(Settings::read(&path, true)?, default);
    fs::write(&path, br#"{"dotnet":true,"file":"other.dll"}"#)?;
    assert!(Settings::read(&path, false).is_err());
    assert_eq!(Settings::read(&path, true)?, default);
    Ok(())
}

#[test]
fn the_experiment_adds_a_working_entry_and_disabling_it_resets_the_selection() -> io::Result<()> {
    let settings = Settings {
        pairs: true,
        ..Default::default()
    };
    let mut panel = Panel::default();
    panel.install(settings, settings.registry()?);
    assert_eq!(panel.registry.entries().count(), 8);
    panel.selected = 7;
    let entry = panel.entry();
    assert_eq!(entry.id, "atelier.paires");
    let input = Input {
        bytes: b"AAAAABABA",
        offset: 0,
        big_endian: false,
        argument: "",
        progress: &mut |_, _| true,
    };
    let Output::Table(result) = entry.run(input, Direction::Encode)? else {
        panic!()
    };
    assert_eq!(result.rows[0], ["41 41", "4", "50.00"]);
    assert_eq!(result.rows[1][0], "41 42");
    assert_eq!(result.rows[2][0], "42 41");
    panel.install(Settings::default(), Settings::default().registry()?);
    assert_eq!(panel.selected, 0);
    assert!(panel.registry.get("atelier.paires").is_none());
    Ok(())
}

#[test]
fn selecting_a_document_or_a_library_without_runtime_config_cannot_launch_anything()
-> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("demo.dll");
    fs::write(&file, b"not a program")?;
    assert!(dotnet::Review::inspect(&file, false).is_err());
    let mut loader = dotnet::Loader::default();
    loader.launch();
    assert!(loader.task.is_none());
    assert!(loader.send().is_err());
    Ok(())
}
