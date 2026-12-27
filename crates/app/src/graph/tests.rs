use super::*;

fn graph(kinds: &[Kind]) -> Sheet {
    let mut sheet = Sheet::default();
    for &kind in kinds {
        sheet.add(kind, [0., 0.]).unwrap();
    }
    sheet
}

#[test]
fn ports_are_typed_and_connections_can_start_at_either_end() {
    use Kind::*;
    let mut sheet = graph(&[Integer, Float, Read, ShowInt, ShowFloat, ShowBytes]);
    let start = Pin::input(3, 0);
    let value = Pin::output(1, 0);
    let decimal = Pin::output(2, 0);
    assert!(sheet.connect(start, decimal).is_err());
    assert!(sheet.connect(start, Pin::input(3, 1)).is_err());
    assert!(sheet.connect(value, decimal).is_err());
    assert!(sheet.connect(value, Pin::input(7, 0)).is_err());
    assert!(sheet.connect(Pin::output(1, 1), start).is_err());
    assert!(sheet.wires.is_empty());
    assert_eq!(
        sheet.connect(start, value).unwrap(),
        Wire {
            from: value,
            to: start
        }
    );
    assert!(sheet.connect(value, start).is_err());
    sheet.connect(value, Pin::input(4, 0)).unwrap();
    sheet.connect(decimal, Pin::input(5, 0)).unwrap();
    sheet.connect(Pin::output(3, 0), Pin::input(6, 0)).unwrap();
    assert_eq!(sheet.wires.len(), 4);
}

#[test]
fn cycles_are_rejected_without_discarding_existing_links() {
    let mut sheet = graph(&[Kind::Reverse; 3]);
    let edge = |sheet: &mut Sheet, a, b| sheet.connect(Pin::output(a, 0), Pin::input(b, 0));
    assert!(edge(&mut sheet, 1, 1).is_err());
    let first = edge(&mut sheet, 1, 2).unwrap();
    edge(&mut sheet, 2, 3).unwrap();
    assert!(edge(&mut sheet, 3, 1).is_err());
    assert_eq!(sheet.wires.len(), 2);
    sheet.remove(Item::Wire(first));
    assert_eq!(sheet.nodes.len(), 3);
    edge(&mut sheet, 3, 1).unwrap();
}

#[test]
fn deletion_and_history_preserve_other_branches_and_restore_the_exact_sheet() {
    let mut ed = Editor {
        sheet: Sheet::example(),
        ..Default::default()
    };
    ed.select(Some(Item::Node(2)));
    ed.delete();
    assert_eq!(ed.sheet.wires.len(), 1);
    assert_eq!(ed.sheet.wires[0].from.key, 4);
    ed.history(false);
    assert_eq!(ed.sheet, Sheet::example());
    ed.connect(Pin::output(1, 0), Pin::input(3, 0));
    assert!(ed.undo.is_empty());
    ed.history(true);
    assert_eq!(ed.sheet.nodes.len(), 5);
    ed.add(Kind::Note);
    assert_eq!(ed.selection, Some(Item::Node(2)));
    ed.draft = "é".repeat(MAX_TEXT + 1);
    ed.apply_text(2);
    assert_eq!(ed.sheet.nodes[&2].text.chars().count(), MAX_TEXT);
    ed.history(false);
    assert!(ed.sheet.nodes[&2].text.is_empty());
    ed.add(Kind::Text);
    assert!(ed.redo.is_empty());
    ed.toggle();
    ed.toggle();
    assert_eq!(ed.sheet.nodes.len(), 7);
}

#[test]
fn size_and_history_are_bounded() {
    let mut ed = Editor::default();
    for _ in 0..MAX_NODES {
        ed.add(Kind::Integer);
    }
    ed.add(Kind::Note);
    assert!(!ed.status.is_empty());
    assert_eq!(ed.sheet.nodes.len(), MAX_NODES);
    assert_eq!(ed.undo.len(), 32);
}

use super::eval::Input;
use hexaforge_core::Snapshot;

