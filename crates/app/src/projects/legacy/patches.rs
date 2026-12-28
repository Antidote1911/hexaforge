use super::{Progress, check};
use crate::interface::say;
use crate::interface::tr;
use serde::{
    Deserialize, Deserializer,
    de::{Error, MapAccess, Visitor},
};
use std::{
    collections::BTreeMap,
    fs::OpenOptions,
    io::{self, Seek, SeekFrom, Write},
    path::Path,
};

#[derive(Deserialize)]
struct Changes {
    #[serde(deserialize_with = "unique_addresses")]
    patches: BTreeMap<String, serde_json::Value>,
}

// Refuse ambiguous address lists instead of silently choosing the last value.
fn unique_addresses<'de, D: Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, serde_json::Value>, D::Error> {
    struct Addresses;
    impl<'de> Visitor<'de> for Addresses {
        type Value = BTreeMap<String, serde_json::Value>;
        fn expecting(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
            out.write_str(tr("une table d’adresses uniques"))
        }
        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut values = BTreeMap::new();
            while let Some((address, value)) = map.next_entry()? {
                if values.insert(address, value).is_some() {
                    return Err(A::Error::custom(tr("adresse de correctif en double")));
                }
            }
            Ok(values)
        }
    }
    d.deserialize_map(Addresses)
}

// ImHex stores absolute decimal addresses. Do not shift out-of-range edits onto valid bytes.
pub(super) fn apply(
    bytes: &[u8],
    base: u64,
    copy: &Path,
    progress: Progress<'_>,
) -> io::Result<(String, bool)> {
    if bytes.len() > 2 << 20 {
        return Ok((
            tr("Correctifs non appliqués · liste supérieure à 2 Mio").into(),
            true,
        ));
    }
    let Ok(changes) = serde_json::from_slice::<Changes>(bytes) else {
        return Ok((tr("Correctifs non appliqués · liste invalide").into(), true));
    };
    let mut file = OpenOptions::new().write(true).open(copy)?;
    let len = file.metadata()?.len();
    let mut valid = BTreeMap::new();
    let mut ignored = 0;
    let mut examples = vec![];
    for (key, value) in changes.patches {
        let address = key.parse::<u64>().ok().filter(|a| a.to_string() == key);
        let offset = address
            .and_then(|a| a.checked_sub(base))
            .filter(|&off| off < len);
        let byte = value.as_u64().and_then(|b| u8::try_from(b).ok());
        if let (Some(off), Some(b)) = (offset, byte) {
            valid.insert(off, b);
        } else {
            ignored += 1;
            if examples.len() < 3 {
                examples.push(address.map_or_else(
                    || tr("adresse invalide").to_string(),
                    |a| format!("0x{a:X}"),
                ));
            }
        }
    }
    let count = valid.len();
    let mut out = io::BufWriter::new(&mut file);
    let mut next = 0;
    for (i, (off, b)) in valid.into_iter().enumerate() {
        if i % 1024 == 0 {
            check(progress, i as u64, count as u64)?;
        }
        if off != next {
            out.seek(SeekFrom::Start(off))?;
        }
        out.write_all(&[b])?;
        next = off + 1;
    }
    out.flush()?;
    out.get_ref().sync_all()?;
    let mut label = say!("Correctifs appliqués · {count}" => "Patches applied · {count}");
    if ignored != 0 {
        label.push_str(&say!(
            "    Non repris · {ignored} ({})" => "    Skipped · {ignored} ({})",
            examples.join(", ")
        ));
    }
    Ok((label, ignored != 0))
}
