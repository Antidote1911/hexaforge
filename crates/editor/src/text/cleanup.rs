use super::{Decoder, Encoding, Ending};
use crate::{
    Cursor,
    changes::Changes,
    lines::{Index, Layout},
};
use hexaforge_core::language::tr;
use hexaforge_core::{Document, PositionMap, Snapshot};
use std::{io, sync::Arc};

#[derive(Default, Clone, Copy)]
pub struct Cleanup {
    pub trim: bool,
    pub final_break: bool,
    pub ending: Ending,
}
fn separator(ending: Ending) -> &'static str {
    match ending {
        Ending::CrLf => "\r\n",
        Ending::Cr => "\r",
        Ending::Nel => "\u{85}",
        _ => "\n",
    }
}
impl Cleanup {
    pub fn enabled(self) -> bool {
        self.trim || self.final_break || self.ending != Ending::Keep
    }
    /// The caller sets the size budget for an interactive source document.
    pub fn apply(
        self,
        doc: &mut Document,
        cursor: &mut Cursor,
        encoding: Encoding,
        limit: u64,
    ) -> io::Result<bool> {
        if !self.enabled() || doc.is_empty() {
            return Ok(false);
        }
        let len = doc.len();
        if len > limit {
            return Err(io::Error::other(tr(
                "Nettoyage du code limité à la taille maximale des modèles. Désactivez-le pour enregistrer ce fichier.",
            )));
        }
        let source = doc.snapshot();
        let mut reader = Decoder::new(source, 0..len, encoding)?;
        while reader.character()?.is_some() {}
        let idx = Index::build(
            source,
            Layout {
                words: false,
                encoding,
                tab: 4,
                columns: 4096,
            },
            &mut |_, _| true,
        )?;
        let bytes = source.slice(0..len)?;
        let ending = if self.ending == Ending::Keep {
            idx.preferred()
        } else {
            self.ending
        };
        let replacement = encoding.bytes(separator(ending))?;
        let mut changes = Vec::new();
        let mut data = Vec::with_capacity(bytes.len());
        let mut keep_from = 0;
        let mut content = idx.start;
        let mut line_start = idx.start;
        idx.visit(0, idx.rows, |row| {
            if let Some(g) = row.cells.iter().rfind(|g| !matches!(g.c, ' ' | '\t')) {
                content = g.end;
            }
            if row.ending == Ending::Keep && row.index + 1 < idx.rows {
                return Ok(());
            }
            let start = if self.trim { content } else { row.content_end };
            let before = &bytes[start as usize..row.end as usize];
            let after = if row.ending == Ending::Keep {
                if self.final_break && start > line_start {
                    &replacement[..]
                } else {
                    &[]
                }
            } else if self.ending == Ending::Keep {
                &bytes[row.content_end as usize..row.end as usize]
            } else {
                &replacement
            };
            if before != after {
                data.extend_from_slice(&bytes[keep_from..start as usize]);
                let new_start = data.len() as u64;
                data.extend_from_slice(after);
                changes.push((start..row.end, new_start..data.len() as u64));
                keep_from = row.end as usize;
            }
            content = row.end;
            line_start = row.end;
            Ok(())
        })?;
        if changes.is_empty() {
            return Ok(false);
        }
        data.extend_from_slice(&bytes[keep_from..]);
        let map = Arc::new(Changes(changes));
        doc.replace_mapped(
            0..len,
            Snapshot::bytes(data),
            tr("Nettoyage du modèle"),
            Some(map.clone()),
        )?;
        let anchor = cursor
            .anchor
            .map(|i| map.translate(i, false).min(doc.len()));
        cursor.go(map.translate(cursor.pos, false), false, doc.len());
        cursor.anchor = anchor;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    #[test]
    fn mixed_endings_bom_content_and_pins_roundtrip() -> io::Result<()> {
        let prefs = Cleanup {
            trim: true,
            final_break: true,
            ending: Ending::CrLf,
        };
        for enc in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf32Be] {
            let original = enc.bytes("\u{feff}début   \r\nX\t\nfin  ")?;
            let mut doc = Document::from_bytes(original.clone(), Access::Resizable);
            let mut cursor = Cursor::default();
            let at = enc.bytes("\u{feff}début   \r\n")?.len() as u64;
            cursor.go(at, false, doc.len());
            doc.pin(false, at)?;
            assert!(prefs.apply(&mut doc, &mut cursor, enc, 1 << 20)?);
            let new_at = enc.bytes("\u{feff}début\r\n")?.len() as u64;
            assert_eq!(cursor.pos, new_at);
            assert_eq!(doc.pins()[0], Some(new_at));
            assert_eq!(
                doc.snapshot().slice(0..doc.len())?,
                enc.bytes("\u{feff}début\r\nX\r\nfin\r\n")?
            );
            assert!(!prefs.apply(&mut doc, &mut cursor, enc, 1 << 20)?);
            doc.undo().unwrap();
            assert_eq!(doc.snapshot().slice(0..doc.len())?, original);
            assert_eq!(doc.pins()[0], Some(at));
        }
        Ok(())
    }
    #[test]
    fn long_lines_are_trimmed_only_at_logical_breaks_and_invalid_input_is_untouched()
    -> io::Result<()> {
        let prefs = Cleanup {
            trim: true,
            final_break: true,
            ending: Ending::Keep,
        };
        let prefix = " ".repeat(8200);
        let mut doc = Document::from_bytes(
            format!("{prefix}a    \nb{prefix}").into_bytes(),
            Access::Resizable,
        );
        prefs.apply(&mut doc, &mut Cursor::default(), Encoding::Utf8, 1 << 20)?;
        assert_eq!(
            doc.snapshot().slice(0..doc.len())?,
            format!("{prefix}a\nb\n").as_bytes()
        );
        let mut doc = Document::from_bytes(vec![0xff, 32, 13], Access::Resizable);
        assert!(
            prefs
                .apply(&mut doc, &mut Cursor::default(), Encoding::Utf8, 1 << 20)
                .is_err()
        );
        assert_eq!(doc.history_len(), 1);
        Ok(())
    }
}