fn sample() -> Input {
    Input {
        model: None,
        keys: Default::default(),
        source: Snapshot::bytes(vec![0, 1, 2, 3, 4, 5, 6, 7]),
        selection: Some(2..7),
    }
}

#[test]
fn reverse_is_a_clipped_overlay_on_the_unmodified_snapshot() {
    let input = sample();
    let sheet = Sheet::reversed_selection();
    let report = sheet.evaluate(&input, &mut |_, _| true).unwrap();
    assert_eq!(report.errors(), 0);
    assert_eq!(
        report.window(0..5),
        vec![None, None, Some(6), Some(5), Some(4)]
    );
    assert_eq!(report.window(5..8), vec![Some(3), Some(2), None]);
    assert_eq!(
        input.source.slice(0..8).unwrap(),
        (0..8).collect::<Vec<_>>()
    );
    assert!(!input.matches(&Input {
        source: Snapshot::bytes(vec![0; 8]),
        ..input.clone()
    }));
    assert!(!input.matches(&Input {
        selection: Some(1..7),
        ..input.clone()
    }));
    assert!(input.matches(&input.clone()));
    assert!(
        sheet
            .evaluate(&input, &mut |_, _| false)
            .is_err_and(|e| e.kind() == std::io::ErrorKind::Interrupted)
    );
}

#[test]
fn unrelated_branches_work_even_when_selection_or_an_input_is_missing() {
    let mut sheet = Sheet::example();
    let size = sheet.add(Kind::Length, [0.; 2]).unwrap();
    let show = sheet.add(Kind::ShowInt, [0.; 2]).unwrap();
    let mut input = sample();
    input.selection = None;
    let report = sheet.evaluate(&input, &mut |_, _| true).unwrap();
    assert_eq!(report.entries[&size].as_deref().unwrap(), "8");
    assert!(report.entries[&show].is_err());
    assert!(report.entries[&2].as_ref().unwrap_err().contains("#1"));
    assert_eq!(report.errors(), 6);
    sheet
        .connect(Pin::input(show, 0), Pin::output(size, 0))
        .unwrap();
    let report = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(report.errors(), 0);
    assert_eq!(report.entries[&show].as_deref().unwrap(), "8");
    assert_eq!(report.entries[&3].as_deref().unwrap(), "02 03 04 05 06");
    assert_eq!(report.entries[&5].as_deref().unwrap(), "5");
}

#[test]
fn a_buffer_chain_evaluates_in_dependency_order_even_with_reverse_ids() {
    use Kind::*;
    let mut sheet = graph(&[
        ShowText, Patch, Slice, Join, Repeat, Hex, Base64, Text, Text, Integer, Integer, Integer,
        Bytes, ShowBits, Size,
    ]);
    for (key, value) in [
        (8, "41 42"),
        (9, "Q0Q="),
        (10, "1"),
        (11, "0x05"),
        (12, "2"),
        (13, "21 21 21"),
    ] {
        sheet.nodes.get_mut(&key).unwrap().text = value.into();
    }
    for (key, inputs) in [
        (1, &[2][..]),
        (2, &[3, 13, 12]),
        (3, &[4, 10, 11]),
        (4, &[5, 7]),
        (5, &[6, 12]),
        (6, &[8]),
        (7, &[9]),
        (14, &[13]),
        (15, &[2]),
    ] {
        for (port, &from) in inputs.iter().enumerate() {
            sheet
                .connect(Pin::output(from, 0), Pin::input(key, port))
                .unwrap();
        }
    }
    let report = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(report.errors(), 0);
    assert_eq!(report.entries[&4].as_deref().unwrap(), "41 42 41 42 43 44");
    assert_eq!(report.entries[&3].as_deref().unwrap(), "42 41 42 43");
    assert_eq!(report.entries[&1].as_deref().unwrap(), "BA!!!");
    assert_eq!(
        report.entries[&14].as_deref().unwrap(),
        "00100001 00100001 00100001"
    );
    assert_eq!(report.entries[&15].as_deref().unwrap(), "5");
}

