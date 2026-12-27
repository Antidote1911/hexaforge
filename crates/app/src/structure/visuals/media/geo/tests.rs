use super::*;
use hexaforge_models::language::{Language, Request, evaluate};

#[test]
fn model_defaults_respect_array_type_and_field_offsets() {
    let source = Snapshot::bytes(
        include_bytes!("../../../../../../../examples/models/coordonnees.bin").to_vec(),
    );
    let report = evaluate(
        include_str!("../../../../../../../examples/models/coordonnees.bt"),
        &source,
        Request::new(Language::Template, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    let f = &report.root.children[1];
    let mut s = Coordinates::new(f).settings;
    assert_eq!(s.encoding, Encoding::F64);
    assert_eq!(s.pairs(&f.range).unwrap(), 3);
    assert_eq!(
        s.read(&source, &f.range).unwrap(),
        (
            Point {
                lat: -12.3456789,
                lon: 98.7654321
            },
            4..20
        )
    );
    s.index = 1;
    let (p, r) = s.read(&source, &f.range).unwrap();
    assert_eq!(p.decimal(), "45.5000000, -73.2500000");
    assert_eq!(r, 20..36);
    s.index = 2;
    assert_eq!(
        s.read(&source, &f.range).unwrap().0,
        Point {
            lat: 90.,
            lon: 180.
        }
    );
    s.index = u64::MAX;
    assert!(s.read(&source, &f.range).is_err());
}

#[test]
fn scaled_integers_axis_order_and_dms_rollover() {
    let source = Snapshot::bytes(
        [1_127_000_000i32, -224_000_000]
            .into_iter()
            .flat_map(i32::to_be_bytes)
            .collect(),
    );
    let mut s = Settings {
        encoding: Encoding::E7,
        big: true,
        swap: true,
        index: 0,
    };
    assert_eq!(
        s.read(&source, &(0..8)).unwrap().0,
        Point {
            lat: -22.4,
            lon: 112.7
        }
    );
    s.swap = false;
    assert!(s.read(&source, &(0..8)).is_err());
    assert_eq!(dms(-22.4, "N", "S"), "22° 24′ 00.000″ S");
    assert_eq!(dms(89.999999999, "N", "S"), "90° 00′ 00.000″ N");
    assert_eq!(
        Encoding::E6.scalar(&(-25_120_000_i32).to_le_bytes(), false),
        Some(-25.12)
    );
}

#[test]
fn invalid_coordinates_are_rejected_before_an_address_can_be_requested() {
    let s = Settings {
        encoding: Encoding::F32,
        big: false,
        swap: false,
        index: 0,
    };
    for [lat, lon] in [
        [f32::NAN, 0.],
        [0., f32::INFINITY],
        [-90.1, 0.],
        [0., 180.1],
    ] {
        let src = Snapshot::bytes([lat, lon].into_iter().flat_map(f32::to_le_bytes).collect());
        assert!(s.read(&src, &(0..8)).is_err());
    }
    assert!(s.pairs(&(1..8)).is_err());
    assert!(s.pairs(&(1..1)).is_err());
}

#[test]
fn only_current_confirmed_pair_can_be_sent_and_only_once_while_online() {
    let a = Point {
        lat: 45.5,
        lon: -73.25,
    };
    let b = Point {
        lat: 45.5,
        lon: -72.,
    };
    let mut search = Search::default();
    assert_eq!(search.confirm(a, true), None);
    search.pending = Some(a);
    assert_eq!(search.confirm(a, false), None);
    assert_eq!(search.confirm(a, true), None);
    search.pending = Some(a);
    assert_eq!(search.confirm(b, true), None);
    search.pending = Some(a);
    assert_eq!(
        search.confirm(a, true).as_deref(),
        Some("https://www.google.com/maps/search/?api=1&query=45.5000000%2C-73.2500000")
    );
    assert_eq!(search.confirm(a, true), None);
}
