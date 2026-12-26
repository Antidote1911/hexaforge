use hexaforge_core::{Access, Document};
use hexaforge_models::{Model, Report};

fn bmp() -> Vec<u8> {
    let mut b = vec![0; 58];
    b[..2].copy_from_slice(b"BM");
    b[2] = 58;
    b[10] = 54;
    b[14] = 40;
    b[18] = 1;
    b[22] = 1;
    b[26] = 1;
    b[28] = 24;
    b
}
fn wave() -> Vec<u8> {
    let mut bytes =
        b"RIFF\x32\x00\x00\x00WAVEJUNK\x01\x00\x00\x00x\x00fmt \x10\x00\x00\x00".to_vec();
    for field in [1u16, 1, 8000, 0, 16000, 0, 2, 16] {
        bytes.extend(field.to_le_bytes());
    }
    bytes.extend(b"data\x04\x00\x00\x00\x00\x01\x00\x02");
    bytes
}
fn zip() -> Vec<u8> {
    let mut b = vec![0; 30 + 1 + 46 + 1 + 22];
    b[..4].copy_from_slice(b"PK\x03\x04");
    b[26] = 1;
    b[30] = b'a';
    b[31..35].copy_from_slice(b"PK\x01\x02");
    b[31 + 28] = 1;
    b[77] = b'a';
    b[78..82].copy_from_slice(b"PK\x05\x06");
    b[86] = 1;
    b[88] = 1;
    b[90] = 47;
    b[94] = 31;
    b
}

#[test]
fn bmp_is_relative_to_scope_but_fields_use_file_offsets() {
    let mut bytes = vec![5; 123];
    bytes.extend(bmp());
    let mut doc = Document::from_bytes(bytes, Access::Resizable);
    let read = |doc: &Document| Report::read(doc, Model::Auto, 123..181).unwrap();
    let report = read(&doc);
    let width = report.root.at(142).unwrap();
    assert_eq!(width.path, "BMP.DIB.Largeur");
    assert_eq!(width.range, 141..145);
    assert_eq!(width.bits(), 1128..1160);
    assert_eq!(width.value, "1");
    assert_eq!(report.root.at(180).unwrap().name, "Pixels");
    let change = width.kind.unwrap().encode("512", 4, false).unwrap();
    doc.replace(width.range.clone(), change, "Field").unwrap();
    assert_ne!(doc.revision(), report.revision);
    assert_eq!(read(&doc).root.at(141).unwrap().value, "512");
    doc.undo();
    assert_eq!(doc.revision(), report.revision);
    assert_eq!(doc.snapshot().slice(123..181).unwrap(), bmp());
}

#[test]
fn wave_padding_and_nested_fields() {
    let doc = Document::from_bytes(wave(), Access::Resizable);
    let report = Report::read(&doc, Model::Auto, 0..doc.len()).unwrap();
    assert_eq!(report.model, Model::Wave);
    assert_eq!(report.root.at(21).unwrap().name, "Alignement");
    assert_eq!(report.root.at(35).unwrap().value, "8000");
    assert_eq!(report.root.at(57).unwrap().name, "Données");
    assert!(report.root.at(58).is_none());
}
#[test]
fn zip_reads_the_directory_and_local_header() {
    let doc = Document::from_bytes(zip(), Access::Resizable);
    let report = Report::read(&doc, Model::Auto, 0..doc.len()).unwrap();
    assert_eq!(report.model, Model::Zip);
    assert_eq!(report.root.at(30).unwrap().value, "a");
    assert_eq!(report.root.at(55).unwrap().name, "Répertoire central");
    assert_eq!(report.root.at(88).unwrap().name, "Entrées");
}
#[test]
fn malformed_headers_never_read_past_the_scope() {
    for bytes in [bmp(), wave(), zip()] {
        let d = Document::from_bytes(bytes.clone(), Access::Resizable);
        for n in 0..d.len() {
            if let Ok(r) = Report::read(&d, Model::Auto, 0..n) {
                assert!(r.root.children.iter().all(|f| f.range.end <= n));
            }
        }
        for i in 0..bytes.len() {
            let mut changed = bytes.clone();
            changed[i] = 255;
            let d = Document::from_bytes(changed, Access::Resizable);
            let _ = Report::read(&d, Model::Auto, 0..d.len());
        }
    }
}
