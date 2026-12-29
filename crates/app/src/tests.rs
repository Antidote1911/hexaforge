use super::*;
use hexaforge_core::Access;
use std::fs;

fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn render(app: &mut App, ctx: &Context, events: Vec<Event>) {
    let input = RawInput {
        events,
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1250., 720.))),
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
}

#[test]
fn grid_keeps_focus_across_tab_and_handles_eof() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    render(&mut app, &ctx, vec![]);
    render(&mut app, &ctx, vec![Event::Text("ae".into())]);
    render(&mut app, &ctx, vec![key(Key::Tab)]);
    render(&mut app, &ctx, vec![Event::Text("abc".into())]);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..4).unwrap(), b"\xAEabc");
    render(&mut app, &ctx, vec![key(Key::Backspace), key(Key::Home)]);
    assert_eq!(app.tabs[0].cursor.pos, 0);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..3).unwrap(), b"\xAEab");
    app.close();
    assert!(matches!(app.prompt.unwrap().dialog, Dialog::Close));
}

#[test]
fn cut_paste_and_history_are_local_to_a_tab() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.event(Event::Paste("FE ED 0F".into()), &ctx).unwrap();
    app.tabs[0].cursor.select(0..2);
    assert_eq!(app.tabs[0].payload().unwrap().text, "FE ED");
    app.event(Event::Cut, &ctx).unwrap();
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..1).unwrap(), [15]);
    app.event(Event::Paste("abcd".into()), &ctx).unwrap();
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..2).unwrap(), [171, 205]);
    app.new_tab();
    app.action(Action::Undo, &ctx).unwrap();
    assert!(app.tabs[1].doc.is_empty());
    app.active = 0;
    app.action(Action::Undo, &ctx).unwrap();
    assert_eq!(app.tabs[0].doc.len(), 1);
    app.action(Action::Undo, &ctx).unwrap();
    assert_eq!(
        app.tabs[0].doc.snapshot().slice(0..3).unwrap(),
        [254, 237, 15]
    );
}

#[test]
fn search_selection_and_discard_obsolete_matches() {
    let mut tab = Tab {
        doc: Document::from_bytes(b"ababab".to_vec(), Access::Resizable),
        ..Tab::default()
    };
    tab.cursor.select(1..6);
    tab.search.query = "ab".into();
    tab.search.settings.mode = query::Mode::Text;
    tab.search.within = true;
    tab.start_search().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while tab.search.job.is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
        tab.poll().unwrap();
    }
    assert_eq!(tab.search.hits.len(), 2);
    assert_eq!(tab.search.hits.get(1), Some(4));
    assert_eq!(tab.cursor.selection(6), Some(2..4));
    tab.search.navigate(&mut tab.cursor, true);
    assert_eq!(tab.cursor.selection(6), Some(4..6));
    tab.cursor.delete(&mut tab.doc, false).unwrap();
    tab.invalidate();
    assert!(tab.search.hits.is_empty());
    assert!(!tab.search.highlight(2));
}

#[test]
fn reload_requires_confirmation_and_cancel_preserves_history() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("input.bin");
    fs::write(&file, b"old").unwrap();
    app.open(file.clone());
    app.event(Event::Text("00".into()), &ctx).unwrap();
    fs::write(&file, b"new contents").unwrap();
    app.last_check -= Duration::from_secs(2);
    app.poll(&ctx);
    assert!(app.tabs[0].external);
    app.action(Action::Reload, &ctx).unwrap();
    assert!(matches!(
        app.prompt.as_ref().unwrap().dialog,
        Dialog::Reload
    ));
    assert!(app.tabs[0].doc.dirty());
    render(&mut app, &ctx, vec![]);
    render(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(app.prompt.is_none());
    assert!(app.tabs[0].doc.dirty());
}

