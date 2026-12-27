use super::*;
use crate::{
    graph::{data::Sheet, eval::Input},
    transfer::format::Format,
};
use hexaforge_core::Snapshot;
use std::sync::Arc;

#[test]
fn seven_modes_at_three_key_lengths_match_independently_generated_messages() {
    let vectors: &[(&str, &str)] = include!("vectors.rs");
    assert_eq!(vectors.len(), 21);
    for &(label, encoded) in vectors {
        let config = Config::read(label).unwrap();
        let key: Vec<u8> = (0..(config.bits / 8) as u8).collect();
        let iv: Vec<u8> = (0..16).collect();
        let ciphertext = Format::Hex.decode(encoded).unwrap();
        let mut args: [&[u8]; 5] = [&[], &[], &ciphertext, &[], &[]];
        if matches!(config.mode, Gcm | Ccm) {
            (args[2], args[3]) = ciphertext.split_at(ciphertext.len() - 16);
            args[usize::from(config.mode == Ccm)] = &iv[..12];
            args[4] = b"entete";
            for field in [2, 3, 4] {
                let mut invalid = args;
                let mut changed = args[field].to_vec();
                changed[0] ^= 1;
                invalid[field] = &changed;
                assert!(config.decrypt(&key, invalid).is_err(), "{label}");
            }
        } else if config.mode != Ecb {
            args[0] = &iv;
        }
        let expected: &[u8] = if matches!(config.mode, Ecb | Cbc) {
            b"HexaForge AES 01"
        } else {
            b"HexaForge AES 01; flux de taille impaire."
        };
        assert_eq!(config.decrypt(&key, args).unwrap(), expected, "{label}");
        assert!(config.decrypt(&key[1..], args).is_err(), "{label}");
    }
}

#[test]
fn invalid_sizes_and_mismatched_metadata_are_rejected_without_panics() {
    for mode in Mode::ALL {
        let c = Config { mode, bits: 128 };
        let key = [0; 16];
        assert!(c.decrypt(&key, [&[]; 5]).is_err());
        assert!(c.decrypt(&key, [&[1], &[], &[2], &[], &[]]).is_err());
    }
    let c = Config {
        mode: Ccm,
        bits: 128,
    };
    assert!(
        c.decrypt(&[0; 16], [&[], &[0; 13], &vec![0; 65536], &[0; 16], &[]])
            .is_err()
    );
    let c = Config {
        mode: Gcm,
        bits: 128,
    };
    assert!(
        c.decrypt(&[0; 16], [&[0; 12], &[], &[0; 4], &[0; 15], &[]])
            .is_err()
    );
    let c = Config {
        mode: Cbc,
        bits: 128,
    };
    assert!(
        c.decrypt(&[0; 16], [&[0; 16], &[], &[0; 17], &[], &[]])
            .is_err()
    );
    assert!(
        c.decrypt(&[0; 16], [&[0; 16], &[], &[0; 16], &[0; 16], &[]])
            .is_err()
    );
}

const SAMPLE: &[u8] = include_bytes!("../../../../../examples/graphes/aes-gcm.hexnode");

#[test]
fn the_demo_graph_needs_a_local_key_and_does_not_store_it_or_its_output() {
    let sheet = Sheet::decode(SAMPLE).unwrap();
    let mut input = Input {
        source: Snapshot::bytes(vec![]),
        selection: None,
        model: None,
        keys: Default::default(),
    };
    let run = |input: &Input| sheet.evaluate(input, &mut |_, _| true).unwrap();
    let missing = run(&input);
    assert!(missing.entries[&4].as_ref().unwrap_err().contains("AES"));
    assert!(missing.entries[&5].is_err());
    Arc::make_mut(&mut input.keys).insert(4, Arc::new(Zeroizing::new(vec![170; 16])));
    let ok = run(&input);
    assert_eq!(ok.entries[&5].as_deref().unwrap(), "HexaForge OK");
    let raw = String::from_utf8(sheet.encode(None).unwrap()).unwrap();
    assert!(!raw.contains("HexaForge OK"));
    assert!(!raw.to_lowercase().contains(&"aa".repeat(16)));
    assert_eq!(sheet, Sheet::decode(raw.as_bytes()).unwrap());
    let mut other = input.clone();
    Arc::make_mut(&mut other.keys).insert(4, Arc::new(Zeroizing::new(vec![171; 16])));
    assert!(!input.matches(&other));
    let failed = run(&other);
    assert!(failed.entries[&4].is_err() && failed.entries[&5].is_err());
    assert!(failed.overlays.is_empty());
}

#[test]
fn linked_keys_and_unsupported_configurations_do_not_enter_graph_history() {
    let doc: serde_json::Value = serde_json::from_slice(SAMPLE).unwrap();
    let mut key = doc.clone();
    key["links"]["1"]["to"] = 4.into();
    assert!(
        Sheet::decode(&serde_json::to_vec(&key).unwrap())
            .unwrap_err()
            .contains("AES")
    );
    for field in ["mode", "key_length"] {
        let mut invalid = doc.clone();
        invalid["nodes"]["4"]["data"]["data"][field] = 99.into();
        assert!(Sheet::decode(&serde_json::to_vec(&invalid).unwrap()).is_err());
    }
}