#[test]
fn invalid_inputs_and_overflows_are_local_and_do_not_create_overlay_data() {
    use Kind::*;
    let mut sheet = graph(&[
        Bytes, Text, Base64, Hex, Float, Integer, Repeat, Read, Overlay, Integer,
    ]);
    for (key, value) in [
        (1, "10 FF"),
        (2, "???"),
        (5, "NaN"),
        (6, "18446744073709551615"),
        (10, "-1"),
    ] {
        sheet.nodes.get_mut(&key).unwrap().text = value.into();
    }
    for (key, inputs) in [
        (3, &[2][..]),
        (4, &[2]),
        (7, &[1, 6]),
        (8, &[6, 6]),
        (9, &[10, 1]),
    ] {
        for (port, &from) in inputs.iter().enumerate() {
            sheet
                .connect(Pin::output(from, 0), Pin::input(key, port))
                .unwrap();
        }
    }
    let report = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert!(report.overlays.is_empty());
    assert_eq!(report.errors(), 6);
    for key in [3, 4, 5, 7, 8, 9] {
        assert!(report.entries[&key].is_err());
    }
}

#[test]
fn note_and_position_edits_do_not_invalidate_computed_values() {
    let sheet = Sheet::example();
    let mut other = sheet.clone();
    other.nodes.get_mut(&6).unwrap().text = "Note".into();
    other.nodes.get_mut(&2).unwrap().at = [5., 75.];
    assert!(sheet.same_computation(&other));
    other.remove(Item::Node(6));
    assert!(sheet.same_computation(&other));
    other.remove(Item::Wire(sheet.wires[0]));
    assert!(!sheet.same_computation(&other));
}

#[test]
fn reads_near_the_end_of_a_large_file_are_bounded_and_gaps_are_reported() {
    let mut input = Input {
        model: None,
        keys: Default::default(),
        source: Snapshot::repeated(vec![0xAA], 5 << 30).unwrap(),
        selection: Some((5 << 30) - 2..5 << 30),
    };
    let sheet = Sheet::example();
    let eval = |input: &Input| sheet.evaluate(input, &mut |_, _| true).unwrap();
    assert_eq!(eval(&input).entries[&3].as_deref().unwrap(), "AA AA");
    input.selection = Some(0..(5 << 30));
    assert!(eval(&input).entries[&2].is_err());
    input.source = Snapshot::from_regions(vec![(0, vec![4]), (3, vec![5])]).unwrap();
    input.selection = Some(0..4);
    assert!(eval(&input).entries[&2].is_err());
}

#[test]
fn feedback_executes_exactly_the_requested_number_of_iterations() {
    let mut sheet = Sheet::accumulator();
    for (count, want) in [(6, 64i128), (0, 1), (-1, 1), (126, 1i128 << 126)] {
        sheet.nodes.get_mut(&2).unwrap().text = count.to_string();
        let r = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
        assert_eq!(r.errors(), 0);
        for key in [4, 7] {
            assert_eq!(r.entries[&key].as_ref().unwrap(), &want.to_string());
        }
        if count > 0 {
            assert_eq!(r.entries[&5], r.entries[&4]);
        } else {
            assert_eq!(r.entries[&5].as_deref().unwrap(), tr("Aucun tour"));
        }
    }
    for count in ["127", "100001"] {
        sheet.nodes.get_mut(&2).unwrap().text = count.into();
        let r = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
        assert!(r.entries[&4].is_err());
        assert!(r.entries[&7].is_err());
        assert!(r.entries[&1].is_ok());
    }
}

#[test]
fn feedback_can_be_connected_first_and_only_the_return_port_breaks_a_cycle() {
    let mut sheet = Sheet::accumulator();
    let wire = sheet
        .wires
        .iter()
        .find(|w| w.from.key == 4 && w.to.key == 5)
        .copied()
        .unwrap();
    sheet.remove(Item::Wire(wire));
    sheet.connect(wire.from, wire.to).unwrap();
    let limit = sheet
        .wires
        .iter()
        .find(|w| w.to == Pin::input(4, 1))
        .copied()
        .unwrap();
    sheet.remove(Item::Wire(limit));
    assert!(sheet.connect(Pin::output(5, 0), limit.to).is_err());
    sheet.connect(limit.from, limit.to).unwrap();
    let op = sheet.nodes.get_mut(&5).unwrap();
    op.kind = Kind::Add;
    let r = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(r.entries[&7].as_deref().unwrap(), "13");
}