#[test]
fn search_cursor_and_results_follow_each_other_across_pages() {
    use tab::Search;
    let mut t = Tab {
        doc: Document::from_bytes(vec![0; 250_000], Access::Resizable),
        ..Tab::default()
    };
    t.search.width = 2;
    t.search.hits = hexaforge_search::scan(t.doc.snapshot(), 0..t.doc.len(), &[0, 0], |_, _| true)
        .unwrap()
        .into();
    t.cursor.go(146_324, false, t.doc.len());
    t.search.sync(&t.cursor);
    assert_eq!(t.search.index, Some(146_324));
    assert_eq!(t.search.page, 146_324 / Search::ROWS_PER_PAGE);
    t.search.jump(&mut t.cursor, Search::ROWS_PER_PAGE);
    assert_eq!(t.cursor.selection(t.doc.len()), Some(1024..1026));
    t.search.navigate(&mut t.cursor, true);
    assert_eq!(t.search.page, 0);
    t.search.jump(&mut t.cursor, 0);
    t.search.navigate(&mut t.cursor, true);
    assert_eq!(t.search.index, Some(249_998));
    t.search.navigate(&mut t.cursor, false);
    assert_eq!(t.cursor.pos, 0);
}

#[test]
fn drop_paths_open_distinct_tabs_without_loading_entire_files() {
    #[derive(Debug)]
    struct DropPath(PathBuf);
    impl DroppedFile for DropPath {
        fn path(&self) -> &std::path::Path {
            &self.0
        }
        fn bytes(&self) -> Result<Vec<u8>, String> {
            panic!("must use the path for lazy reading")
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("fichier A.bin");
    let b = dir.path().join("fichier B.bin");
    fs::write(&a, b"first").unwrap();
    fs::write(&b, b"second").unwrap();
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let mut input = RawInput::default();
    for file in [&a, &b, &a] {
        input
            .dropped_files
            .push(std::sync::Arc::new(DropPath(file.clone())));
    }
    ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.active, 0);
    assert_eq!(app.tabs[1].doc.snapshot().slice(0..6).unwrap(), b"second");
}

#[test]
fn binary_clipboard_preserves_bytes_invalid_in_text() {
    let mut tab = Tab {
        doc: Document::from_bytes(vec![0, 255, 13, 10, 1], Access::Resizable),
        ..Tab::default()
    };
    tab.cursor.ascii = true;
    tab.cursor.select(0..5);
    let payload = tab.payload().unwrap();
    assert_eq!(payload.bytes, [0, 255, 13, 10, 1]);
    assert_eq!(payload.text, "00 FF 0D 0A 01");
    assert_eq!(parse_bytes(&payload.text).unwrap(), payload.bytes);
}

#[test]
fn inspector_does_not_decode_across_a_gap() {
    let image = records::parse(
        ":020010000102EB\n:0100130003E9\n:00000001FF\n".as_bytes(),
        44,
        |_, _| true,
    )
    .unwrap();
    let mut app = App::new(&Context::default());
    app.add_tab(Tab::from_image("test.hex".into(), image));
    let t = &app.tabs[0];
    let data = t.doc.snapshot().preview(t.cursor.pos, 24).unwrap();
    use hexaforge_editor::inspector::Kind;
    assert_eq!(Kind::Uint(2).decode(&data, false).as_deref(), Some("513"));
    assert!(Kind::Uint(4).decode(&data, false).is_none());
    assert!(t.doc.snapshot().preview(18, 24).unwrap().is_empty());
    assert!(app.save(false).is_err());
    assert!(app.save(true).is_err());
}

#[test]
fn model_search_and_grid_use_the_same_undoable_revision() {
    let mut bytes = vec![0; 58];
    bytes[..2].copy_from_slice(b"BM");
    bytes[2] = 58;
    bytes[10] = 54;
    bytes[14] = 40;
    bytes[18] = 1;
    bytes[22] = 1;
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let t = &mut app.tabs[0];
    t.doc = Document::from_bytes(bytes, Access::Resizable);
    t.search.width = 2;
    t.search.hits = hexaforge_search::scan(t.doc.snapshot(), 0..58, b"BM", |_, _| true)
        .unwrap()
        .into();
    t.cursor.go(18, false, 58);
    app.action(Action::Structure, &ctx).unwrap();
    render(&mut app, &ctx, vec![]);
    let width = |t: &Tab| {
        t.structure
            .report()
            .unwrap()
            .root
            .at(18)
            .unwrap()
            .value
            .clone()
    };
    assert_eq!(width(&app.tabs[0]), "1");
    render(&mut app, &ctx, vec![Event::Text("02".into())]);
    assert!(app.tabs[0].search.hits.is_empty());
    assert_eq!(width(&app.tabs[0]), "2");
    app.action(Action::Undo, &ctx).unwrap();
    render(&mut app, &ctx, vec![]);
    assert_eq!(width(&app.tabs[0]), "1");
}

pub(super) fn wait_for_writes(app: &mut App, ctx: &Context) {
    let end = Instant::now() + Duration::from_secs(5);
    while app.batch.is_some() || app.tabs.iter().any(|t| t.save.is_some()) {
        assert!(Instant::now() < end, "{:?}", app.message);
        std::thread::sleep(Duration::from_millis(2));
        app.poll(ctx);
    }
}
#[test]
fn export_selection_and_copy_leave_the_checkpoint_untouched() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    let path = dir.path().join("original.bin");
    fs::write(&path, b"012345")?;
    app.open(path.clone());
    app.tabs[0]
        .doc
        .replace(2..3, b"abc".to_vec(), "Insertion")?;
    assert!(app.export_to(path.clone(), 0..1).is_err());
    let out = dir.path().join("selection.bin");
    assert!(app.export_to(out.clone(), 0..9).is_err());
    app.export_to(out.clone(), 1..6)?;
    wait_for_writes(&mut app, &ctx);
    assert_eq!(fs::read(&out)?, b"1abc3");
    app.export_to(out.clone(), 0..8)?;
    wait_for_writes(&mut app, &ctx);
    assert_eq!(fs::read(&out)?, b"01abc345");
    assert!(app.tabs[0].doc.dirty());
    assert_eq!(app.tabs[0].doc.path(), Some(path.as_path()));
    assert_eq!(fs::read(&path)?, b"012345");
    Ok(())
}
#[test]
fn multi_file_save_close_and_cancel() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    for i in 0..4 {
        let path = dir.path().join(format!("{i}.bin"));
        fs::write(&path, [0])?;
        app.open(path);
        app.tabs[i].doc.replace(0..1, vec![i as u8 + 1], "Saisie")?;
    }
    app.active = 1;
    app.begin_batch(Action::SaveAll)?;
    wait_for_writes(&mut app, &ctx);
    assert_eq!(app.active, 1);
    for (i, t) in app.tabs.iter().enumerate() {
        assert!(!t.doc.dirty());
        assert_eq!(fs::read(t.doc.path().unwrap())?, [i as u8 + 1]);
    }
    app.tabs[2].doc.undo();
    app.begin_batch(Action::CloseOthers)?;
    assert_eq!(app.tabs.len(), 3);
    assert_eq!(app.active, 2);
    assert!(matches!(app.prompt.as_ref().unwrap().dialog, Dialog::Close));
    render(&mut app, &ctx, vec![]);
    render(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(app.batch.is_none() && app.prompt.is_none());
    assert!(app.tabs[2].doc.dirty());
    app.tabs[2].doc.redo();
    app.active = 1;
    app.begin_batch(Action::CloseOthers)?;
    assert_eq!(app.tabs.len(), 1);
    assert_eq!(app.tabs[0].title(), "1.bin");
    app.begin_batch(Action::CloseAll)?;
    assert!(app.tabs[0].source_path().is_none());
    Ok(())
}
#[test]
fn save_all_halts_on_an_external_conflict() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    for i in 0..2 {
        let path = dir.path().join(format!("{i}.bin"));
        fs::write(&path, [0])?;
        app.open(path);
        app.tabs[i].doc.replace(0..1, vec![2], "Saisie")?;
    }
    fs::write(dir.path().join("0.bin"), b"external")?;
    assert!(app.begin_batch(Action::SaveAll).is_err());
    assert!(app.batch.is_none());
    assert_eq!(fs::read(dir.path().join("0.bin"))?, b"external");
    assert_eq!(fs::read(dir.path().join("1.bin"))?, [0]);
    assert!(app.tabs.iter().all(|t| t.doc.dirty()));
    Ok(())
}

