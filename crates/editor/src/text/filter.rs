//! Filtrage sans réencodage des lignes conservées.
use super::{Decoder, Encoding, PAGE};
use crate::changes::Changes;
use hexaforge_core::language::tr;
use hexaforge_core::{Document, Snapshot};
use std::{io, ops::Range, sync::Arc};

const MAX_BLOCKS: usize = 100_000;

pub struct Filtered {
    original: Snapshot,
    scope: Range<u64>,
    replacement: Snapshot,
    changes: Changes,
    count: u64,
}

impl Filtered {
    pub fn prepare(
        original: Snapshot,
        mut scope: Range<u64>,
        encoding: Encoding,
        delete_matching: bool,
        mut intersects: impl FnMut(Range<u64>) -> bool,
        mut progress: impl FnMut(u64, u64) -> bool,
    ) -> io::Result<Self> {
        if scope.start >= scope.end || scope.end > original.len() || original.has_gaps() {
            return Err(io::Error::other(tr(
                "Choisissez une plage de texte continue",
            )));
        }
        let bom = encoding.bom();
        if scope.start == 0
            && scope.end >= bom.len() as u64
            && original.slice(0..bom.len() as u64)? == bom
        {
            scope.start = bom.len() as u64;
        }
        let mut reader = Decoder::new(&original, scope.clone(), encoding)?;
        let mut line = scope.start;
        let mut keep_from = line;
        let mut out = Snapshot::default();
        let mut changes = Changes(Vec::new());
        let mut count = 0;
        let mut finish = |end: u64| -> io::Result<()> {
            if end > line && intersects(line..end) == delete_matching {
                count += 1;
                if line == keep_from
                    && let Some((old, _)) = changes.0.last_mut()
                {
                    old.end = end;
                } else {
                    if changes.0.len() >= MAX_BLOCKS {
                        return Err(io::Error::other(tr(
                            "Plus de 100 000 blocs de lignes à supprimer",
                        )));
                    }
                    out = out.concat(&original.subrange(keep_from..line)?)?;
                    let offset = scope.start + out.len();
                    changes.0.push((line..end, offset..offset));
                }
                keep_from = end;
            }
            line = end;
            Ok(())
        };
        let mut cr = false;
        let mut check = scope.start;
        loop {
            let at = reader.position();
            if at >= check || at == scope.end {
                if !progress(at - scope.start, scope.end - scope.start) {
                    return Err(io::Error::new(
                        io::ErrorKind::Interrupted,
                        tr("Filtrage annulé"),
                    ));
                }
                check = at.saturating_add(PAGE as u64);
            }
            let ch = reader.character()?;
            if cr && ch != Some('\n') {
                finish(at)?;
            }
            match ch {
                None => {
                    finish(at)?;
                    break;
                }
                Some('\n' | '\u{85}') => finish(reader.position())?,
                _ => {}
            }
            cr = ch == Some('\r');
        }
        out = out.concat(&original.subrange(keep_from..scope.end)?)?;
        Ok(Self {
            original,
            scope,
            replacement: out,
            changes,
            count,
        })
    }

    pub fn apply(self, doc: &mut Document) -> io::Result<(u64, Option<u64>)> {
        if !doc.snapshot().same_root(&self.original) {
            return Err(io::Error::other(tr(
                "Le document a changé pendant le filtrage",
            )));
        }
        let Some((_, first)) = self.changes.0.first() else {
            return Ok((0, None));
        };
        let at = first.start;
        doc.replace_mapped(
            self.scope,
            self.replacement,
            tr("Filtrer les lignes"),
            Some(Arc::new(self.changes)),
        )?;
        Ok((self.count, Some(at)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Access;
    #[test]
    fn both_filters_preserve_the_bom_terminators_and_undo() -> io::Result<()> {
        for enc in [Encoding::Utf8, Encoding::Utf16Le, Encoding::Utf32Be] {
            for delete_matching in [true, false] {
                let data = |text: &str| -> io::Result<Vec<u8>> {
                    let mut b = enc.bom().to_vec();
                    b.extend(enc.bytes(text)?);
                    Ok(b)
                };
                let bytes = data("été\r\nchat\ra\u{85}ok\nfin")?;
                let mut d = Document::from_bytes(bytes.clone(), Access::Resizable);
                let from = data("été\r\nch")?.len() as u64;
                let to = data("été\r\nchat\ra")?.len() as u64;
                let plan = Filtered::prepare(
                    d.snapshot().clone(),
                    0..d.len(),
                    enc,
                    delete_matching,
                    |r| r.start < to && r.end > from,
                    |_, _| true,
                )?;
                let (count, _) = plan.apply(&mut d)?;
                assert_eq!(count, if delete_matching { 2 } else { 3 });
                let text = if delete_matching {
                    "été\r\nok\nfin"
                } else {
                    "chat\ra\u{85}"
                };
                assert_eq!(d.snapshot().slice(0..d.len())?, data(text)?);
                d.undo().unwrap();
                assert_eq!(d.snapshot().slice(0..d.len())?, bytes);
            }
        }
        Ok(())
    }

    #[test]
    fn selection_is_a_hard_boundary_and_a_stale_plan_cannot_commit() -> io::Result<()> {
        let mut d = Document::from_bytes(b"keep aa\nbb\ncc end".to_vec(), Access::Resizable);
        let prepare = || {
            Filtered::prepare(
                d.snapshot().clone(),
                5..13,
                Encoding::Utf8,
                true,
                |r| r.start == 5 || r.end == 13,
                |_, _| true,
            )
        };
        let (one, two) = (prepare()?, prepare()?);
        assert_eq!(one.apply(&mut d)?, (2, Some(5)));
        assert_eq!(d.snapshot().slice(0..d.len())?, b"keep bb\n end");
        assert!(two.apply(&mut d).is_err());
        Ok(())
    }

    #[test]
    fn invalid_encoding_and_cancellation_leave_the_source_intact() {
        let input = Snapshot::bytes(vec![0x61, 0x0D, 0xFF]);
        for cancel in [false, true] {
            let result = Filtered::prepare(
                input.clone(),
                0..3,
                Encoding::Utf8,
                true,
                |_| true,
                |_, _| !cancel,
            );
            assert_eq!(
                result.err().unwrap().kind(),
                if cancel {
                    io::ErrorKind::Interrupted
                } else {
                    io::ErrorKind::InvalidData
                }
            );
        }
    }
}
