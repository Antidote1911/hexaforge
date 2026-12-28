//! Recherche d’expressions et préparation de remplacements à largeur variable.
mod template;
mod wildcards;
use super::{Decoder, Encoding};
use crate::changes::Changes;
use hexaforge_core::language::tr;
use hexaforge_core::{Document, Snapshot};
use regex::bytes::RegexBuilder;
use std::{io, ops::Range, sync::Arc};
use template::Template;
pub use wildcards::expand as expand_wildcards;

pub const MAX_INPUT: u64 = 64 << 20;
pub const MAX_MATCHES: usize = 100_000;
const MAX_OUTPUT: usize = 64 << 20;
fn large_output() -> io::Error {
    io::Error::other(tr("Les remplacements dépassent 64 Mio"))
}
fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, tr("Opération annulée"))
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Request {
    pub pattern: String,
    pub limit: Option<usize>,
    pub wildcards: Option<u16>,
    pub replace: Option<String>,
    pub encoding: Option<Encoding>,
    pub ignore_case: bool,
    pub multiline: bool,
    pub dot_all: bool,
}
pub struct Hit {
    pub range: Range<u64>,
    pub before: String,
    pub after: String,
    replacement: Vec<u8>,
}
pub struct Plan {
    pub hits: Vec<Hit>,
    pub limited: bool,
    pub request: Request,
    source: Snapshot,
}
fn read_text(
    source: &Snapshot,
    range: Range<u64>,
    enc: Encoding,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<String> {
    let mut decoder = Decoder::new(source, range.clone(), enc)?;
    let len = range.end - range.start;
    let mut text = String::new();
    let mut next = range.start;
    while let Some(c) = decoder.character()? {
        if decoder.position() >= next {
            if !progress(decoder.position() - range.start, len * 2) {
                return Err(cancelled());
            }
            next = decoder.position().saturating_add(32 << 10);
        }
        text.push(c);
        if text.len() > MAX_INPUT as usize {
            return Err(io::Error::other(tr("Le texte décodé dépasse 64 Mio")));
        }
    }
    Ok(text)
}
pub fn literal(source: &Snapshot, range: Range<u64>, enc: Option<Encoding>) -> io::Result<String> {
    if range.is_empty() || range.end.saturating_sub(range.start) > 1 << 16 {
        return Err(io::Error::other(tr("Sélectionnez entre 1 octet et 64 Kio")));
    }
    if let Some(encoding) = enc {
        return Ok(
            regex::escape(&read_text(source, range, encoding, &mut |_, _| true)?)
                .replace('\n', r"\n")
                .replace('\r', r"\r")
                .replace('\t', r"\t")
                .replace('\0', r"\x00"),
        );
    }
    use std::fmt::Write;
    let mut out = String::new();
    for b in source.slice(range)? {
        let _ = write!(out, "\\x{b:02X}");
    }
    Ok(out)
}

fn preview(data: &[u8], unicode: bool) -> String {
    use std::fmt::Write;
    if data.is_empty() {
        return "∅".into();
    }
    let mut text = String::new();
    if unicode {
        let s = std::str::from_utf8(data).unwrap_or_default();
        let n = s.floor_char_boundary(96.min(s.len()));
        for c in s[..n].chars() {
            if c.is_control() {
                text.extend(c.escape_default());
            } else {
                text.push(c);
            }
        }
    } else {
        for b in data.iter().take(96) {
            if (32..=126).contains(b) {
                text.push(*b as char);
            } else {
                let _ = write!(text, "\\x{b:02X}");
            }
        }
    }
    if data.len() > 96 {
        text.push('…');
    }
    text
}
fn physical(s: &str, encoding: Encoding) -> u64 {
    match encoding {
        Encoding::Utf8 | Encoding::Ascii => s.len() as u64,
        Encoding::Latin1 | Encoding::Legacy(_) => s.chars().count() as u64,
        Encoding::Utf16Le | Encoding::Utf16Be => s.encode_utf16().count() as u64 * 2,
        Encoding::Utf32Le | Encoding::Utf32Be => s.chars().count() as u64 * 4,
    }
}
impl Request {
    pub fn scan(
        &self,
        source: Snapshot,
        range: Range<u64>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Plan> {
        if self.pattern.is_empty() {
            return Err(io::Error::other(tr("Saisissez une expression")));
        }
        if range.start > range.end
            || range.end > source.len()
            || range.end - range.start > MAX_INPUT
        {
            return Err(io::Error::other(tr(
                "Sélectionnez une plage d’au plus 64 Mio pour les expressions régulières",
            )));
        }
        if source.has_gaps()
            && source.mapped_ranges(range.clone())?.as_slice() != std::slice::from_ref(&range)
        {
            return Err(io::Error::other(tr(
                "Sélectionnez une seule plage continue",
            )));
        }
        let unicode = self.encoding.is_some();
        let expanded = self
            .wildcards
            .map(|limit| wildcards::expand(&self.pattern, limit))
            .transpose()?;
        let re = RegexBuilder::new(expanded.as_deref().unwrap_or(&self.pattern))
            .unicode(unicode)
            .case_insensitive(self.ignore_case)
            .multi_line(self.multiline)
            .dot_matches_new_line(self.dot_all)
            .size_limit(8 << 20)
            .build()
            .map_err(io::Error::other)?;
        let template = self
            .replace
            .as_ref()
            .map(|s| Template::parse(&re, s, unicode))
            .transpose()?;
        if !progress(0, 100) {
            return Err(cancelled());
        }
        let mut raw = Vec::new();
        let text = if let Some(enc) = self.encoding {
            Some((read_text(&source, range.clone(), enc, progress)?, enc))
        } else {
            raw = source.slice(range.clone())?;
            None
        };
        let data = text.as_ref().map_or(raw.as_slice(), |(s, _)| s.as_bytes());
        let mut output_size = 0;
        let mut hits = Vec::new();
        let mut limited = false;
        let mut prev = 0;
        let mut pos = range.start;
        // Certaines pages multioctets donnent plusieurs codes à un même
        // caractère. Les positions proviennent des octets lus à l'origine.
        let mut offsets = match self.encoding {
            Some(enc @ Encoding::Legacy(page)) if page.multibyte() => {
                Some(Decoder::new(&source, range.clone(), enc)?)
            }
            _ => None,
        };
        let len = data.len() as u64;
        for captures in re.captures_iter(data) {
            let found = captures.get(0).unwrap();
            let start = found.start();
            let end = found.end();
            if hits.len() % 256 == 0 && !progress(len + start as u64, len * 2) {
                return Err(cancelled());
            }
            if start == end
                && text
                    .as_ref()
                    .is_some_and(|(s, _)| !s.is_char_boundary(start))
            {
                continue;
            }
            if hits.len() >= self.limit.unwrap_or(MAX_MATCHES).clamp(1, MAX_MATCHES) {
                limited = true;
                break;
            }
            let span = if let Some((s, encoding)) = &text {
                if !s.is_char_boundary(start) || !s.is_char_boundary(end) {
                    return Err(io::Error::other(tr(
                        "L’expression divise un caractère. Utilisez le mode Octets.",
                    )));
                }
                let from = if let Some(reader) = &mut offsets {
                    for _ in s[prev..start].chars() {
                        reader.character()?;
                    }
                    let from = reader.position();
                    for _ in s[start..end].chars() {
                        reader.character()?;
                    }
                    pos = reader.position();
                    from
                } else {
                    let from = pos + physical(&s[prev..start], *encoding);
                    pos = from + physical(&s[start..end], *encoding);
                    from
                };
                prev = end;
                from..pos
            } else {
                range.start + start as u64..range.start + end as u64
            };
            let before = preview(found.as_bytes(), unicode);
            let mut after = String::new();
            let mut replacement = Vec::new();
            if let Some(template) = &template {
                let expanded = template.expand(&captures, unicode, MAX_OUTPUT - output_size)?;
                after = preview(&expanded, unicode);
                replacement = if let Some(enc) = self.encoding {
                    enc.bytes(std::str::from_utf8(&expanded).map_err(io::Error::other)?)?
                } else {
                    expanded
                };
                output_size += replacement.len();
                if output_size > MAX_OUTPUT {
                    return Err(large_output());
                }
            }
            hits.push(Hit {
                range: span,
                before,
                after,
                replacement,
            });
        }
        if !progress(100, 100) {
            return Err(cancelled());
        }
        Ok(Plan {
            hits,
            limited,
            request: self.clone(),
            source,
        })
    }
}

pub struct Prepared {
    original: Snapshot,
    range: Range<u64>,
    data: Snapshot,
    changes: Changes,
}
impl Plan {
    pub fn prepare(
        &self,
        one: Option<usize>,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Prepared> {
        self.prepare_where(one, |_| true, progress)
    }
    pub fn prepare_where(
        &self,
        one: Option<usize>,
        include: impl Fn(usize) -> bool,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> io::Result<Prepared> {
        if self.request.replace.is_none() || self.hits.is_empty() {
            return Err(io::Error::other(tr("Aucun remplacement préparé")));
        }
        if one.is_none() && self.limited {
            return Err(io::Error::other(tr(
                "Aperçu tronqué. Réduisez la plage de recherche.",
            )));
        }
        let hits: Vec<_> = self
            .hits
            .iter()
            .enumerate()
            .filter(|(i, _)| one.is_none_or(|id| *i == id) && include(*i))
            .map(|(_, hit)| hit)
            .collect();
        if hits.is_empty() {
            return Err(io::Error::other(tr("Aucune occurrence cochée")));
        }
        let range = hits[0].range.start..hits.last().unwrap().range.end;
        let mut data = Vec::new();
        let mut previous = range.start;
        let mut pairs = Vec::with_capacity(hits.len());
        for (i, h) in hits.iter().enumerate() {
            if i % 256 == 0 && !progress(i as u64, hits.len() as u64) {
                return Err(cancelled());
            }
            let saved = data.len();
            data.resize(saved + (h.range.start - previous) as usize, 0);
            self.source.read(previous, &mut data[saved..])?;
            let start = range
                .start
                .checked_add(data.len() as u64)
                .ok_or_else(large_output)?;
            data.extend_from_slice(&h.replacement);
            let end = range
                .start
                .checked_add(data.len() as u64)
                .ok_or_else(large_output)?;
            pairs.push((h.range.clone(), start..end));
            previous = h.range.end;
        }
        if !progress(100, 100) {
            return Err(cancelled());
        }
        Ok(Prepared {
            original: self.source.clone(),
            range,
            data: Snapshot::bytes(data),
            changes: Changes(pairs),
        })
    }
}
impl Prepared {
    pub fn apply(self, doc: &mut Document) -> io::Result<(usize, Range<u64>)> {
        if !doc.snapshot().same_root(&self.original) {
            return Err(io::Error::other(tr(
                "Le document a changé depuis la recherche",
            )));
        }
        let count = self.changes.0.len();
        let selected = self.changes.0[0].1.clone();
        doc.replace_mapped(
            self.range,
            self.data,
            tr("Expression régulière"),
            Some(Arc::new(self.changes)),
        )?;
        Ok((count, selected))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    fn request(pattern: &str, replace: &str, encoding: Option<Encoding>) -> Request {
        Request {
            pattern: pattern.into(),
            replace: Some(replace.into()),
            encoding,
            ..Default::default()
        }
    }
    fn scan(r: &Request, d: &Document) -> io::Result<Plan> {
        r.scan(d.snapshot().clone(), 0..d.len(), &mut |_, _| true)
    }
    fn run(d: &mut Document, p: &Plan, one: Option<usize>) -> io::Result<Range<u64>> {
        p.prepare(one, &mut |_, _| true)?.apply(d).map(|(_, r)| r)
    }
    #[test]
    fn legacy_multibyte_matches_and_replacement_use_physical_addresses() -> io::Result<()> {
        use hexaforge_core::charset::Page;
        for page in [Page::ShiftJis, Page::EucJp, Page::Big5, Page::Gbk] {
            let enc = Encoding::Legacy(page);
            let mut doc = Document::from_bytes(enc.bytes("文字X語Y語")?, Access::Resizable);
            let plan = scan(&request("語", "a", Some(enc)), &doc)?;
            assert_eq!(
                plan.hits
                    .iter()
                    .map(|h| h.range.clone())
                    .collect::<Vec<_>>(),
                [5..7, 8..10]
            );
            run(&mut doc, &plan, None)?;
            assert_eq!(doc.snapshot().slice(0..doc.len())?, enc.bytes("文字XaYa")?);
        }
        Ok(())
    }
    #[test]
    fn literal_and_bounded_wildcards_distinguish_bytes_from_characters() -> io::Result<()> {
        let d = Document::from_bytes(
            "id*?A; id*?abcZ; id*?abcdZ; id*?éZ".as_bytes().to_vec(),
            Access::Resizable,
        );
        let mut r = request(r"id\*\?*Z", "", None);
        r.wildcards = Some(3);
        let p = scan(&r, &d)?;
        assert_eq!(p.hits.len(), 2);
        assert_eq!(p.hits[0].before, "id*?abcZ");
        r.pattern = r"id\*\??Z".into();
        assert_eq!(scan(&r, &d)?.hits.len(), 0);
        r.encoding = Some(Encoding::Utf8);
        assert_eq!(scan(&r, &d)?.hits[0].before, "id*?éZ");
        r.pattern = literal(d.snapshot(), 0..5, r.encoding)?;
        assert_eq!(scan(&r, &d)?.hits[0].range, 0..5);
        r.pattern = r"\x69d\*\?A".into();
        assert_eq!(scan(&r, &d)?.hits[0].range, 0..5);
        r.pattern = r"\xB".into();
        assert!(scan(&r, &d).is_err());
        Ok(())
    }
    #[test]
    fn named_numbered_captures_case_and_offsets_for_all_unicode_widths() -> io::Result<()> {
        for encoding in [
            Encoding::Utf8,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
            Encoding::Utf32Le,
            Encoding::Utf32Be,
        ] {
            let original = "🌿 été=25, rue=7";
            let mut d = Document::from_bytes(encoding.bytes(original)?, Access::Resizable);
            let request = request(
                r"(?P<key>\p{L}+)=(\d+)",
                r"\U${key}\E [\2] $$",
                Some(encoding),
            );
            let plan = scan(&request, &d)?;
            assert_eq!(plan.hits.len(), 2);
            assert_eq!(
                plan.hits[0].range.start,
                encoding.bytes("🌿 ")?.len() as u64
            );
            assert_eq!(plan.hits[0].after, "ÉTÉ [25] $");
            assert_eq!(plan.hits[1].before, "rue=7");
            let r = run(&mut d, &plan, None)?;
            assert_eq!(d.snapshot().slice(r)?, encoding.bytes("ÉTÉ [25] $")?);
            assert_eq!(
                d.snapshot().slice(0..d.len())?,
                encoding.bytes("🌿 ÉTÉ [25] $, RUE [7] $")?
            );
            assert_eq!(d.history_len(), 2);
            d.undo().unwrap();
            assert_eq!(d.snapshot().slice(0..d.len())?, encoding.bytes(original)?);
        }
        Ok(())
    }
    #[test]
    fn binary_capture_escapes_literals_and_one_match_only() -> io::Result<()> {
        let mut d = Document::from_bytes(vec![0xff, 0x81, 1, 0xff, 0xFE, 2], Access::Resizable);
        let r = request(r"\xFF(.)", r"$1\x00", None);
        let p = scan(&r, &d)?;
        assert_eq!(p.hits.len(), 2);
        run(&mut d, &p, Some(1))?;
        assert_eq!(d.snapshot().slice(0..6)?, [255, 129, 1, 254, 0, 2]);
        assert!(run(&mut d, &p, None).is_err());
        assert_eq!(literal(d.snapshot(), 0..4, None)?, r"\xFF\x81\x01\xFE");
        Ok(())
    }
    #[test]
    fn case_control_optional_groups_and_physical_pins() -> io::Result<()> {
        let mut d = Document::from_bytes(b"XX-a,foo,XX-ab,end".to_vec(), Access::Resizable);
        d.pin(false, 6)?;
        d.pin(true, 16)?;
        let p = scan(
            &request(r"(XX)-(a)(b)?", r"\L$1\E\u$2$3", Some(Encoding::Utf8)),
            &d,
        )?;
        run(&mut d, &p, None)?;
        assert_eq!(d.snapshot().slice(0..d.len())?, b"xxA,foo,xxAb,end");
        assert_eq!(d.pins(), [Some(5), Some(14)]);
        d.undo().unwrap();
        assert_eq!(d.pins(), [Some(6), Some(16)]);
        Ok(())
    }
    #[test]
    fn zero_width_and_deletions_only_touch_character_boundaries() -> io::Result<()> {
        let mut d = Document::from_bytes("é\n東京".as_bytes().to_vec(), Access::Resizable);
        let mut r = request("^", "> ", Some(Encoding::Utf8));
        r.multiline = true;
        let p = scan(&r, &d)?;
        assert_eq!(p.hits.len(), 2);
        run(&mut d, &p, None)?;
        assert_eq!(d.snapshot().slice(0..d.len())?, "> é\n> 東京".as_bytes());
        let p = scan(&request("> ", "", Some(Encoding::Utf8)), &d)?;
        run(&mut d, &p, None)?;
        assert_eq!(d.snapshot().slice(0..d.len())?, "é\n東京".as_bytes());
        Ok(())
    }
    #[test]
    fn invalid_groups_encoding_cancellation_and_truncation_are_non_destructive() -> io::Result<()> {
        let d = Document::from_bytes(vec![b'a'; MAX_MATCHES + 1], Access::Resizable);
        for bad in [r"$2", r"${unknown}", r"${1", r"\x0", r"\Z"] {
            assert!(scan(&request("(a)", bad, None), &d).is_err());
        }
        let r = request("a", "", None);
        assert!(
            r.scan(d.snapshot().clone(), 0..d.len(), &mut |_, _| false)
                .is_err()
        );
        let p = scan(&r, &d)?;
        assert!(p.limited);
        assert!(p.prepare(None, &mut |_, _| true).is_err());
        assert!(!d.dirty());
        assert!(scan(&request("a", "Ω", Some(Encoding::Latin1)), &d).is_err());
        Ok(())
    }

    #[test]
    fn preview_filter_preserves_original_unchecked_hits_and_enforces_custom_limit() -> io::Result<()>
    {
        let mut doc = Document::from_bytes(b"x1 x2 x3".to_vec(), Access::Resizable);
        let mut r = request("x([0-9])", "y$1", Some(Encoding::Utf8));
        r.limit = Some(2);
        let partial = scan(&r, &doc)?;
        assert!(partial.limited);
        assert!(
            partial
                .prepare_where(None, |_| true, &mut |_, _| true)
                .is_err()
        );
        r.limit = None;
        let p = scan(&r, &doc)?;
        let ready = p.prepare_where(None, |i| i != 1, &mut |_, _| true)?;
        assert_eq!(ready.apply(&mut doc)?.0, 2);
        assert_eq!(doc.snapshot().slice(0..doc.len())?, b"y1 x2 y3");
        assert!(p.prepare_where(None, |_| false, &mut |_, _| true).is_err());
        Ok(())
    }
}