#[test]
fn replacing_a_masked_match_selects_the_new_value_and_undo_restores_the_original() -> io::Result<()>
{
    let mut tab = Tab {
        doc: Document::from_bytes(vec![0x55, 0xFA, 0x0F, 0x99, 0xFA, 0x0F], Access::Resizable),
        ..Default::default()
    };
    tab.search.query = "F? ?F".into();
    tab.start_search()?;
    let end = Instant::now() + Duration::from_secs(3);
    while tab.search.job.is_some() {
        assert!(Instant::now() < end);
        tab.poll()?;
        std::thread::sleep(Duration::from_millis(1));
    }
    tab.search.navigate(&mut tab.cursor, false);
    tab.search.replacement = "AA BB CC".into();
    tab.replace_match()?;
    assert_eq!(
        tab.doc.snapshot().slice(0..7)?,
        [0x55, 0xFA, 0x0F, 0x99, 0xAA, 0xBB, 0xCC]
    );
    assert_eq!(tab.cursor.selection(7), Some(4..7));
    assert!(tab.search.hits.is_empty());
    assert!(tab.replace_match().is_err());
    tab.history(false);
    assert!(!tab.doc.dirty());
    Ok(())
}

#[test]
fn switching_grid_formats_updates_typing_copy_paste_and_hidden_side() -> io::Result<()> {
    use grid::Format;
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.layout.left = Format::Decimal;
    app.layout.right = Format::Binary;
    render(&mut app, &ctx, vec![Event::Text("25".into())]);
    assert!(app.tabs[0].doc.is_empty());
    render(&mut app, &ctx, vec![Event::Text("5".into()), key(Key::Tab)]);
    render(&mut app, &ctx, vec![Event::Text("00000100".into())]);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..2)?, [255, 4]);
    app.tabs[0].cursor.select(0..2);
    assert_eq!(app.tabs[0].payload()?.text, "11111111 00000100");
    app.layout.two = false;
    render(
        &mut app,
        &ctx,
        vec![key(Key::Tab), Event::Paste("128 004".into())],
    );
    assert!(!app.tabs[0].grid.right);
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..2)?, [128, 4]);
    app.layout.left = Format::Octal;
    render(&mut app, &ctx, vec![Event::Text("377".into())]);
    assert_eq!(app.tabs[0].doc.snapshot().slice(2..3)?, [255]);
    app.layout.left = Format::Chars;
    render(&mut app, &ctx, vec![Event::Text("AB".into())]);
    assert_eq!(app.tabs[0].doc.snapshot().slice(3..5)?, b"AB");
    Ok(())
}

