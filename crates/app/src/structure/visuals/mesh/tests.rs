use super::*;
use hexaforge_models::language::{Language, Request as ModelRequest, evaluate};

fn sample() -> (Snapshot, data::Layout) {
    let source =
        Snapshot::bytes(include_bytes!("../../../../../../examples/models/maillage.bin").to_vec());
    let report = evaluate(
        include_str!("../../../../../../examples/models/maillage.bt"),
        &source,
        ModelRequest::new(Language::Template, 0..source.len()),
        &mut |_, _| true,
    )
    .unwrap();
    let field = &report.root.children[1];
    let bindings = Bindings::new(&report.root, &field.path, field.range.clone());
    assert_eq!(field.name, "positions");
    assert!(bindings.slots.iter().all(Option::is_some));
    assert_eq!(bindings.index_size, 2);
    (source, bindings.layout())
}

#[test]
fn example_loads_deferred_fields_and_applies_colors_normals_texture_and_lighting() {
    let (source, layout) = sample();
    let mesh = layout.load(&source, &mut |_, _| true).unwrap();
    assert_eq!(mesh.positions.len(), 3045);
    assert_eq!(mesh.triangles.len(), 5760);
    assert_eq!(mesh.normals.as_ref().unwrap().len(), 3045);
    assert_eq!(mesh.uv.as_ref().unwrap().len(), 3045);
    assert_eq!(mesh.tints.as_ref().unwrap().len(), 3045);
    assert_eq!(mesh.texture.as_ref().unwrap().resolution(), [32, 32]);
    assert_eq!(mesh.span(0), 36544..36550);
    let pass = |v| render::raster(&mesh, v, [250, 180], &mut |_, _| true).unwrap();
    let mut view = View::default();
    let frame = pass(view);
    assert!(frame.ids.iter().filter(|&&id| id != u32::MAX).count() > 3500);
    view.texture = false;
    let plain = pass(view);
    assert_ne!(frame.image.pixels(), plain.image.pixels());
    view.light = 132.;
    let lit = pass(view);
    assert_ne!(lit.image.pixels(), plain.image.pixels());
    assert_eq!(lit.ids, plain.ids);
    view.pitch += 1.;
    assert_ne!(pass(view).ids, lit.ids);
}

fn input(range: Range<u64>) -> Input {
    Input {
        name: "test".into(),
        range,
        big: true,
        kind: None,
    }
}

fn overlap() -> (Vec<u8>, data::Layout) {
    let mut bytes = vec![40, 50];
    for z in [1.0f32, 0.] {
        for p in [[-1., -1., z], [1., -1., z], [0., 1., z]] {
            bytes.extend(p.into_iter().flat_map(f32::to_be_bytes));
        }
    }
    bytes.extend([0u16, 1, 2, 3, 4, 5].into_iter().flat_map(u16::to_be_bytes));
    let layout = data::Layout {
        positions: input(2..74),
        indices: Some(input(74..86)),
        index_size: 2,
        normals: None,
        colors: None,
        uv: None,
        texture: None,
    };
    (bytes, layout)
}

#[test]
fn pick_frontmost_face_regardless_of_submission_order() {
    let (mut bytes, layout) = overlap();
    let view = View {
        pitch: 0.,
        yaw: 0.,
        ..View::default()
    };
    for front in [0, 1] {
        let mesh = layout
            .load(&Snapshot::bytes(bytes.clone()), &mut |_, _| true)
            .unwrap();
        let image = render::raster(&mesh, view, [120, 120], &mut |_, _| true).unwrap();
        assert_eq!(image.ids[60 * 120 + 60], front);
        assert!(locate(&image.ids, [120, 120], front as usize).is_some());
        assert!(locate(&image.ids, [120, 120], 1 - front as usize).is_none());
        assert_eq!(image.ids[0], u32::MAX);
        assert_eq!(mesh.triangles[front as usize], [0, 1, 2]);
        let start = 74 + front as u64 * 6;
        assert_eq!(mesh.span(front as usize), start..start + 6);
        bytes[74..].rotate_left(6);
    }
    let mut plain = layout;
    plain.indices = None;
    let unindexed = plain
        .load(&Snapshot::bytes(bytes), &mut |_, _| true)
        .unwrap();
    assert_eq!(unindexed.span(1), 38..74);
}

#[test]
fn rejects_partial_records_nonfinite_coordinates_and_unknown_indices() {
    let (bytes, layout) = overlap();
    let bad =
        |cfg: &data::Layout, b: Vec<u8>| cfg.load(&Snapshot::bytes(b), &mut |_, _| true).is_err();
    let mut invalid = bytes.clone();
    invalid[75] = 6;
    assert!(bad(&layout, invalid));
    let mut invalid = bytes.clone();
    invalid[2..6].copy_from_slice(&f32::INFINITY.to_be_bytes());
    assert!(bad(&layout, invalid));
    let mut short = layout.clone();
    short.positions.range.end -= 1;
    assert!(bad(&short, bytes.clone()));
    let mut short = layout;
    short.index_size = 0;
    assert!(bad(&short, bytes.clone()));
    short.index_size = 2;
    short.indices.as_mut().unwrap().range.end -= 2;
    assert!(bad(&short, bytes));
}

#[test]
fn validates_each_attribute_and_cancels_before_decoding() {
    let (source, layout) = sample();
    for i in 0..4 {
        let mut bad = layout.clone();
        let field = match i {
            0 => &mut bad.normals,
            1 => &mut bad.colors,
            2 => &mut bad.uv,
            _ => &mut bad.texture,
        };
        field.as_mut().unwrap().range.start += 1;
        assert!(bad.load(&source, &mut |_, _| true).is_err());
    }
    let mut no_uv = layout.clone();
    no_uv.uv = None;
    assert!(no_uv.load(&source, &mut |_, _| true).is_err());
    assert_eq!(
        layout
            .load(&source, &mut |_, _| false)
            .err()
            .unwrap()
            .kind(),
        io::ErrorKind::Interrupted
    );
}