#[test]
fn comparisons_select_a_buffer_and_rounding_keeps_decimal_outputs() {
    use Kind::*;
    let mut sheet = graph(&[
        Integer, Integer, Less, Text, Text, Choose, ShowText, Float, Ceil, Floor, Round, ShowFloat,
    ]);
    for (key, value) in [(1, "-2"), (2, "1"), (4, "oui"), (5, "non"), (8, "-3.5")] {
        sheet.nodes.get_mut(&key).unwrap().text = value.into();
    }
    for (key, inputs) in [
        (3, &[1, 2][..]),
        (6, &[3, 4, 5]),
        (7, &[6]),
        (9, &[8]),
        (10, &[8]),
        (11, &[8]),
        (12, &[11]),
    ] {
        for (i, &from) in inputs.iter().enumerate() {
            sheet
                .connect(Pin::output(from, 0), Pin::input(key, i))
                .unwrap();
        }
    }
    let r = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(r.errors(), 0);
    for (k, v) in [(7, "oui"), (9, "-3"), (10, "-4"), (11, "-4"), (12, "-4")] {
        assert_eq!(r.entries[&k].as_deref().unwrap(), v);
    }
    sheet.nodes.get_mut(&1).unwrap().text = "2".into();
    let r = sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(r.entries[&7].as_deref().unwrap(), "non");
}

#[test]
fn grouping_preserves_fanout_multiple_outputs_and_undo_restores_the_original_wires() {
    let original = Sheet::example();
    let mut ed = Editor {
        sheet: original.clone(),
        ..Default::default()
    };
    ed.select(Some(Item::Node(2)));
    ed.mark(4);
    ed.encapsulate();
    let Some(Item::Node(key)) = ed.selection else {
        panic!()
    };
    let spec = ed.sheet.nodes[&key].spec();
    assert_eq!(spec.inputs.len(), 2);
    assert_eq!(spec.outputs.len(), 2);
    let r = ed.sheet.evaluate(&sample(), &mut |_, _| true).unwrap();
    assert_eq!(r.errors(), 0);
    assert_eq!(r.entries[&5].as_deref().unwrap(), "5");
    assert_eq!(r.entries[&3].as_deref().unwrap(), "02 03 04 05 06");
    let bytes = ed.sheet.encode(None).unwrap();
    assert_eq!(Sheet::decode(&bytes).unwrap(), ed.sheet);
    let group = ed.sheet.encode(Some(key)).unwrap();
    let inserted = Sheet::decode(&group).unwrap();
    assert_eq!(inserted.nodes[&1].group, ed.sheet.nodes[&key].group);
    ed.history(false);
    assert_eq!(ed.sheet, original);
}

#[test]
fn every_serializable_kind_retains_its_name_and_typed_ports() {
    for &kind in Kind::ALL {
        if kind == Kind::Group {
            continue;
        }
        let mut sheet = graph(&[kind]);
        if kind == Kind::Text {
            sheet.nodes.get_mut(&1).unwrap().text = "Étapes\tA\nB\\niveau\0".into();
        }
        let bytes = sheet.encode(None).unwrap();
        let other = Sheet::decode(&bytes).unwrap();
        assert_eq!(other.nodes[&1].kind, kind);
        if kind != Kind::Float {
            assert_eq!(other, sheet);
        }
    }
    for sheet in [
        Sheet::example(),
        Sheet::reversed_selection(),
        Sheet::accumulator(),
        Sheet::gallery(false),
    ] {
        assert_eq!(Sheet::decode(&sheet.encode(None).unwrap()).unwrap(), sheet);
    }
}