#[test]
fn direction_wrap_count_only_and_locked_scope() -> io::Result<()> {
    fn wait(t: &mut Tab) -> io::Result<()> {
        t.start_search()?;
        let deadline = Instant::now() + Duration::from_secs(3);
        while t.search.job.is_some() {
            assert!(Instant::now() < deadline);
            t.poll()?;
        }
        Ok(())
    }
    let mut t = Tab {
        doc: Document::from_bytes(b"X X X Y X".to_vec(), Access::Resizable),
        ..Default::default()
    };
    t.search.query = "X".into();
    t.search.settings.mode = query::Mode::Text;
    t.search.options.upwards = true;
    t.search.options.wrap = false;
    t.search.within = true;
    t.cursor.select(1..7);
    wait(&mut t)?;
    assert_eq!(t.cursor.pos, 4);
    t.search.navigate(&mut t.cursor, false);
    assert_eq!(t.cursor.pos, 4);
    assert!(t.search.notice.is_some());
    t.search.navigate(&mut t.cursor, true);
    assert_eq!(t.cursor.pos, 2);
    t.search.navigate(&mut t.cursor, true);
    assert_eq!(t.cursor.pos, 2);
    t.search.options.wrap = true;
    t.search.navigate(&mut t.cursor, true);
    assert_eq!(t.cursor.pos, 4);
    t.search.options.from_cursor = true;
    t.cursor.go(3, false, t.doc.len());
    wait(&mut t)?;
    assert_eq!(t.cursor.pos, 2);
    assert_eq!(t.search.scope, Some(1..7));
    t.search.options.count = true;
    t.search.query = "Y".into();
    wait(&mut t)?;
    assert_eq!(t.cursor.pos, 2);
    assert_eq!(t.search.hits.total(), 1);
    assert!(t.search.hits.is_empty());
    Ok(())
}

