use super::*;
use hexaforge_models::language::{Language, Request, evaluate};

#[test]
fn media_example_uses_four_distinct_intervals_and_does_not_start_playback() {
    let source =
        Snapshot::bytes(include_bytes!("../../../../../../examples/models/medias.bin").to_vec());
    let report = evaluate(
        include_str!("../../../../../../examples/models/medias.bt"),
        &source,
        Request::new(Language::Template, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    let fields = &report.root.children;
    assert_eq!(fields.len(), 4);
    assert_eq!(fields[0].range, 0..8);
    assert_eq!(fields[1].range, 8..824);
    assert_eq!(fields[2].range, 824..1592);
    assert_eq!(fields[3].range, 1592..89792);
    assert_eq!(fields[3].range.end, source.len());
    assert!(matches!(Media::new(&fields[0]).tab, Tab::Date));
    assert!(matches!(Media::new(&fields[1]).tab, Tab::Encoded));
    assert!(matches!(Media::new(&fields[3]).tab, Tab::Encoded));
}
