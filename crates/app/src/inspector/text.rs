use super::{Row, raw};

fn scalar(bytes: &[u8], unit: usize, big: bool) -> Option<(char, usize)> {
    match unit {
        1 => {
            let n = match *bytes.first()? {
                0..=127 => 1,
                0xc2..=0xdf => 2,
                0xe0..=0xef => 3,
                0xf0..=0xf4 => 4,
                _ => return None,
            };
            Some((
                std::str::from_utf8(bytes.get(..n)?).ok()?.chars().next()?,
                n,
            ))
        }
        2 => {
            let v = raw(bytes, 2, big)? as u16;
            if (0xd800..=0xdbff).contains(&v) {
                let low = raw(&bytes[2..], 2, big)? as u16;
                Some((char::decode_utf16([v, low]).next()?.ok()?, 4))
            } else {
                Some((char::from_u32(v.into())?, 2))
            }
        }
        _ => Some((char::from_u32(raw(bytes, 4, big)? as u32)?, 4)),
    }
}
fn display(c: char) -> String {
    if c.is_control() {
        c.escape_default().to_string()
    } else {
        c.to_string()
    }
}
fn string(data: &[u8], unit: usize, big: bool) -> (Option<String>, usize) {
    let mut n = 0;
    let mut out = String::new();
    while n < data.len() {
        let Some((c, width)) = scalar(&data[n..], unit, big) else {
            break;
        };
        if c == '\0' {
            break;
        }
        out.push_str(&display(c));
        n += width;
    }
    ((!out.is_empty()).then_some(out), n)
}
pub fn rows(data: &[u8], label: &str) -> Vec<Row> {
    let ascii = data.first().filter(|b| b.is_ascii());
    let mut rows = vec![Row::new("ASCII", 1, ascii.map(|b| display((*b).into())))];
    let encodings = [
        ("UTF-8", 1, false),
        ("UTF-16 LE", 2, false),
        ("UTF-16 BE", 2, true),
        ("UTF-32 LE", 4, false),
        ("UTF-32 BE", 4, true),
    ];
    for (name, unit, big) in encodings {
        let first = scalar(data, unit, big);
        rows.push(Row::new(
            &format!("Car. {name}"),
            first.map_or(unit, |(_, width)| width),
            first.map(|(c, _)| format!("{} (U+{:04X})", display(c), c as u32)),
        ));
    }
    for (name, unit, big) in encodings {
        let (value, width) = string(data, unit, big);
        rows.push(Row::new(&format!("Texte {name}"), width, value));
    }
    let bytes = data.split(|b| *b == 0).next().unwrap_or_default();
    let decoded = encoding_rs::Encoding::for_label(label.trim().as_bytes())
        .and_then(|enc| enc.decode_without_bom_handling_and_without_replacement(bytes))
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().map(display).collect());
    rows.push(Row::new("Encodage", bytes.len(), decoded));
    rows
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_widths_invalid_pairs_and_label() {
        for big in [true, false] {
            let bytes: Vec<_> = "😃z\0X"
                .encode_utf16()
                .flat_map(|u| {
                    if big {
                        u.to_be_bytes()
                    } else {
                        u.to_le_bytes()
                    }
                })
                .collect();
            assert_eq!(scalar(&bytes, 2, big), Some(('😃', 4)));
            assert_eq!(string(&bytes, 2, big), (Some("😃z".into()), 6));
            assert!(scalar(&bytes[..3], 2, big).is_none());
            let cp = 0x1f603u32;
            let unit = if big {
                cp.to_be_bytes()
            } else {
                cp.to_le_bytes()
            };
            assert_eq!(scalar(&unit, 4, big), Some(('😃', 4)));
        }
        assert_eq!(scalar("é".as_bytes(), 1, false), Some(('é', 2)));
        assert!(scalar(&[0xff], 1, false).is_none());
        assert_eq!(
            rows(&[0x80], "windows-1252")
                .last()
                .unwrap()
                .value
                .as_deref(),
            Some("€")
        );
    }
}
