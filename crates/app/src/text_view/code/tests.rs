use super::*;
use eframe::egui::{Key, Modifiers};
use hexaforge_core::Snapshot;
use hexaforge_editor::{lines::Layout, text::Encoding};

fn sample(data: Vec<u8>, encoding: Encoding, columns: u64) -> io::Result<(Code, Arc<Index>)> {
    let source = Snapshot::bytes(data);
    let idx = Arc::new(Index::build(
        &source,
        Layout {
            words: false,
            encoding,
            columns,
            tab: 4,
        },
        &mut |_, _| true,
    )?);
    let mut code = Code::default();
    code.sync(&Context::default(), &idx, Syntax::Pattern);
    assert!(code.ready(), "{}", code.error);
    Ok((code, idx))
}
#[test]
fn syntax_skips_comments_strings_and_keeps_real_utf16_positions() -> io::Result<()> {
    let s =
        "struct Été {\r\n /* ( } ] */ u8 x[2]; // }\r\n str y = \"\\\" } \";\r\n};\r\nÉté a @ 0;";
    let bytes = s.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let (code, _) = sample(bytes, Encoding::Utf16Le, 8)?;
    let loc = |a: usize| s[..a].encode_utf16().count() as u64 * 2;
    let start = loc(s.find('{').unwrap());
    let end = loc(s.rfind('}').unwrap());
    assert_eq!(code.highlight(start), Some([start, end]));
    assert_eq!(code.highlight(end + 2), Some([end, start]));
    assert_eq!(code.highlight(loc(s.find('(').unwrap())), None);
    let used = code.token(loc(s.rfind("Été").unwrap()), false).unwrap();
    assert_eq!(used.role, Role::Type);
    assert_eq!(used.target, Some(loc(s.find("Été").unwrap()) as u32));
    assert_eq!(
        code.token(loc(s.find("x[").unwrap()), false).unwrap().role,
        Role::Member
    );
    Ok(())
}
#[test]
fn partial_code_marks_unclosed_delimiters_and_resolves_named_calls() -> io::Result<()> {
    let s = "parse(); fn parse() { u16 n; return n; } (]";
    let (code, _) = sample(s.as_bytes().to_vec(), Encoding::Utf8, 80)?;
    let used = code.token(0, false).unwrap();
    assert_eq!(used.role, Role::Function);
    assert_eq!(used.target, Some(s.rfind("parse").unwrap() as u32));
    assert_eq!(
        code.token(s.rfind("n;").unwrap() as u64, false)
            .unwrap()
            .target,
        Some(s.find("n;").unwrap() as u32)
    );
    assert_eq!(
        code.token(s.len() as u64 - 1, false).unwrap().role,
        Role::Invalid
    );
    assert_eq!(
        code.token(s.len() as u64 - 2, false).unwrap().role,
        Role::Invalid
    );
    Ok(())
}
#[test]
fn nested_folds_skip_whole_rows_and_keep_sibling_state() -> io::Result<()> {
    let s = "a {\n b {\n  c\n }\n d\n}\ne {\n f\n}\ng\n";
    let (mut code, idx) = sample(s.as_bytes().to_vec(), Encoding::Utf8, 80)?;
    let visible = |code: &Code| -> io::Result<Vec<u64>> {
        Ok(code.page(&idx, 0, 16)?.iter().map(|r| r.index).collect())
    };
    code.toggle(0, true);
    code.toggle(6, false);
    assert_eq!(visible(&code)?, vec![0, 6, 9, 10]);
    for (n, item) in visible(&code)?.iter().enumerate() {
        assert_eq!(code.visual(*item), n as u64);
        assert_eq!(code.physical(n as u64), *item);
    }
    code.toggle(0, false);
    assert_eq!(visible(&code)?, vec![0, 1, 4, 5, 6, 9, 10]);
    code.unfold_to(2);
    assert_eq!(visible(&code)?, vec![0, 1, 2, 3, 4, 5, 6, 9, 10]);
    code.toggle(0, true);
    code.toggle(0, true);
    assert_eq!(code.marker(1), Some((false, 2)));
    assert_eq!(code.marker(6), Some((true, 2)));
    Ok(())
}
#[test]
fn code_commands_and_arrows_obey_folded_rows_and_do_not_edit_bytes() -> io::Result<()> {
    let mut t = Tab::default();
    let s = "struct Info {\n u16 n;\n};\nInfo block @ 0;";
    t.doc.replace(0..0, s.as_bytes().to_owned(), "Test")?;
    t.toggle_text()?;
    t.text.syntax = Some(Syntax::Pattern);
    let idx = t.text.ready(&t.doc)?;
    let ctx = Context::default();
    t.text.code.sync(&ctx, &idx, Syntax::Pattern);
    let open = s.find('{').unwrap() as u64;
    let close = s.find('}').unwrap() as u64;
    t.cursor.go(open, false, t.doc.len());
    t.code_action(Command::Match)?;
    assert_eq!(t.cursor.pos, close);
    t.code_action(Command::Toggle)?;
    assert_eq!(t.cursor.pos, open);
    t.text_key(Key::ArrowDown, Modifiers::NONE)?;
    assert_eq!(idx.locate(t.cursor.pos)?.number, 4);
    t.cursor
        .go(s.rfind("Info").unwrap() as u64, false, t.doc.len());
    t.code_action(Command::Definition)?;
    assert_eq!(t.cursor.pos, s.find("Info").unwrap() as u64);
    assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, s.as_bytes());
    t.doc.replace(0..1, b"S".to_vec(), "Test")?;
    assert!(t.code_action(Command::Toggle).is_err());
    let next = t.text.ready(&t.doc)?;
    t.text.code.sync(&ctx, &next, Syntax::Pattern);
    assert!(t.text.code.collapsed.is_empty());
    Ok(())
}

