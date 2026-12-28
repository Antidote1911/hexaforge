use crate::interface::tr;
use crate::{Tab, addressing::Base};
use hexaforge_core::{
    Snapshot,
    checksum::{Algorithm, Crc, Extra, PROFILES, Sum},
};
use hexaforge_editor::number;
use serde::{Deserialize, Serialize};
use std::{io, ops::Range};

pub const NAMES: [&str; 21] = [
    "Somme 8",
    "Somme 16 LE",
    "Somme 16 BE",
    "Somme 32 LE",
    "Somme 32 BE",
    "Somme 64 LE",
    "Somme 64 BE",
    "CRC-16/ARC",
    "CRC-16/CCITT-FALSE",
    "CRC-32",
    "Adler-32",
    "MD2",
    "MD4",
    "MD5",
    "RIPEMD-160",
    "SHA-1",
    "SHA-256",
    "SHA-384",
    "SHA-512",
    "Tiger",
    "CRC personnalisé",
];
pub const CUSTOM: usize = NAMES.len() - 1;
pub const COUNT: usize = NAMES.len() + Extra::ALL.len();

// Preserve the original 21 positions (including custom CRC) on disk.
mod flags {
    use super::*;
    pub fn serialize<S: serde::Serializer>(
        values: &[bool; COUNT],
        out: S,
    ) -> Result<S::Ok, S::Error> {
        values.as_slice().serialize(out)
    }
    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        input: D,
    ) -> Result<[bool; COUNT], D::Error> {
        let values = Vec::<bool>::deserialize(input)?;
        if values.len() != NAMES.len() && values.len() != COUNT {
            return Err(serde::de::Error::custom(tr(
                "Nombre de calculs du profil incorrect",
            )));
        }
        let mut enabled = [false; COUNT];
        enabled[..values.len()].copy_from_slice(&values);
        Ok(enabled)
    }
}

