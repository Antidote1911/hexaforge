use super::*;
use eframe::egui::{Key as KeyCode, Modifiers};
use std::time::{Duration, Instant};

fn setup(dir: &Path) -> io::Result<App> {
    let mut app = App::new(&Context::default());
    app.launchers.profile = dir.join("profile");
    app.launchers.enabled = true;
    fs::create_dir_all(&app.launchers.profile)?;
    Ok(app)
}

fn install(app: &mut App, dir: &Path, name: &str, text: &str, mut rule: Rule) -> io::Result<()> {
    let src = dir.join(name);
    fs::write(&src, text)?;
    let new = Install::prepare(src)?;
    rule.sha256 = new.entry.releases[0].digest.clone();
    new.apply(app.launchers.profile.clone())?;
    app.launchers
        .rules
        .update(&app.launchers.profile, name, Some(rule), &app.keys)
}

fn wait(app: &mut App) {
    let ctx = Context::default();
    let start = Instant::now();
    loop {
        app.poll_launchers(&ctx);
        if app.launchers.running.is_none() && app.launchers.queue.is_empty() {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(8));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn installation_categories_shortcuts_and_hidden_models_survive_reopening() -> io::Result<()> {
    let d = tempfile::tempdir()?;
    let mut app = setup(d.path())?;
    let rule = Rule {
        hidden: true,
        category: "Relevés".into(),
        shortcut: "Ctrl+Alt+F9".into(),
        ..Rule::default()
    };
    install(&mut app, d.path(), "capteur.bt", "ubyte niveau;", rule)?;
    assert!(
        Install::prepare(d.path().join("capteur.bt"))?
            .apply(app.launchers.profile.clone())
            .is_err()
    );
    let mut rules = Rules::load(&app.launchers.profile)?;
    let items = scan(app.launchers.profile.clone(), &mut |_, _| true)?;
    assert_eq!(items.len(), 1);
    let mut draft = items[0].preset(&rules);
    assert_eq!(draft.category, "Relevés");
    assert!(draft.hidden);
    assert!(
        rules
            .update(
                &app.launchers.profile,
                "autre.bt",
                Some(draft.clone()),
                &app.keys
            )
            .is_err()
    );
    draft.shortcut = "Ctrl+O".into();
    assert!(
        rules
            .update(&app.launchers.profile, "capteur.bt", Some(draft), &app.keys)
            .is_err()
    );
    app.refresh_launchers();
    let p = app.launchers.profile.join("models/capteur.bt");
    assert!(!app.library.visible(&p));
    let bin = d.path().join("n.bin");
    fs::write(&bin, [12])?;
    app.open(bin);
    let id = app.tabs[app.active].id;
    assert!(
        app.launchers
            .shortcut(KeyCode::F9, Modifiers::CTRL | Modifiers::ALT, id)
    );
    wait(&mut app);
    assert_eq!(
        app.tabs[app.active]
            .structure
            .report()
            .unwrap()
            .root
            .children[0]
            .integer,
        Some(12)
    );
    app.launchers
        .rules
        .update(&app.launchers.profile, "capteur.bt", None, &app.keys)?;
    app.refresh_launchers();
    assert!(app.library.visible(&p));
    assert!(p.is_file());
    Ok(())
}

#[test]
fn opening_matches_a_mask_once_and_refuses_changed_sources_or_revoked_rules() -> io::Result<()> {
    let d = tempfile::tempdir()?;
    let mut app = setup(d.path())?;
    let rule = Rule {
        opening: Opening::Run,
        masks: "*.abc, *.def".into(),
        ..Rule::default()
    };
    install(
        &mut app,
        d.path(),
        "cible.1sc",
        "Printf(\"lu %d\",ReadUByte(0)); return FileSize();",
        rule,
    )?;
    let open = |app: &mut App, name: &str| -> io::Result<()> {
        let path = d.path().join(name);
        fs::write(&path, [71, 0])?;
        app.open(path);
        Ok(())
    };
    open(&mut app, "a.txt")?;
    assert!(app.launchers.queue.is_empty());
    open(&mut app, "a.ABC")?;
    assert_eq!(app.launchers.queue.len(), 1);
    wait(&mut app);
    assert!(app.launchers.log[0].contains("lu 71"));
    assert!(!app.tabs[app.active].doc.dirty());
    open(&mut app, "b.def")?;
    fs::write(
        app.launchers.profile.join("scripts/cible.1sc"),
        "Printf(\"remplacé\");",
    )?;
    wait(&mut app);
    assert!(app.launchers.log[0].contains("Source modifiée"));
    open(&mut app, "c.abc")?;
    app.launchers.rules.0.clear();
    wait(&mut app);
    assert_eq!(app.launchers.log.len(), 2);
    Ok(())
}

#[test]
fn showing_a_source_never_runs_it_and_manual_mode_stops_opening_rules() -> io::Result<()> {
    let d = tempfile::tempdir()?;
    let mut app = setup(d.path())?;
    let rule = Rule {
        opening: Opening::Show,
        masks: "*.bin".into(),
        ..Rule::default()
    };
    install(&mut app, d.path(), "afficher.1sc", "WriteUByte(0,0);", rule)?;
    for (i, safe) in [true, false].into_iter().enumerate() {
        let path = d.path().join(format!("{i}.bin"));
        fs::write(&path, [7])?;
        app.models.manual_only = safe;
        app.open(path);
        wait(&mut app);
        assert_eq!(app.tabs[app.active].is_script(), !safe);
        assert!(app.tabs.iter().all(|t| !t.doc.dirty()));
    }
    Ok(())
}

#[test]
fn start_and_exit_are_isolated_and_the_exit_log_is_reloaded_without_reexecution() -> io::Result<()>
{
    let d = tempfile::tempdir()?;
    let mut app = setup(d.path())?;
    let m = &mut app.launchers;
    let profile = m.profile.clone();
    let rule = Rule {
        startup: true,
        shutdown: true,
        ..Rule::default()
    };
    install(
        &mut app,
        d.path(),
        "session.1sc",
        "Assert(FileSize()==0 && GetReadOnly()); Printf(\"session vide\");",
        rule,
    )?;
    app.launchers.startup();
    wait(&mut app);
    assert!(app.launchers.log[0].contains("session vide"));
    let ctx = Context::default();
    let now = Instant::now();
    while !app.launchers.finish(&ctx) {
        assert!(now.elapsed() < Duration::from_secs(6));
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.launchers.finish(&ctx));
    let mut reopened = Manager {
        profile,
        ..Default::default()
    };
    reopened.restore_log();
    assert_eq!(reopened.log.len(), 1);
    assert!(reopened.log[0].contains("session vide"));
    assert!(reopened.queue.is_empty());
    Ok(())
}

#[test]
fn only_scripts_can_run_at_session_boundaries_and_active_masks_cannot_be_empty() {
    let good = Rule {
        sha256: "f".repeat(64),
        ..Rule::default()
    };
    for (name, rule) in [
        (
            "x.bt",
            Rule {
                startup: true,
                ..good.clone()
            },
        ),
        (
            "x.hexpat",
            Rule {
                shutdown: true,
                ..good.clone()
            },
        ),
        (
            "a.1sc",
            Rule {
                opening: Opening::Run,
                ..good.clone()
            },
        ),
        ("../b.1sc", good.clone()),
        (
            "a.1sc",
            Rule {
                shortcut: "Alt+BadKey".into(),
                ..good
            },
        ),
    ] {
        assert!(Rules([(name.into(), rule)].into()).validate().is_err());
    }
}