#[test]
fn tree_selection_matches_tags_and_folds_visible_lines() -> io::Result<()> {
    use super::super::tree::worker::Report;
    let data = b"<test>\n  ok\n</test>\n";
    let (_, idx) = sample(data.to_vec(), Encoding::Utf8, 80)?;
    let report = Report {
        colors: vec![5; data.len()],
        pairs: vec![[1..5, 14..18]],
        folds: vec![0..19, 7..11],
        ..Default::default()
    };
    let mut code = Code::from_tree(&idx, Syntax::Html, &report)?;
    assert_eq!(code.highlight(2), Some([1, 14]));
    assert_eq!(code.highlight(16), Some([14, 1]));
    assert_eq!(code.marker(0), Some((false, 2)));
    code.toggle(0, false);
    assert_eq!(code.physical(1), 3);
    code.unfold_to(1);
    assert_eq!(code.physical(1), 1);
    Ok(())
}

#[test]
fn colours_and_folds_follow_the_text_while_typing() -> io::Result<()> {
    use super::super::tree::worker;
    let text = "// a\nfn un() {\n    1\n}\nfn deux() {\n    22\n}\n";
    let (_, old) = sample(text.into(), Encoding::Utf8, 80)?;
    let mut report = worker::analyze(None, "rust", text.as_bytes())?;
    let mut code = Code::from_tree(&old, Syntax::Rust, &report)?;
    assert_eq!(code.marker(1), Some((false, 2)));
    code.toggle(4, false);
    // A line added above and a word extended at the same time.
    let typed = text.replace("un()", "un_seul()\n");
    let (_, new) = sample(typed.clone().into(), Encoding::Utf8, 80)?;
    code.follow(&old, &new, &mut report)?;
    assert_eq!(code.marker(5), Some((true, 2)));
    let fresh = worker::analyze(None, "rust", typed.as_bytes())?;
    let mut next = Code::from_tree(&new, Syntax::Rust, &fresh)?;
    for word in ["// a", "deux", "22"] {
        let at = typed.find(word).unwrap() as u64;
        assert!(code.color(at).is_some());
        assert_eq!(code.color(at), next.color(at), "{word}");
    }
    next.restore_folds(code);
    assert_eq!(next.marker(5), Some((true, 2)));
    assert_eq!(next.marker(2), Some((false, 2)));

    // Another width only moves the folded block.
    let (_, narrow) = sample(typed.into(), Encoding::Utf8, 8)?;
    next.follow(&new, &narrow, &mut report)?;
    let row = narrow.locate(typed_block(&narrow)?)?.index;
    assert!(next.marker(row).is_some_and(|m| m.0));
    Ok(())
}
fn typed_block(idx: &Index) -> io::Result<u64> {
    let text = idx.source.slice(0..idx.source.len())?;
    Ok(text.iter().rposition(|&b| b == b'{').unwrap() as u64)
}
