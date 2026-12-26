use super::*;
struct Sample;
impl Data for Sample {
    fn columns(&self) -> &'static [Column] {
        const COLUMNS: [Column; 3] = [
            Column::new("Adresse", 100., Format::Address),
            Column::new("Octets", 80., Format::Decimal),
            Column::new("Aperçu", 100., Format::Text),
        ];
        &COLUMNS
    }
    fn len(&self) -> usize {
        3
    }
    fn get(&self, row: usize, column: usize) -> Value<'_> {
        match column {
            0 => Value::Integer([35, 10, 11][row]),
            1 => Value::Integer([13, 5, 13][row]),
            _ => Value::Text(["a, b", "deux\nlignes", "café"][row]),
        }
    }
}
#[test]
fn selection_uses_visual_coordinates_after_sort_and_column_changes() -> io::Result<()> {
    let mut t = Table::default();
    t.set_sort(0, false);
    t.setup(&Sample);
    assert_eq!(t.sorted, [1, 2, 0]);
    t.mode = Mode::Cells;
    t.order.swap(0, 2);
    t.styles[0].visible = false;
    t.styles[1].format = Format::Hex;
    t.current = Some(Point { row: 2, column: 1 });
    t.anchor = Some(Point { row: 0, column: 2 });
    let text = |which| String::from_utf8(t.encode(&Sample, which, false).unwrap()).unwrap();
    assert_eq!(text(CopyPart::Selected), "café\t0xD\na, b\t0xD");
    assert_eq!(text(CopyPart::Cell), "0xD");
    assert_eq!(text(CopyPart::Row), "café\t0xD");
    assert_eq!(text(CopyPart::Column), "0x5\n0xD\n0xD");
    assert_eq!(
        text(CopyPart::All),
        "deux\nlignes\t0x5\ncafé\t0xD\na, b\t0xD"
    );
    t.set_sort(1, true);
    t.setup(&Sample);
    assert_eq!(t.sorted, [0, 2, 1]);
    assert_eq!(t.selected(), Some(2));
    Ok(())
}
#[test]
fn csv_preserves_quoted_fields_column_order_and_refuses_overwrite() -> io::Result<()> {
    let mut t = Table::default();
    t.setup(&Sample);
    t.order.swap(0, 2);
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("export.csv");
    t.export(&Sample, &path)?;
    assert!(t.export(&Sample, &path).is_err());
    let mut parser = csv::Reader::from_path(&path)?;
    assert_eq!(
        parser.headers()?.iter().collect::<Vec<_>>(),
        ["Aperçu", "Octets", "Adresse"]
    );
    let rows = parser.records().collect::<Result<Vec<_>, _>>()?;
    assert_eq!(rows.len(), 3);
    assert_eq!(&rows[0][0], "a, b");
    assert_eq!(&rows[1][0], "deux\nlignes");
    assert_eq!(&rows[2][2], "0x0000000B");
    Ok(())
}
#[test]
fn hidden_active_cell_falls_back_to_first_visible_and_refresh_resets_anchor() {
    let mut t = Table::default();
    t.setup(&Sample);
    t.reveal(2);
    t.styles[0].visible = false;
    t.setup(&Sample);
    assert_eq!(t.current, Some(Point { row: 2, column: 1 }));
    t.invalidate();
    assert!(t.selected().is_none());
    assert!(t.encode(&Sample, CopyPart::Selected, false).is_err());
    t.setup(&Sample);
    assert_eq!(t.visible(), [1, 2]);
}
