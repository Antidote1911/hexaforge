use super::*;
use crate::interface::tr;
use hexaforge_editor::inspector::time::{datetime, dos_date, dos_time, filetime, ole};

const DATE: &str = "%Y-%m-%d %H:%M:%S%.f";
const UTC: &str = "%Y-%m-%d %H:%M:%S%.f UTC";

fn unix(v: i64, units: i64) -> Option<String> {
    let seconds = v.div_euclid(units);
    let nanos = v.rem_euclid(units) * (1_000_000_000 / units);
    datetime(seconds, nanos as u32, UTC)
}

fn rows(bytes: &[u8], big: bool) -> Vec<(&'static str, Option<String>)> {
    let mut b = [0; 8];
    if !matches!(bytes.len(), 2 | 4 | 8) {
        return Vec::new();
    }
    b[..bytes.len()].copy_from_slice(bytes);
    if big {
        b[..bytes.len()].reverse();
    }
    let raw = u64::from_le_bytes(b);
    match bytes.len() {
        2 => vec![
            (tr("Date DOS"), dos_date(raw as u16)),
            (tr("Heure DOS"), dos_time(raw as u16)),
        ],
        4 => vec![
            ("Unix · Int32 · s", unix(raw as i32 as i64, 1)),
            ("Unix · UInt32 · s", unix(raw as i64, 1)),
            (
                "DOS · FAT",
                dos_date((raw >> 16) as u16)
                    .zip(dos_time(raw as u16))
                    .map(|(d, t)| format!("{d} {t}")),
            ),
        ],
        _ => vec![
            ("Unix · Int64 · s", unix(raw as i64, 1)),
            ("Unix · Int64 · ms", unix(raw as i64, 1000)),
            ("Unix · Int64 · µs", unix(raw as i64, 1_000_000)),
            ("Unix · Int64 · ns", unix(raw as i64, 1_000_000_000)),
            ("Windows FILETIME", filetime(raw, UTC)),
            ("OLE Automation", ole(f64::from_bits(raw), DATE)),
        ],
    }
}

pub(super) fn draw(ui: &mut Ui, source: &Snapshot, range: &Range<u64>, big: &mut bool) {
    if !matches!(range.end - range.start, 2 | 4 | 8) {
        ui.colored_label(
            colors().warning,
            tr("Sélectionnez un champ de 2, 4 ou 8 octets pour lire un horodatage."),
        );
        return;
    }
    let bytes = match source.slice(range.clone()) {
        Ok(b) => b,
        Err(e) => {
            ui.colored_label(colors().warning, e.to_string());
            return;
        }
    };
    ui.horizontal_wrapped(|ui| {
        order(ui, big);
        ui.label(mono(
            bytes
                .iter()
                .map(|b| format!("{b:02X}"))
                .collect::<Vec<_>>()
                .join(" "),
            colors().accent,
        ));
    });
    ui.separator();
    ScrollArea::both().id_salt("timestamps").show(ui, |ui| {
        Grid::new("date-rows")
            .striped(true)
            .min_col_width(150.)
            .spacing([16., 9.])
            .show(ui, |ui| {
                for (name, value) in rows(&bytes, *big) {
                    ui.label(tr(name));
                    if let Some(text) = value {
                        ui.label(mono(text, colors().value));
                    } else {
                        ui.label(small(tr("Hors limites")));
                    }
                    ui.end_row();
                }
            });
        ui.add_space(12.);
        ui.label(small(tr(
            "Les formats DOS et OLE ne précisent pas le fuseau horaire.",
        )));
    });
}

#[test]
fn negative_fractional_timestamps_and_both_byte_orders() {
    assert_eq!(
        unix(-1, 1000).as_deref(),
        Some("1969-12-31 23:59:59.999 UTC")
    );
    let v = 1_700_000_000_125_i64;
    let values = rows(&v.to_be_bytes(), true);
    assert_eq!(values, rows(&v.to_le_bytes(), false));
    assert_eq!(values[1].1.as_deref(), Some("2023-11-14 22:13:20.125 UTC"));
    assert_eq!(
        rows(&u32::MAX.to_le_bytes(), false)[0].1.as_deref(),
        Some("1969-12-31 23:59:59 UTC")
    );
    assert_eq!(
        rows(&116444736000000000u64.to_le_bytes(), false)[4]
            .1
            .as_deref(),
        Some("1970-01-01 00:00:00 UTC")
    );
    assert!(rows(&[1, 2, 3], false).is_empty());
}
