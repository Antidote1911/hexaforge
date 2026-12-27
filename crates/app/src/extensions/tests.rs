use super::*;
use eframe::egui::Context;

fn execute(id: &str, data: &[u8], argument: &str, direction: Direction) -> io::Result<Output> {
    let registry = Panel::default().registry;
    let entry = registry.get(id).unwrap().clone();
    let tab = Tab {
        doc: Document::from_bytes(data.to_vec(), Access::Resizable),
        ..Default::default()
    };
    let target = Target::capture(&tab, &entry.feature)?;
    run(
        entry,
        target,
        argument.to_owned(),
        direction,
        &mut |_, _| true,
    )
}

#[test]
fn atelier_uses_all_seven_interfaces_and_converts_both_ways() -> io::Result<()> {
    use Direction::*;
    let data = &[0x80, 1, 1, 1, 2, 2];
    let Output::Readings(readings) = execute("atelier.q8", data, "", Encode)? else {
        panic!()
    };
    assert_eq!(readings[0].value, "1.5");
    assert_eq!(
        execute("atelier.serie", data, "", Encode)?,
        Output::Effect(Effect::Select(1..4))
    );
    let Output::Image(img) = execute("atelier.bits", data, "", Encode)? else {
        panic!()
    };
    assert_eq!((img.width, img.height), (48, 1));
    assert_ne!(&img.rgba[..4], &img.rgba[4..8]);
    let Output::Table(table) = execute("atelier.repartition", data, "", Encode)? else {
        panic!()
    };
    assert_eq!(table.rows[0][1], "5");
    assert_eq!(table.rows[8][1], "1");
    let Output::Measurement(v) = execute("atelier.transitions", data, "", Encode)? else {
        panic!()
    };
    assert_eq!(v.value, "40.000");
    let Output::Text(text) = execute("atelier.rust", data, "", Encode)? else {
        panic!()
    };
    assert_eq!(text, "&[0x80, 0x01, 0x01, 0x01, 0x02, 0x02]");
    assert_eq!(
        execute("atelier.rust", text.as_bytes(), "", Decode)?,
        Output::Bytes(data.to_vec())
    );
    assert!(execute("atelier.rust", b"&[0xGG]", "", Decode).is_err());
    let Output::Bytes(ramp) = execute("atelier.rampe", &[], "65539", Encode)? else {
        panic!()
    };
    assert_eq!(&ramp[65534..], &[254, 255, 0, 1, 2]);
    assert!(execute("atelier.rampe", &[], "8388609", Encode).is_err());
    Ok(())
}

#[test]
fn commands_translate_relative_offsets_and_refuse_stale_or_unrelated_targets() -> io::Result<()> {
    let mut app = App::new(&Context::default());
    let t = &mut app.tabs[0];
    t.doc = Document::from_bytes(vec![0, 0, 0, 1, 4, 4, 4, 2], Access::Resizable);
    t.cursor.select(3..8);
    let feature = &app
        .extensions
        .registry
        .get("atelier.serie")
        .unwrap()
        .feature;
    let target = Target::capture(t, feature)?.unwrap();
    target.select(t, feature, 1..4)?;
    assert_eq!(t.cursor.selection(8), Some(4..7));
    assert!(target.select(t, feature, 1..4).is_err());
    t.cursor.select(3..8);
    t.doc.replace(5..6, vec![2], "Modifier")?;
    assert!(target.select(t, feature, 1..4).is_err());
    let mut other = Tab {
        doc: Document::from_bytes(vec![0; 8], Access::Resizable),
        ..Default::default()
    };
    other.cursor.select(3..8);
    assert!(target.select(&mut other, feature, 1..4).is_err());
    Ok(())
}

#[test]
fn source_output_opens_as_an_independent_document() -> io::Result<()> {
    let mut app = App::new(&Context::default());
    app.extensions.selected = app
        .extensions
        .registry
        .entries()
        .position(|e| e.id == "atelier.rampe")
        .unwrap();
    app.extensions.launch(None);
    let state = &mut app.extensions.execution;
    state.result = Some(state.job.take().unwrap().join()?);
    app.apply_extension(Action::Open)?;
    assert_eq!(app.tabs.len(), 2);
    assert_eq!(app.tabs[1].doc.len(), 256);
    assert!(app.tabs[1].doc.path().is_none());
    app.tabs[1].doc.replace(0..1, vec![88], "Modifier")?;
    assert!(app.tabs[0].doc.is_empty());
    assert_eq!(
        app.extensions.execution.result,
        Some(Output::Bytes((0..=255).collect()))
    );
    Ok(())
}