#[test]
fn conversions_keep_unsigned_bytes_signed_full_width_and_float_bits() {
    use Kind::*;
    let mut sheet = graph(&[
        Integer,
        Integer,
        IntegerBytes,
        BytesInteger,
        Float,
        FloatBytes,
        BytesFloat,
        Color,
        ShowInt,
        ShowBytes,
        Null,
    ]);
    for (key, t) in [(1, "-42"), (2, "16"), (5, "-1.25"), (8, "#2080FF42")] {
        sheet.nodes.get_mut(&key).unwrap().text = t.into();
    }
    for (from, i, to, j) in [
        (1, 0, 3, 0),
        (2, 0, 3, 1),
        (3, 0, 4, 0),
        (5, 0, 6, 0),
        (6, 0, 7, 0),
        (8, 1, 9, 0),
        (8, 4, 10, 0),
    ] {
        sheet
            .connect(Pin::output(from, i), Pin::input(to, j))
            .unwrap();
    }
    let run = |s: &Sheet| s.evaluate(&sample(), &mut |_, _| true).unwrap();
    let r = run(&sheet);
    assert_eq!(r.errors(), 0);
    for (k, v) in [
        (4, "-42"),
        (6, "00 00 00 00 00 00 F4 BF"),
        (7, "-1.25"),
        (9, "128"),
        (10, "20 80 FF 42"),
    ] {
        assert_eq!(r.entries[&k].as_deref().unwrap(), v);
    }
    sheet.nodes.get_mut(&2).unwrap().text = "1".into();
    assert_eq!(run(&sheet).entries[&4].as_deref().unwrap(), "214");
}

#[test]
fn hexnode_accepts_external_identifiers_and_rejects_bad_ports_and_incompatible_types() {
    use serde_json::json;
    let valid = json!({"nodes":{
        "21":{"name":"i","type":"hex.builtin.nodes.constants.int","pos":{"x":-81,"y":7},"id":21,"attrs":[25],"data":{"data":13}},
        "47":{"name":"v","type":"hex.builtin.nodes.display.int","pos":{"x":134,"y":7},"id":47,"attrs":[72],"data":null}
    },"links":{"91":{"id":91,"from":25,"to":72}}});
    let parse = |raw: &serde_json::Value| Sheet::decode(&serde_json::to_vec(raw).unwrap());
    let sheet = parse(&valid).unwrap();
    assert_eq!(
        sheet.evaluate(&sample(), &mut |_, _| true).unwrap().entries[&47]
            .as_deref()
            .unwrap(),
        "13"
    );
    for (pointer, value) in [
        ("/nodes/47/attrs", json!([25])),
        ("/nodes/21/type", json!("unknown")),
        ("/nodes/47/id", json!(43)),
        ("/nodes/47/attrs", json!([])),
        ("/links/91/from", json!(800)),
        ("/nodes/47/type", json!("hex.builtin.nodes.display.float")),
        ("/nodes/47/pos/x", json!(1.0e120)),
    ] {
        let mut broken = valid.clone();
        *broken.pointer_mut(pointer).unwrap() = value;
        assert!(parse(&broken).is_err(), "{pointer}");
    }
    assert!(Sheet::decode(&vec![0; (2 << 20) + 1]).is_err());
}

#[test]
fn expanding_the_exported_group_keeps_results_and_both_branches() {
    let original = Sheet::decode(include_bytes!(
        "../../../../examples/graphes/lecture-selection.hexnode"
    ))
    .unwrap();
    let flat = original.expanded().unwrap();
    let transferred = Sheet::decode(include_bytes!(
        "../../../../examples/graphes/lecture-imhex.hexnode"
    ))
    .unwrap();
    assert_eq!(flat, transferred);
    assert_eq!(flat.nodes.len(), 6);
    assert_eq!(flat.wires.len(), 5);
    assert!(
        flat.nodes
            .values()
            .all(|n| n.kind != Kind::Group && n.kind.boundary().is_none())
    );
    let run = |s: &Sheet| s.evaluate(&sample(), &mut |_, _| true).unwrap();
    let before = run(&original);
    let after = run(&Sheet::decode(&flat.encode(None).unwrap()).unwrap());
    assert_eq!(after.errors(), 0);
    for k in [3, 5] {
        assert_eq!(before.entries[&k], after.entries[&k]);
    }
    let reusable = Sheet::decode(include_bytes!(
        "../../../../examples/graphes/lecture.hexnode"
    ))
    .unwrap();
    assert_eq!(original.nodes[&2].group, reusable.nodes[&1].group);
}

