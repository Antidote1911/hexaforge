//! 010 uses zero-based coordinates and measures lengths in bytes. Use the same
//! decoder and tab stops as the editor, grouping all wrapped rows of a line.
use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::{
    lines::{Index, Row},
    text::Decoder,
};

fn logical(idx: &Index, line: i128) -> std::io::Result<Option<(u64, Row)>> {
    let Some(n) = u64::try_from(line).ok().filter(|&n| n < idx.lines) else {
        return Ok(None);
    };
    let start = idx.line(n + 1)?.start;
    let end = if n + 1 < idx.lines {
        idx.line(n + 2)?.start
    } else {
        idx.source.len()
    };
    let last = idx.locate(end.saturating_sub(1).max(start))?;
    Ok(Some((start, last)))
}

impl Engine<'_, '_> {
    fn line_index(&mut self, at: Place) -> Result<Option<Arc<Index>>> {
        let Some(mut layout) = self.request.editor.text else {
            return Ok(None);
        };
        if let Some((source, index)) = &self.text_index
            && source.same_root(&self.source)
        {
            return Ok(Some(index.clone()));
        }
        let source = self
            .source
            .subrange(self.request.range.clone())
            .map_err(|e| Error::new(at.line, e.to_string()))?;
        layout.columns = 4096;
        let mut failure = None;
        let built = Index::build(&source, layout, &mut |pos, _| {
            // Each progress notification allocates one sparse anchor.
            match self
                .budget
                .check(at.line, pos)
                .and_then(|_| self.budget.charge(at.line, 128))
            {
                Ok(()) => true,
                Err(e) => {
                    failure = Some(e);
                    false
                }
            }
        });
        if let Some(err) = failure {
            return Err(err);
        }
        let index = Arc::new(built.map_err(|e| Error::new(at.line, e.to_string()))?);
        self.text_index = Some((self.source.clone(), index.clone()));
        Ok(Some(index))
    }

    pub(super) fn text_query(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let invalid = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let err = |e: std::io::Error| Error::new(at.line, e.to_string());
        match (name, args.len()) {
            ("TextGetNumLines", 0)
            | ("TextGetLineSize", 1 | 2)
            | ("TextColumnToAddress", 2)
            | ("TextAddressToColumn" | "TextAddressToLine" | "TextLineToAddress", 1) => {}
            _ => return Err(invalid()),
        }
        let first = match args.first() {
            Some(e) => self.calculate(e, parent, at)?,
            None => 0,
        };
        let second = match args.get(1) {
            Some(e) => self.calculate(e, parent, at)?,
            None => 1,
        };
        let Some(idx) = self.line_index(at)? else {
            return Ok(-1);
        };
        Ok(match name {
            "TextGetNumLines" => idx.lines as i128,
            "TextAddressToLine" | "TextAddressToColumn" => {
                let Some(pos) = u64::try_from(first)
                    .ok()
                    .filter(|&p| p >= idx.start && p < idx.source.len())
                else {
                    return Ok(-1);
                };
                let row = idx.locate(pos).map_err(err)?;
                if name == "TextAddressToLine" {
                    (row.number - 1) as i128
                } else {
                    (row.column + row.column_at(pos)) as i128
                }
            }
            "TextLineToAddress" => {
                let Some(n) = u64::try_from(first).ok().filter(|&n| n < idx.lines) else {
                    return Ok(-1);
                };
                idx.line(n + 1).map_err(err)?.start as i128
            }
            "TextGetLineSize" | "TextColumnToAddress" => {
                let Some((start, last)) = logical(&idx, first).map_err(err)? else {
                    return Ok(-1);
                };
                if name == "TextGetLineSize" {
                    let end = if second != 0 {
                        last.end
                    } else {
                        last.content_end
                    };
                    (end - start) as i128
                } else {
                    let Ok(col) = u64::try_from(second) else {
                        return Ok(-1);
                    };
                    if col >= last.column + last.width {
                        last.cells.last().map_or(start, |g| g.begin) as i128
                    } else {
                        idx.address(first as u64 + 1, col + 1).map_err(err)? as i128
                    }
                }
            }
            _ => return Err(invalid()),
        })
    }