pub fn extra_at(index: usize) -> Option<Extra> {
    Extra::ALL.get(index.checked_sub(NAMES.len())?).copied()
}
pub fn label(index: usize) -> &'static str {
    if let Some(extra) = extra_at(index) {
        extra.name()
    } else {
        tr(NAMES[index])
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scope {
    Document,
    Selection,
    Region,
    Text,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrcForm {
    pub width: u8,
    pub polynomial: String,
    pub initial: String,
    pub xor: String,
    pub reflect_in: bool,
    pub reflect_out: bool,
}
impl From<Crc> for CrcForm {
    fn from(p: Crc) -> Self {
        Self {
            width: p.width,
            polynomial: format!("0x{:X}", p.polynomial),
            initial: format!("0x{:X}", p.initial),
            xor: format!("0x{:X}", p.xor_out),
            reflect_in: p.reflect_in,
            reflect_out: p.reflect_out,
        }
    }
}
impl CrcForm {
    pub fn parse(&self) -> io::Result<Crc> {
        let c = Crc {
            width: self.width,
            polynomial: number(&self.polynomial)?,
            initial: number(&self.initial)?,
            xor_out: number(&self.xor)?,
            reflect_in: self.reflect_in,
            reflect_out: self.reflect_out,
        };
        c.validate()?;
        Ok(c)
    }
    pub fn name(&self) -> &'static str {
        self.parse()
            .ok()
            .and_then(|c| PROFILES.iter().find(|(_, p)| *p == c))
            .map_or(tr("CRC personnalisé"), |p| p.0)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    #[serde(with = "flags")]
    pub enabled: [bool; COUNT],
    pub seed: String,
    pub precision: u8,
    pub start_value: String,
    pub fold: bool,
    pub crc: CrcForm,
    pub scope: Scope,
    pub start: String,
    pub end: String,
    pub exclude: String,
}
impl Default for Profile {
    fn default() -> Self {
        let mut enabled = [false; COUNT];
        for i in [0, 9, 10, 13, 16] {
            enabled[i] = true;
        }
        Self {
            enabled,
            seed: "0".into(),
            precision: 64,
            start_value: "0".into(),
            fold: false,
            crc: PROFILES[11].1.into(),
            scope: Scope::Document,
            start: String::new(),
            end: String::new(),
            exclude: String::new(),
        }
    }
}
pub struct Input {
    pub source: Snapshot,
    pub range: Range<u64>,
    pub excluded: Vec<Range<u64>>,
}
impl Profile {
    pub fn name(&self, index: usize) -> &'static str {
        if index == CUSTOM {
            self.crc.name()
        } else {
            label(index)
        }
    }
    pub fn indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.enabled
            .iter()
            .enumerate()
            .filter_map(|(i, &on)| on.then_some(i))
    }
    pub fn uses(&self, kind: fn(Extra) -> bool) -> bool {
        self.indices().filter_map(extra_at).any(kind)
    }
    pub fn seed_value(&self) -> io::Result<u64> {
        if self.uses(Extra::seeded) {
            number(&self.seed)
        } else {
            Ok(0)
        }
    }
    pub fn algorithms(&self) -> io::Result<Vec<Algorithm>> {
        self.indices()
            .map(|i| {
                Ok(match i {
                    0..=6 => Algorithm::Sum(Sum {
                        input_bits: 8 << i.div_ceil(2),
                        big: i > 0 && i % 2 == 0,
                        output_bits: self.precision,
                        initial: number(&self.start_value)?,
                        fold: self.fold,
                    }),
                    7 => Algorithm::Crc(Crc::ARC),
                    8 => Algorithm::Crc(Crc::CCITT),
                    9 => Algorithm::Crc(Crc::ISO),
                    10 => Algorithm::Adler32,
                    11 => Algorithm::Md2,
                    12 => Algorithm::Md4,
                    13 => Algorithm::Md5,
                    14 => Algorithm::Ripemd160,
                    15 => Algorithm::Sha1,
                    16 => Algorithm::Sha256,
                    17 => Algorithm::Sha384,
                    18 => Algorithm::Sha512,
                    19 => Algorithm::Tiger,
                    CUSTOM => Algorithm::Crc(self.crc.parse()?),
                    _ => Algorithm::Extra(extra_at(i).expect("fixed catalogue index")),
                })
            })
            .collect()
    }
    pub fn input(&self, t: &Tab, text: &str) -> io::Result<Input> {
        let (source, base, cursor) = if self.scope == Scope::Text {
            (Snapshot::bytes(text.as_bytes().to_vec()), Base(0), 0)
        } else {
            (t.doc.snapshot().clone(), t.base, t.cursor.pos)
        };
        let len = source.len();
        let inclusive = |a: &str, b: &str| -> io::Result<Range<u64>> {
            let begin = base.parse(a, cursor, len)?;
            let end = base.parse(b, cursor, len)?;
            if begin > end || end >= len {
                return Err(io::Error::other(tr("Plage inversée ou hors des données")));
            }
            Ok(begin..end + 1)
        };
        let range = match self.scope {
            Scope::Document | Scope::Text => 0..len,
            Scope::Region => inclusive(&self.start, &self.end)?,
            Scope::Selection => t
                .cursor
                .selection(len)
                .ok_or_else(|| io::Error::other(tr("Aucune sélection active")))?,
        };
        let mut excluded = Vec::new();
        if !self.exclude.trim().is_empty() {
            for field in self.exclude.split(',') {
                let (a, b) = field.split_once("..").unwrap_or((field, field));
                excluded.push(inclusive(a, b)?);
            }
        }
        Ok(Input {
            source,
            range,
            excluded,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_profiles_keep_their_order_and_never_enable_new_calculations() {
        let v = serde_json::json!({"enabled":vec![true;21]});
        let p: Profile = serde_json::from_value(v).unwrap();
        assert_eq!(p.indices().collect::<Vec<_>>(), (0..21).collect::<Vec<_>>());
        assert_eq!(p.algorithms().unwrap()[19], Algorithm::Tiger);
        assert!(!p.uses(Extra::hmac));
        assert!(serde_json::from_str::<Profile>(r#"{"enabled":[true]}"#).is_err());
    }
    #[test]
    fn addresses_are_inclusive_and_support_base_and_raw_offsets() {
        let mut t = Tab::default();
        t.doc.replace(0..0, vec![42; 16], "Exemple").unwrap();
        t.base = Base(0xff00);
        let mut p = Profile {
            scope: Scope::Region,
            start: "0xff02".into(),
            end: "@13".into(),
            exclude: "@3..0xff05,0xff0a".into(),
            ..Default::default()
        };
        let r = p.input(&t, "").unwrap();
        assert_eq!(r.range, 2..14);
        assert_eq!(r.excluded, [3..6, 10..11]);
        p.end = "@16".into();
        assert!(p.input(&t, "").is_err());
        p.scope = Scope::Text;
        p.exclude = "0..1".into();
        let r = p.input(&t, "école").unwrap();
        assert_eq!(r.range, 0..6);
        assert_eq!(r.excluded[0], 0..2);
    }
    #[test]
    fn saved_configuration_recovers_all_algorithms_and_parameters() {
        let p = Profile {
            enabled: [true; COUNT],
            precision: 32,
            fold: true,
            crc: Crc::ARC.into(),
            ..Default::default()
        };
        let json = serde_json::to_string(&p).unwrap();
        let q: Profile = serde_json::from_str(&json).unwrap();
        let algos = q.algorithms().unwrap();
        assert_eq!(algos.len(), COUNT);
        assert_eq!(
            algos[6],
            Algorithm::Sum(Sum {
                input_bits: 64,
                output_bits: 32,
                initial: 0,
                fold: true,
                big: true
            })
        );
        assert_eq!(algos[CUSTOM], Algorithm::Crc(Crc::ARC));
    }
}
