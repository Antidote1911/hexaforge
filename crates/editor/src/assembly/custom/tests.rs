use super::*;
use crate::assembly::{Plan, Target};
use hexaforge_core::Snapshot;
use serde_json::json;

const JSON: &[u8] = include_bytes!("../../../../../examples/instructions/station.json");
const BYTES: &[u8] = include_bytes!("../../../../../examples/instructions/station.bin");

#[test]
fn first_match_order_unknown_bytes_ranges_and_export() -> io::Result<()> {
    let mut definition = JSON.to_vec();
    let spec = Description::parse(&definition)?;
    definition.fill(0);
    assert_eq!(spec.name(), "Station 8");
    assert_eq!(spec.count(), 5);
    let mut bytes = BYTES.to_vec();
    bytes.extend([0x19, 0x41]);
    let source = Snapshot::bytes(bytes);
    let mut plan = Plan {
        range: 0..source.len(),
        image: 0,
        load: 0,
        target: Target::default(),
        custom: Some(spec.clone()),
    };
    let mut reader = plan.reader(&source)?;
    let page = reader.page(0)?;
    assert_eq!(page.rows[1].text, "MESURE air, 215 dixièmes");
    assert_eq!(page.rows[2].text, "MESURE eau, 168 dixièmes");
    assert_eq!(page.rows[5].text, "REPRISE 0x0001");
    assert_eq!(page.rows[5].destination, Some(1));
    assert_eq!(page.bytes(&page.rows[5]), &[0x80, 1]);
    assert!(page.rows[7..].iter().all(|r| r.data));
    let mut output = Vec::new();
    assert_eq!(reader.export(&mut output, &mut |_, _| true)?, 9);
    let text = String::from_utf8(output).unwrap();
    assert!(text.starts_with("; Station 8\n"));
    assert!(page.rows.iter().all(|r| text.contains(&r.text)));
    plan.range = 1..2;
    assert_eq!(plan.reader(&source)?.page(1)?.rows[0].text, ".byte 0x40");
    Ok(())
}

#[test]
fn named_bits_join_in_wire_order_and_destination_respects_load() -> io::Result<()> {
    let spec = Description::parse(br#"{"name":"Sample","opcodes":[
        {"mnemonic":"CH","mask":"10AA'11AA","format":"{A:04b}, {{v}} {A:02x}","metadata":[{"type":"jump","data":{"destination":"offset + A * 2"}}]},
        {"mnemonic":"DB","mask":"XXXXXXXX","format":"{X}","metadata":[{"type":"data","data":{"value":"X"}}]}
    ]}"#)?;
    let row = spec.decode(&[0b1010_1111], 8, 0x110)?.unwrap();
    assert_eq!(row.text, "CH 1011, {v} 0b");
    assert_eq!(row.destination, Some(0x126));
    assert!(spec.decode(&[4], 0, 1)?.unwrap().data);
    assert!(
        spec.decode(&[0b1010_1111], 0, u64::MAX)?
            .unwrap()
            .destination
            .is_none()
    );
    Ok(())
}

#[test]
fn failures_name_the_property_and_do_not_accept_unsupported_rules() {
    for (key, value) in [
        ("mnemonic", json!("")),
        ("mask", json!("1")),
        ("mask", json!("1010*101")),
        ("mask", json!("A".repeat(72))),
        ("format", json!("{Z}")),
        ("format", json!("{D:085X}")),
        ("format", json!("{D:unknown}")),
        ("format", json!("{X")),
        ("format", json!("{canal[D]}")),
        ("format", json!("{other[C]}")),
        ("format", json!("{C + :02X}")),
        ("if", json!("setting")),
        ("sizeof", json!("n")),
        ("metadata", json!([{"type":"bad"}])),
    ] {
        let mut v: Value = serde_json::from_slice(JSON).unwrap();
        v["opcodes"][1][key] = value;
        let error = Description::parse(&serde_json::to_vec(&v).unwrap())
            .unwrap_err()
            .to_string();
        assert!(error.contains(&format!("opcodes[1].{key}")), "{error}");
    }
    for key in ["prefixes", "includes", "settings", "options", "unknown"] {
        let mut v: Value = serde_json::from_slice(JSON).unwrap();
        v[key] = json!(["demo"]);
        assert!(
            Description::parse(&serde_json::to_vec(&v).unwrap())
                .unwrap_err()
                .to_string()
                .contains(key)
        );
    }
    assert!(Description::parse(&vec![0; LIMIT + 1]).is_err());
}

#[test]
#[ignore = "utilise les deux descriptions JSON du dépôt local ImHex"]
fn imhex_examples() -> io::Result<()> {
    let dir = std::path::PathBuf::from(std::env::var_os("HEXAFORGE_TEST_SPECS").unwrap());
    let intel = Description::load(&dir.join("8051/base.json"))?;
    assert_eq!(intel.count(), 114);
    assert_eq!(intel.decode(&[0], 0, 0)?.unwrap().text, "NOP");
    assert_eq!(
        intel.decode(&[0x74, 0x2a], 0, 0)?.unwrap().text,
        "MOV A, #0x2A"
    );
    assert_eq!(
        intel.decode(&[0x02, 0x12, 0x34], 0, 0)?.unwrap().text,
        "LJMP #0x1234"
    );
    let e = Description::load(&dir.join("x86/base.json")).unwrap_err();
    assert!(e.to_string().contains("opcodes[0].mnemonic"), "{e}");
    Ok(())
}
