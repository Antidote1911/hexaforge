use super::*;
use hexaforge_models::{
    Report,
    language::{Language, Request, evaluate},
};
fn sample() -> (Snapshot, Report) {
    let source =
        Snapshot::bytes(include_bytes!("../../../../../examples/models/rendus.bin").to_vec());
    let report = evaluate(
        include_str!("../../../../../examples/models/rendus.hexpat"),
        &source,
        Request::new(Language::Pattern, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    (source, report)
}

#[test]
fn inline_fields_use_the_selected_model_bytes_and_number() {
    let (src, report) = sample();
    let data = &report.root.children;
    assert_eq!(percentage(&data[0]), Some(72.));
    assert_eq!(rgba(&data[0], &src), None);
    assert_eq!(rgba(&data[1], &src), Some([41, 185, 146, 255]));
    assert_eq!(rgba(&data[2], &src), None);
    assert_eq!(percentage(&data[2]), None);
}

#[test]
fn raw_grid_is_relative_to_the_field_start_and_does_not_read_adjacent_bytes() -> io::Result<()> {
    let (source, report) = sample();
    let f = &report.root.children[2];
    let mut viewer = Viewer::new(f, Mode::Grid, &source);
    assert_eq!(viewer.bytes(&source)?.0, 5..261);
    viewer.page = 16;
    let (range, bytes) = viewer.bytes(&source)?;
    assert_eq!(range, 3845..4101);
    assert_eq!(bytes, source.slice(range)?);
    viewer.page = 17;
    assert!(viewer.bytes(&source).is_err());
    viewer.page = 0;
    assert!(viewer.bytes(&source).is_err());
    Ok(())
}

#[test]
fn entropy_blocks_and_selection_match_the_original_document() -> io::Result<()> {
    let (source, report) = sample();
    let f = &report.root.children[2];
    let mut viewer = Viewer::new(f, Mode::Entropy, &source);
    let result = viewer.job.take().unwrap().join()?;
    assert_eq!(result.total, 4096);
    assert_eq!(result.block_size, 64);
    assert_eq!(result.blocks.len(), 64);
    for (i, sample) in result.blocks.iter().enumerate() {
        let start = 5 + i as u64 * 64;
        assert_eq!(sample.range, start..start + 64);
        assert_eq!(sample.entropy, (i % 7) as f64);
    }
    viewer.block = 100;
    viewer.start(&source);
    let new = viewer.job.take().unwrap().join()?;
    assert_eq!(new.blocks.last().unwrap().range, 4005..4101);
    Ok(())
}

#[test]
fn stale_models_close_the_view_and_clear_computed_values() {
    let (src, report) = sample();
    let mut s = crate::structure::Structure::default();
    s.apply(report);
    let f = &s.report().unwrap().root.children[1];
    let viewer = Viewer::new(f, Mode::Grid, &src);
    s.visuals
        .inline
        .insert(f.path.clone(), Inline::Color(rgba(f, &src).unwrap()));
    s.visuals.viewer = Some(Box::new(viewer));
    s.invalidate(1);
    assert!(s.visuals.viewer.is_none());
    assert!(s.visuals.inline.is_empty());
}
