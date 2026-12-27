//! Correspondances littérales sur les seuls segments visibles de la vue texte.
use super::Decoder;
use crate::lines::{Index, Row};
use regex::{Regex, RegexBuilder};
use std::{io, ops::Range, sync::Arc};

const MAX_SELECTION: u64 = 1024;

#[derive(Default)]
pub struct Occurrences {
    search: Option<Search>,
}
struct Search {
    index: Arc<Index>,
    selection: Range<u64>,
    case: bool,
    word: bool,
    needle: Option<(Regex, u64)>,
    visible: Vec<Range<u64>>,
    matches: Vec<Range<u64>>,
}
fn compile(idx: &Index, selection: Range<u64>, case: bool, word: bool) -> Option<(Regex, u64)> {
    let mut reader = Decoder::new(&idx.source, selection, idx.layout.encoding).ok()?;
    let mut value = String::new();
    while let Some(c) = reader.character().ok()? {
        if matches!(c, '\r' | '\n' | '\u{85}') {
            return None;
        }
        value.push(c);
    }
    if value.trim().is_empty() {
        return None;
    }
    let literal = regex::escape(&value);
    let pattern = if word {
        format!(r"\b{literal}\b")
    } else {
        literal
    };
    let re = RegexBuilder::new(&pattern)
        .case_insensitive(!case)
        .build()
        .ok()?;
    Some((re, value.chars().count() as u64))
}
impl Occurrences {
    pub fn on_page(
        &mut self,
        idx: &Arc<Index>,
        selection: Option<Range<u64>>,
        page: &[Row],
        columns: Range<u64>,
        case: bool,
        word: bool,
    ) -> io::Result<&[Range<u64>]> {
        let Some(selection) =
            selection.filter(|r| !r.is_empty() && r.end - r.start <= MAX_SELECTION)
        else {
            self.search = None;
            return Ok(&[]);
        };
        if !self.search.as_ref().is_some_and(|s| {
            Arc::ptr_eq(idx, &s.index)
                && s.selection == selection
                && s.case == case
                && s.word == word
        }) {
            self.search = Some(Search {
                index: Arc::clone(idx),
                needle: compile(idx, selection.clone(), case, word),
                selection,
                case,
                word,
                visible: vec![],
                matches: vec![],
            });
        }
        let search = self.search.as_mut().unwrap();
        let Some((re, length)) = &search.needle else {
            return Ok(&[]);
        };
        let mut visible: Vec<Range<u64>> = vec![];
        let mut last_end = None;
        for row in page {
            let from = row.byte_at(columns.start);
            let to = row
                .cells
                .get(row.cells.partition_point(|g| g.col < columns.end))
                .map_or(row.content_end, |g| g.begin);
            if from >= to {
                continue;
            }
            if let Some(last) = visible.last_mut()
                && last_end == Some(from)
            {
                last.end = to;
            } else {
                visible.push(from..to);
            }
            last_end = Some(if to == row.content_end { row.end } else { to });
        }
        if visible != search.visible {
            let mut matches = Vec::new();
            for span in &visible {
                // Jusqu'à quatre octets par caractère et une frontière de chaque côté.
                let margin = 4 * (length + 1);
                let start = if span.start <= idx.start + margin {
                    idx.start
                } else {
                    idx.locate(span.start - margin)?.floor(span.start - margin)
                };
                let end = span.end.saturating_add(margin).min(idx.source.len());
                let mut rd = Decoder::new(&idx.source, start..end, idx.layout.encoding)?;
                let mut offsets = vec![start];
                let mut text = String::new();
                while let Some(c) = rd.display_char()? {
                    text.push(c);
                    offsets.resize(text.len() + 1, rd.position());
                }
                for found in re.find_iter(&text) {
                    let range = offsets[found.start()]..offsets[found.end()];
                    if range.end > span.start
                        && range.start < span.end
                        && range != search.selection
                        && matches.last() != Some(&range)
                    {
                        matches.push(range);
                    }
                }
            }
            search.matches = matches;
            search.visible = visible;
        }
        Ok(&search.matches)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{lines::Layout, text::Encoding};
    use hexaforge_core::Snapshot;
    fn index(text: &str, encoding: Encoding, columns: u64) -> io::Result<Arc<Index>> {
        let source = Snapshot::bytes(encoding.bytes(text)?);
        Ok(Arc::new(Index::build(
            &source,
            Layout {
                words: false,
                encoding,
                columns,
                tab: 4,
            },
            &mut |_, _| true,
        )?))
    }
    #[test]
    fn unicode_whole_words_case_and_encoding() -> io::Result<()> {
        let idx = index("Été été ÉTÉ été2 été_ été", Encoding::Utf16Be, 12)?;
        let rows = idx.page(0, 20)?;
        let mut matches = Occurrences::default();
        assert!(
            matches
                .on_page(&idx, Some(0..6), &rows, 0..80, true, true)?
                .is_empty()
        );
        assert_eq!(
            matches.on_page(&idx, Some(0..6), &rows, 0..80, false, true)?,
            [8..14, 16..22, 44..50]
        );
        assert_eq!(
            matches.on_page(&idx, Some(0..6), &rows, 0..80, false, false)?,
            [8..14, 16..22, 24..30, 34..40, 44..50]
        );
        assert!(
            matches
                .on_page(&idx, None, &rows, 0..80, false, false)?
                .is_empty()
        );
        Ok(())
    }
    #[test]
    fn matches_across_visual_breaks_and_offscreen_word_boundaries() -> io::Result<()> {
        let idx = index("alpha\n123456 alpha alphaX alpha\nalpha", Encoding::Utf8, 8)?;
        let mut cache = Occurrences::default();
        let hit = Some(0..5);
        let rows = idx.page(2, 1)?;
        let visible = cache.on_page(&idx, hit.clone(), &rows, 0..8, true, true)?;
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0], 13..18);
        let rows = idx.page(0, 30)?;
        assert_eq!(
            cache.on_page(&idx, hit.clone(), &rows, 0..8, true, true)?,
            [13..18, 26..31, 32..37]
        );
        assert!(
            cache
                .on_page(&idx, Some(0..6), &rows, 0..8, true, false)?
                .is_empty()
        );
        assert!(
            cache
                .on_page(&idx, Some(0..1200), &rows, 0..80, true, true)?
                .is_empty()
        );
        let next = index("alpha\nother", Encoding::Utf8, 8)?;
        assert!(
            cache
                .on_page(&next, hit, &next.page(0, 2)?, 0..8, true, true)?
                .is_empty()
        );
        Ok(())
    }
    #[test]
    fn literal_punctuation_horizontal_scroll_and_hidden_rows() -> io::Result<()> {
        let idx = index("a.b aXb a.b a.b\na.b\na.b", Encoding::Utf8, 64)?;
        let mut rows = idx.page(0, 3)?;
        let mut cache = Occurrences::default();
        rows.remove(1);
        assert_eq!(
            cache.on_page(&idx, Some(0..3), &rows, 0..12, true, false)?,
            [8..11, 20..23]
        );
        let hits = cache.on_page(&idx, Some(0..3), &rows, 13..16, true, false)?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0], 12..15);
        assert!(
            cache
                .on_page(&idx, Some(3..4), &rows, 0..12, true, false)?
                .is_empty()
        );
        Ok(())
    }
}