#[test]
fn welcome_reuses_only_an_untouched_placeholder_and_keeps_real_tabs() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.home.show();
    render(&mut app, &ctx, vec![]);
    app.run(Action::New, &ctx);
    assert!(!app.home.visible());
    assert_eq!(app.tabs.len(), 1);
    render(&mut app, &ctx, vec![Event::Text("AF".into())]);
    app.run(Action::HomeScreen, &ctx);
    render(&mut app, &ctx, vec![Event::Text("35".into())]);
    assert!(app.home.visible());
    assert_eq!(app.tabs[0].doc.len(), 1);
    app.run(Action::New, &ctx);
    assert_eq!(app.tabs.len(), 2);
    app.run(Action::HomeScreen, &ctx);
    render(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(!app.home.visible());
    assert_eq!(app.tabs[0].doc.snapshot().slice(0..1).unwrap(), [0xaf]);
}

#[test]
fn function_help_is_contextual_and_never_types_the_filter_in_the_source() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.model_command(models::Command::New(
        hexaforge_models::language::Language::Template,
    ))
    .unwrap();
    app.tabs[1].cursor.pos = 5;
    let before = app.tabs[1].doc.revision();
    render(&mut app, &ctx, vec![]);
    render(&mut app, &ctx, vec![key(Key::F1)]);
    assert!(app.models.browsing_functions());
    render(&mut app, &ctx, vec![]);
    let rect = ctx
        .memory(|m| m.area_rect(Id::unique("function-reference")))
        .unwrap();
    assert!(ctx.content_rect().contains_rect(rect), "{rect:?}");
    assert!(rect.height() > 300.);

    render(&mut app, &ctx, vec![Event::Text("FileSave".into())]);
    assert_eq!(before, app.tabs[1].doc.revision());
    render(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(!app.models.browsing_functions());
    app.tabs[1].cursor.pos = 22;
    render(&mut app, &ctx, vec![key(Key::F1)]);
    assert!(app.home.editing());
}

#[test]
fn help_is_modal_and_each_section_renders_without_an_open_file() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.home.show();
    render(&mut app, &ctx, vec![]);
    render(&mut app, &ctx, vec![key(Key::F1)]);
    assert!(app.home.editing());
    for page in [
        home::Page::Manual,
        home::Page::Tutorials,
        home::Page::Models,
        home::Page::Releases,
        home::Page::Updates,
        home::Page::Support,
        home::Page::About,
        home::Page::Options,
    ] {
        app.home.open(page);
        render(&mut app, &ctx, vec![Event::Text("BB".into())]);
        assert!(app.home.editing());
        assert!(app.placeholder());
    }
    render(&mut app, &ctx, vec![key(Key::Escape)]);
    assert!(!app.home.editing());
    assert!(app.home.visible());
}

#[test]
fn approximate_results_are_browsed_by_score_or_by_address() {
    let ctx = Context::default();
    let mut app = App::new(&ctx);
    app.tabs[0].doc = Document::from_bytes(b"ABXD..ABCD..AXCD".to_vec(), Access::Resizable);
    app.search = true;
    let search = |app: &mut App| {
        app.tabs[0].start_search().unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.tabs[0].search.job.is_some() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
            app.tabs[0].poll().unwrap();
        }
    };
    app.tabs[0].search.query = "41 42 43 44".into();
    search(&mut app);
    assert_eq!(app.tabs[0].search.hits.len(), 1);
    app.tabs[0].search.settings.similarity = 75;
    search(&mut app);
    let position = |app: &App| app.tabs[0].cursor.selection(16).unwrap().start;
    let mut seen = vec![position(&app)];
    for _ in 0..3 {
        app.action(Action::Next, &ctx).unwrap();
        seen.push(position(&app));
    }
    assert_eq!(seen, [6, 0, 12, 6]);
    render(&mut app, &ctx, vec![]);
    app.tabs[0].search.by_address = true;
    app.action(Action::Next, &ctx).unwrap();
    assert_eq!(position(&app), 12);
    render(&mut app, &ctx, vec![]);
    // Une valeur de remplacement reste exacte.
    app.tabs[0].search.replacement = "00".into();
    app.tabs[0].replace_match().unwrap();
    assert_eq!(app.tabs[0].doc.len(), 13);
}
