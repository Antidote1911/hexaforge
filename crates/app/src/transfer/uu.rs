use crate::interface::tr;
use std::io;

pub fn encode(bytes: &[u8], out: &mut String) {
    fn symbol(b: u8) -> char {
        match b & 63 {
            0 => '`',
            v => (v + 32) as char,
        }
    }
    out.push(symbol(bytes.len() as u8));
    for chunk in bytes.chunks(3) {
        let a = chunk[0];
        let b = chunk.get(1).copied().unwrap_or(0);
        let c = chunk.get(2).copied().unwrap_or(0);
        out.extend([
            symbol(a >> 2),
            symbol((a << 4) | (b >> 4)),
            symbol((b << 2) | (c >> 6)),
            symbol(c),
        ]);
    }
}

pub fn decode(text: &str) -> io::Result<Vec<u8>> {
    let invalid = || io::Error::other(tr("Bloc UUencode invalide ou incomplet"));
    let mut lines = text.lines();
    let mut header = lines.next().ok_or_else(invalid)?.splitn(3, ' ');
    if header.next() != Some("begin")
        || !header
            .next()
            .is_some_and(|s| u32::from_str_radix(s, 8).is_ok())
        || header.next().is_none_or(str::is_empty)
    {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    for line in lines.by_ref() {
        let (&lead, values) = line.as_bytes().split_first().ok_or_else(invalid)?;
        if !(32..=96).contains(&lead) || values.iter().any(|b| !(32..=96).contains(b)) {
            return Err(invalid());
        }
        let n = ((lead - 32) & 63) as usize;
        if n > 45 || values.len() != n.div_ceil(3) * 4 {
            return Err(invalid());
        }
        if n == 0 {
            if lines.next() != Some("end") || lines.any(|l| !l.trim().is_empty()) {
                return Err(invalid());
            }
            return Ok(bytes);
        }
        let end = bytes.len() + n;
        for chunk in values.as_chunks::<4>().0 {
            let [a, b, c, d] = chunk.map(|v| (v - 32) & 63);
            bytes.extend([(a << 2) | (b >> 4), (b << 4) | (c >> 2), (c << 6) | d]);
        }
        bytes.truncate(end);
    }
    Err(invalid())
}
