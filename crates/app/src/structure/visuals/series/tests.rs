use super::*;
use hexaforge_models::language::{Language, Request, evaluate};

fn evaluate_example() -> (Snapshot, hexaforge_models::Report) {
    let source =
        Snapshot::bytes(include_bytes!("../../../../../../examples/models/series.bin").to_vec());
    let report = evaluate(
        include_str!("../../../../../../examples/models/series.hexpat"),
        &source,
        Request::new(Language::Pattern, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    (source, report)
}

#[test]
fn signed_series_uses_model_order_and_original_addresses() {
    let (source, report) = evaluate_example();
    let field = &report.root.children[1];
    let mut cfg = Series::new(field).settings;
    assert_eq!(cfg.format.kind, Int(2));
    assert!(cfg.format.big);
    cfg.size = 64;
    let a = Samples::load(&source, &field.range, cfg).unwrap();
    assert_eq!(a.point(0), (Number::Integer(0), Number::Integer(4200)));
    assert_eq!(a.span(63), 130..132);
    cfg.page = 4;
    cfg.format.chart = Chart::Table;
    let b = Samples::load(&source, &field.range, cfg).unwrap();
    assert_eq!(b.point(0), (Number::Integer(192), Number::Integer(23200)));
    assert_eq!(b.span(63), 514..516);
    assert!(b.selected(63, Some(&(515..516))));
    assert!(!b.selected(63, Some(&(516..517))));
    cfg.page = 5;
    assert!(Samples::load(&source, &field.range, cfg).is_err());
}

#[test]
fn pairs_use_two_values_and_signals_extract_one_bit() {
    let (source, report) = evaluate_example();
    let field = &report.root.children[2];
    let mut cfg = Series::new(field).settings;
    cfg.format.chart = Chart::Scatter;
    let xy = Samples::load(&source, &field.range, cfg).unwrap();
    assert_eq!(xy.len(), 256);
    assert_eq!(xy.point(0), (Number::Integer(16000), Number::Integer(0)));
    assert_eq!(xy.span(255), 1536..1540);
    let digital = &report.root.children[3];
    let mut cfg = Series::new(digital).settings;
    cfg.format.chart = Chart::Digital;
    cfg.format.bit = 1;
    let levels = Samples::load(&source, &digital.range, cfg).unwrap();
    for i in 0..levels.len() {
        assert_eq!(levels.point(i).1, Number::Integer((i as i128 / 4) % 2));
    }
}

#[test]
fn type_and_order_survive_an_unloaded_template_array() {
    let data = Snapshot::bytes(vec![0, 1, 0, 2, 0, 3, 0, 4]);
    let report = evaluate(
        "BigEndian(); ushort a[4] <optimize=true>;",
        &data,
        Request::new(Language::Template, 0..8),
        &mut |_, _| true,
    )
    .unwrap();
    let field = &report.root.children[0];
    assert!(field.children.is_empty());
    let cfg = Series::new(field).settings;
    assert_eq!(cfg.format.kind, Uint(2));
    assert!(cfg.format.big);
    let page = Samples::load(&data, &field.range, cfg).unwrap();
    assert_eq!(page.point(3).1, Number::Integer(4));
}

#[test]
fn missing_coordinate_bad_width_and_invalid_signal_are_rejected() {
    let mut f = Format {
        kind: Uint(2),
        chart: Chart::Line,
        big: false,
        bit: 0,
    };
    assert!(f.count(&(10..10)).is_err());
    assert!(f.count(&(0..1)).is_err());
    assert!(f.count(&(0..2)).is_err());
    f.chart = Chart::Scatter;
    assert!(f.count(&(0..6)).is_err());
    assert_eq!(f.count(&(0..8)), Ok(2));
    f.chart = Chart::Digital;
    f.bit = 16;
    assert!(f.count(&(0..8)).is_err());
    f.kind = Float(4);
    f.bit = 0;
    assert!(f.count(&(0..8)).is_err());
}

#[test]
fn non_finite_element_is_located_and_table_keeps_its_bytes() {
    let data = Snapshot::bytes(
        [1.25f32, f32::NAN, f32::INFINITY]
            .into_iter()
            .flat_map(f32::to_le_bytes)
            .collect(),
    );
    let cfg = Settings {
        format: Format {
            kind: Float(4),
            chart: Chart::Table,
            big: false,
            bit: 0,
        },
        page: 1,
        size: 64,
    };
    let samples = Samples::load(&data, &(0..12), cfg).unwrap();
    assert_eq!(samples.bad_value(), Some(1));
    assert_eq!(samples.values[1].to_string(), "NaN");
    assert_eq!(samples.span(1), 4..8);
    assert_eq!(samples.bytes, data.slice(0..12).unwrap());
}
