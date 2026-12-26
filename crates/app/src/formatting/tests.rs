use super::style::{Braces, Indent};
use super::*;
use hexaforge_core::{Access, Document};
use std::fs;

fn tab(text: &str, enc: Encoding) -> Tab {
    let mut tab = Tab {
        doc: Document::from_bytes(enc.bytes(text).unwrap(), Access::Resizable),
        ..Tab::default()
    };
    tab.text.visible = true;
    tab.text.encoding = enc;
    tab
}
fn prepare(t: &Tab, lang: Language) -> io::Result<Prepared> {
    Input::new(t, t.cursor.selection(t.doc.len()))?.prepare(
        lang,
        Style::initial(lang),
        &mut |_, _| true,
    )
}
#[test]
fn json_retains_order_repeated_names_numbers_escapes_and_line_endings() -> io::Result<()> {
    let text =
        r#"{"b":-2.00e+72,"a":["\u00e9 \"\\",true,{},[]],"b":123456789012345678901234567890}"#;
    let t = tab(&format!("{text}\r\n"), Encoding::Utf8);
    let p = prepare(&t, Language::Json)?;
    assert!(p.formatted.starts_with("{\r\n  \"b\": -2.00e+72,\r\n"));
    assert!(p.formatted.ends_with("}\r\n"));
    let compact = Style {
        compact: true,
        ..Style::default()
    };
    assert_eq!(structured::json(&p.formatted, compact, "\n")?, text);
    for invalid in [r#"{"a":[1,]}"#, "[] 1", r#"{"a":0"#, "{", "{bad key}"] {
        assert!(
            prepare(&tab(invalid, Encoding::Utf8), Language::Json).is_err(),
            "{invalid}"
        );
    }
    Ok(())
}
#[test]
fn xml_protects_text_cdata_entities_comments_and_whitespace() -> io::Result<()> {
    let text = r#"<?xml version="1.0"?><page><a x="&gt;">one <b/> two &amp; three</a><c xml:space="preserve"><d/>  <d/></c><e><![CDATA[x<y]]></e><!--ok--></page>"#;
    let p = prepare(&tab(text, Encoding::Utf8), Language::Xml)?;
    assert!(p.formatted.contains("\n  <a x=\"&gt;\">one <b/> two &amp; three</a>\n  <c xml:space=\"preserve\"><d/>  <d/></c>\n  <e><![CDATA[x<y]]></e>\n  <!--ok-->\n"));
    assert!(!prepare(&tab(&p.formatted, Encoding::Utf8), Language::Xml)?.changed);
    assert!(prepare(&tab("<a><b></a>", Encoding::Utf8), Language::Xml).is_err());
    Ok(())
}
#[test]
fn html_void_elements_inline_content_and_raw_scripts() -> io::Result<()> {
    let page = r#"<!doctype html><HTML><body><p title=">">A <em>B</em> C</p><div><span>X</span><span>Y</span></div><hr><pre>  a  <b> b</b> </pre><script>if(a<b){s="</scriptX>";}</script></body></HTML>"#;
    let p = prepare(&tab(page, Encoding::Utf8), Language::Html)?;
    assert!(
        p.formatted
            .contains("\n    <p title=\">\">A <em>B</em> C</p>\n")
    );
    assert!(
        p.formatted
            .contains("<div><span>X</span><span>Y</span></div>")
    );
    assert!(p.formatted.contains("\n    <hr>\n    <pre>  a  <b> b</b> </pre>\n    <script>if(a<b){s=\"</scriptX>\";}</script>"));
    assert!(!prepare(&tab(&p.formatted, Encoding::Utf8), Language::Html)?.changed);
    for invalid in ["<p>unclosed", "</div>", "<script>", "<img alt=\"oops>"] {
        assert!(prepare(&tab(invalid, Encoding::Utf8), Language::Html).is_err());
    }
    Ok(())
}
#[test]
fn range_bom_utf16_history_stale_and_fixed_size() -> io::Result<()> {
    let mut t = tab("\u{feff}début [1,2] fin", Encoding::Utf16Le);
    let before = t.doc.snapshot().clone();
    t.cursor.select(14..24);
    let p = prepare(&t, Language::Json)?;
    p.apply(&mut t)?;
    let result = Encoding::Utf16Le.bytes("\u{feff}début [\n  1,\n  2\n] fin")?;
    assert_eq!(t.doc.snapshot().slice(0..t.doc.len())?, result);
    assert_eq!(
        t.cursor.selection(t.doc.len()),
        Some(14..14 + p.bytes.len() as u64)
    );
    assert!(p.apply(&mut t).is_err());
    t.doc.undo().unwrap();
    assert!(t.doc.snapshot().same_root(&before));
    assert!(t.doc.undo().is_none());
    assert!(Input::new(&t, Some(15..23)).is_err());
    let mut b = tab("\u{feff}[true,false]", Encoding::Utf8);
    prepare(&b, Language::Json)?.apply(&mut b)?;
    assert_eq!(b.doc.snapshot().slice(0..3)?, Encoding::Utf8.bom());
    let mut fixed = tab("{}", Encoding::Utf8);
    fixed.doc = Document::from_bytes(b"[1,2]".to_vec(), Access::FixedSize);
    assert!(prepare(&fixed, Language::Json)?.apply(&mut fixed).is_err());
    assert!(!fixed.doc.dirty());
    Ok(())
}
#[test]
fn cancellation_invalid_bytes_limits_and_read_only() -> io::Result<()> {
    let mut t = tab("[1]", Encoding::Utf8);
    assert_eq!(
        Input::new(&t, None)?
            .prepare(Language::Json, Style::default(), &mut |_, _| false)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::Interrupted
    );
    t.doc = Document::from_bytes(vec![0xff; 4], Access::Resizable);
    assert!(prepare(&t, Language::Json).is_err());
    t.doc = Document::from_bytes(vec![0; MAX_INPUT as usize + 1], Access::Resizable);
    assert!(Input::new(&t, None).is_err());
    t.doc = Document::from_bytes(b"[1]".to_vec(), Access::ReadOnly);
    assert!(Input::new(&t, None).is_err());
    Ok(())
}
#[test]
fn profiles_round_trip_astyle_short_long_unknown_and_invalid() -> io::Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join(".astylerc");
    fs::write(
        &path,
        "# style\n--style=allman\nindent=spaces=3, --indent-switches\n--max-code-length=85\n--other\n",
    )?;
    let mut profiles = Profiles::default();
    let msg = profiles.import(&path, Language::Java)?;
    assert!(msg.contains("--other"));
    let java = profiles.get(Language::Java);
    assert_eq!(
        (java.width, java.braces, java.cases, java.columns),
        (3, Braces::Allman, true, 85)
    );
    fs::write(&path, "-A4 -T6 -S -xC90")?;
    profiles.import(&path, Language::Cpp)?;
    let cpp = profiles.get(Language::Cpp);
    assert_eq!(
        (cpp.width, cpp.indent, cpp.braces, cpp.columns),
        (6, Indent::ForceTabs, Braces::Stroustrup, 90)
    );
    assert_eq!(profiles.get(Language::Java), java);
    let json = dir.path().join("profiles.json");
    crate::config::save(&json, &profiles)?;
    let mut loaded = Profiles::default();
    loaded.import(&json, Language::Xml)?;
    assert_eq!(loaded, profiles);
    for malformed in [
        "indent=spaces=0",
        "-s100",
        "--unknown",
        r#"{"options":{"Cpp":{"width":0}}}"#,
    ] {
        fs::write(&path, malformed)?;
        assert!(loaded.import(&path, Language::Cpp).is_err());
        assert_eq!(loaded, profiles);
    }
    Ok(())
}
#[test]
fn repeat_targets_new_selection_and_uses_applied_language() -> io::Result<()> {
    let mut t = tab("a [1] b [2] c", Encoding::Utf8);
    t.cursor.select(2..5);
    let mut profiles = Profiles::default();
    assert!(profiles.repeat(&mut t).is_err());
    profiles.last = Some(Language::Json);
    t.cursor.select(8..11);
    profiles.repeat(&mut t)?;
    let Completion::Formatted(p) = t.save.take().unwrap().join()? else {
        panic!()
    };
    p.apply(&mut t)?;
    assert_eq!(
        t.doc.snapshot().slice(0..t.doc.len())?,
        b"a [1] b [\n  2\n] c"
    );
    Ok(())
}
#[test]
fn clang_six_languages_and_braces_when_installed() -> io::Result<()> {
    if Command::new("clang-format")
        .arg("--version")
        .output()
        .is_err()
    {
        return Ok(());
    }
    for (lang, src) in [
        (Language::C, "int main(void){return 1;}"),
        (Language::Cpp, "namespace A{int f(){return 1;}}"),
        (Language::CSharp, "class A{public int Test(){return 1;}}"),
        (Language::Java, "class A{int test(){return 1;}}"),
        (Language::Javascript, "function test(){return 1;}"),
        (
            Language::ObjectiveC,
            "@implementation Sensor\n-(int)read{return 1;}\n@end",
        ),
    ] {
        let p = prepare(&tab(src, Encoding::Utf8), lang)?;
        assert!(
            p.changed && p.formatted.contains("return 1;"),
            "{lang:?} {}",
            p.formatted
        );
        assert!(!prepare(&tab(&p.formatted, Encoding::Utf8), lang)?.changed);
    }
    for braces in Braces::ALL {
        let out = clang(
            "int f(){return 2;}",
            "source.cpp",
            Style {
                braces,
                ..Style::default()
            },
            &mut |_, _| true,
        )?;
        if braces == Braces::Allman {
            assert!(out.contains("f()\n{"));
        }
        if braces == Braces::Attach {
            assert!(out.contains("f() {"));
        }
    }
    Ok(())
}