#[test]
fn nested_direct_ports_expand_without_changing_their_types_or_touching_existing_files() {
    let mut group = graph(&[Kind::InInt, Kind::OutInt]);
    group.connect(Pin::output(1, 0), Pin::input(2, 0)).unwrap();
    for _ in 1..=4 {
        let mut next = graph(&[Kind::InInt, Kind::OutInt]);
        let key = next.insert_group(group, "Identité", [90., 80.]).unwrap();
        next.connect(Pin::output(1, 0), Pin::input(key, 0)).unwrap();
        next.connect(Pin::output(key, 0), Pin::input(2, 0)).unwrap();
        group = next;
    }
    assert!(
        Sheet::default()
            .insert_group(group.clone(), "Trop profond", [0., 0.])
            .is_err()
    );
    let flat = group.expanded().unwrap();
    assert_eq!(flat.nodes.len(), 2);
    assert_eq!(
        flat.wires,
        [Wire {
            from: Pin::output(1, 0),
            to: Pin::input(2, 0)
        }]
    );
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("essai.hexnode");
    group.write(&path, None).unwrap();
    assert!(flat.write(&path, None).is_err());
    assert_eq!(Sheet::read(&path).unwrap(), group);
}

#[test]
fn the_model_output_graph_tracks_reruns_and_only_exports_the_name() {
    use hexaforge_models::language::{self, EnvValue, Language, Request};
    let sheet = Sheet::decode(include_bytes!(
        "../../../../examples/graphes/sortie.hexnode"
    ))
    .unwrap();
    let code = include_str!("../../../../examples/models/parametres.hexpat");
    let source = Snapshot::bytes(include_bytes!("../../../../examples/models/series.bin").to_vec());
    let run = |n| {
        let mut request = Request::new(Language::Pattern, 0..source.len());
        std::sync::Arc::make_mut(&mut request.inputs).insert("nombre".into(), EnvValue::Integer(n));
        let report = language::evaluate(code, &source, request, &mut |_, _| true).unwrap();
        Input {
            source: source.clone(),
            selection: None,
            model: Some(report.into()),
            keys: Default::default(),
        }
    };
    let first = run(8);
    let next = run(4);
    assert!(first.matches(&first.clone()));
    assert!(!first.matches(&next));
    let mut missing = next.clone();
    missing.model = None;
    assert!(!next.matches(&missing));
    let errors = sheet.evaluate(&missing, &mut |_, _| true).unwrap();
    assert!(errors.entries[&1].as_ref().unwrap_err().contains("F5"));
    assert_eq!(errors.entries[&4].as_deref().unwrap(), "0");
    let display = |sheet: &Sheet, input: &Input| sheet.evaluate(input, &mut |_, _| true).unwrap();
    assert_eq!(
        display(&sheet, &first).entries[&3].as_deref().unwrap(),
        "16"
    );
    assert_eq!(
        display(&sheet, &next).entries[&6].as_deref().unwrap(),
        "01 00 00 00 10 68 15 8D"
    );
    let json: serde_json::Value = serde_json::from_slice(&sheet.encode(None).unwrap()).unwrap();
    assert_eq!(
        json["nodes"]["1"]["data"],
        serde_json::json!({"name":"longueur"})
    );
    let mut ed = Editor {
        sheet,
        ..Default::default()
    };
    ed.select(Some(Item::Node(1)));
    ed.mark(2);
    ed.encapsulate();
    assert!(ed.sheet.uses_model());
    assert_eq!(
        display(&ed.sheet, &next).entries[&3].as_deref().unwrap(),
        "8"
    );
    ed.history(false);
    ed.sheet.nodes.get_mut(&1).unwrap().text = "nombre".into();
    assert!(display(&ed.sheet, &next).entries[&1].is_err());
}