    pub(super) fn text_write(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<()> {
        let [buffer, row, options @ ..] = args else {
            return Err(Error::new(at.line, tr("Tampon et ligne attendus")));
        };
        let wide = name == "TextWriteLineW";
        let units = self.string_value(buffer, parent, at)?;
        if units.wide != wide {
            return Err(Error::new(
                at.line,
                tr("Largeur de caractère incompatible avec le tampon"),
            ));
        }
        let line = self.calculate(row, parent, at)?;
        let include = match options {
            [] => true,
            [v] => self.calculate(v, parent, at)? != 0,
            _ => {
                return Err(Error::new(
                    at.line,
                    tr("Un seul indicateur de fin de ligne attendu"),
                ));
            }
        };
        let Some(idx) = self.line_index(at)? else {
            return Err(Error::new(
                at.line,
                tr("Une vue texte est nécessaire pour écrire une ligne"),
            ));
        };
        let err = |e: std::io::Error| Error::new(at.line, e.to_string());
        let Some((start, last)) = logical(&idx, line).map_err(err)? else {
            return Err(Error::new(at.line, tr("Ligne de texte absente")));
        };
        let data = &units.data[..units.len()];
        let end = if include { last.end } else { last.content_end };
        let lf = data
            .iter()
            .position(|u| matches!(u, 10 | 13))
            .unwrap_or(data.len());
        let valid = if include {
            matches!(&data[lf..], [10] | [13] | [13, 10])
        } else {
            lf == data.len()
        };
        if !valid {
            return Err(Error::new(
                at.line,
                tr("Fin de ligne absente ou incompatible avec includeLinefeeds"),
            ));
        }
        let bytes = if wide {
            let s = String::from_utf16(data)
                .map_err(|_| Error::new(at.line, tr("Chaîne UTF-16 invalide")))?;
            idx.layout.encoding.bytes(&s).map_err(err)?
        } else {
            use hexaforge_editor::text::Encoding::*;
            if matches!(idx.layout.encoding, Utf16Le | Utf16Be | Utf32Le | Utf32Be) {
                return Err(Error::new(
                    at.line,
                    tr("Utilisez TextWriteLineW avec cet encodage"),
                ));
            }
            data.iter().map(|&v| v as u8).collect()
        };
        let pos = self.request.range.start + start;
        self.script_replace(Place { pos, ..at }, end - start, bytes)
    }

    pub(super) fn text_read(
        &mut self,
        line: i128,
        max: usize,
        include: bool,
        wide: bool,
        at: Place,
    ) -> Result<Units> {
        let mut out = Units {
            wide,
            data: Vec::new(),
        };
        let err = |e: std::io::Error| Error::new(at.line, e.to_string());
        let Some(idx) = self.line_index(at)? else {
            return Ok(out);
        };
        let Some((start, last)) = logical(&idx, line).map_err(err)? else {
            return Ok(out);
        };
        let end = if include { last.end } else { last.content_end };
        let limit = self.budget.limits.value_bytes.min(65536) / out.width();
        let excess = || Error::new(at.line, tr("Ligne trop longue pour le tampon du modèle"));
        if wide {
            let mut reader =
                Decoder::new(&idx.source, start..end, idx.layout.encoding).map_err(err)?;
            while out.data.len() < max {
                let Some(c) = reader.display_char().map_err(err)? else {
                    break;
                };
                let n = out.data.len() + c.len_utf16();
                if n > max {
                    break;
                }
                if n > limit {
                    return Err(excess());
                }
                out.data.extend_from_slice(c.encode_utf16(&mut [0; 2]));
            }
        } else {
            let len = (end - start).min(max as u64);
            if len > limit as u64 {
                return Err(excess());
            }
            let raw = idx.source.slice(start..start + len).map_err(err)?;
            out.data.extend(raw.into_iter().map(u16::from));
        }
        Ok(out)
    }
}
