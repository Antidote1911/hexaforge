//! The model can exchange bytes between ten private slots. There is no
//! connection to the desktop clipboard, including for slot zero.
use super::*;
use crate::language::string::Units;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::text::{Decoder, Encoding};

#[derive(Default)]
pub(in super::super) struct Clipboard {
    index: usize,
    entries: [Option<(Snapshot, Encoding)>; 10],
}

impl Engine<'_, '_> {
    fn clipboard(&mut self) -> &mut Clipboard {
        self.clipboard.get_or_insert_with(Default::default)
    }

    pub(super) fn clipboard_text(&mut self, at: Place) -> Result<Units> {
        let clip = self.clipboard();
        let Some((source, encoding)) = clip.entries[clip.index].clone() else {
            return Ok(Units::default());
        };
        self.budget.charge(at.line, source.len() as usize * 4)?;
        let mut reader = Decoder::new(&source, 0..source.len(), encoding)
            .map_err(|e| Error::new(at.line, e.to_string()))?;
        let mut text = String::new();
        loop {
            match reader.character() {
                Ok(None | Some('\0')) => break,
                Ok(Some(c)) => text.push(c),
                Err(_) => return Ok(Units::default()),
            }
        }
        Ok(Units::from_str(&text, false))
    }

    pub(super) fn clipboard_call(
        &mut self,
        name: &str,
        args: &[Value],
        parent: &str,
        at: Place,
    ) -> Result<i128> {
        let bad = || {
            Error::new(
                at.line,
                say!("Arguments incorrects pour {name}" => "Invalid arguments for {name}"),
            )
        };
        let size = |n: u64| {
            usize::try_from(n)
                .ok()
                .filter(|&n| n <= 65536)
                .ok_or_else(|| {
                    Error::new(
                        at.line,
                        tr("Presse-papiers limité à 64 Kio par emplacement"),
                    )
                })
        };
        if self.protected_scopes != 0 || self.writing {
            return Err(Error::new(
                at.line,
                tr("Presse-papiers privé indisponible dans cette évaluation"),
            ));
        }
        let (bytes, enc) = match (name, args) {
            ("GetClipboardIndex", []) => return Ok(self.clipboard().index as i128),
            ("SetClipboardIndex", [v]) => {
                let index = self.calculate(v, parent, at)?;
                if !(0..=9).contains(&index) {
                    return Ok(-1);
                }
                self.clipboard().index = index as usize;
                return Ok(0);
            }
            ("ClearClipboard", []) => {
                let clip = self.clipboard();
                clip.entries[clip.index] = None;
                return Ok(0);
            }
            ("OutputPaneCopy", []) => (self.output.text.as_bytes().to_vec(), Encoding::Utf8),
            ("CopyStringToClipboard", [s, options @ ..]) if options.len() <= 1 => {
                let text = self.string_value(s, parent, at)?.convert(false);
                let charset = self.clip_encoding(options, parent, at)?;
                (text.data.into_iter().map(|n| n as u8).collect(), charset)
            }
            ("CopyBytesToClipboard", [src, len, options @ ..]) if options.len() <= 2 => {
                let src = self.byte_buffer(src, parent, at)?;
                let n = size(self.value(len, parent, at)?)?;
                let charset = self.clip_encoding(options, parent, at)?;
                (src.prefix(n, at)?, charset)
            }
            ("CopyToClipboard" | "CutToClipboard", []) => {
                let Some(range) = self.request.editor.selection.clone() else {
                    return Ok(0);
                };
                let n = range.end.checked_sub(range.start).ok_or_else(bad)?;
                size(n)?;
                let pos = self.local_range(range.start, n, at)?.start;
                let location = Place { pos, ..at };
                let bytes = self.bytes(location, n)?;
                let enc = self
                    .request
                    .editor
                    .text
                    .map_or(Encoding::Utf8, |l| l.encoding);
                if name == "CutToClipboard" {
                    self.script_replace(location, n, Vec::new())?;
                    self.set_cursor(range.start);
                    Arc::make_mut(&mut self.request.editor).selection = None;
                }
                (bytes, enc)
            }
            ("GetClipboardBytes", [dest @ Value::Name(key), max]) => {
                let max = size(self.value(max, parent, at)?)?;
                if self.string_size(key).is_none_or(|n| n < max) {
                    return Err(Error::new(
                        at.line,
                        tr("Tampon du presse-papiers trop court"),
                    ));
                }
                let clip = self.clipboard();
                let Some((source, _)) = &clip.entries[clip.index] else {
                    return Ok(0);
                };
                let n = max.min(source.len() as usize);
                let data = source
                    .slice(0..n as u64)
                    .map_err(|_| bad())?
                    .into_iter()
                    .map(u16::from)
                    .collect();
                self.write_prefix(dest, Units { wide: false, data }, at)?;
                return Ok(n as i128);
            }
            ("PasteFromClipboard", []) => {
                let clip = self.clipboard();
                let Some((source, _)) = &clip.entries[clip.index] else {
                    return Ok(0);
                };
                let bytes = source.slice(0..source.len()).map_err(|_| bad())?;
                if bytes.is_empty() {
                    return Ok(0);
                }
                let view = &self.request.editor;
                let range = view.selection.clone().unwrap_or(view.cursor..view.cursor);
                let n = range.end.checked_sub(range.start).ok_or_else(bad)?;
                let pos = self.local_range(range.start, n, at)?.start;
                let added = bytes.len() as u64;
                self.script_replace(Place { pos, ..at }, n, bytes)?;
                self.set_cursor(range.start + added);
                Arc::make_mut(&mut self.request.editor).selection = None;
                return Ok(0);
            }
            _ => return Err(bad()),
        };
        let n = size(bytes.len() as u64)?;
        self.budget.charge(at.line, n + 96)?;
        let clip = self.clipboard();
        let slot = if name == "OutputPaneCopy" {
            0
        } else {
            clip.index
        };
        clip.entries[slot] = Some((Snapshot::bytes(bytes), enc));
        Ok(0)
    }

    fn clip_encoding(&mut self, options: &[Value], parent: &str, at: Place) -> Result<Encoding> {
        let id = match options.first() {
            Some(arg) => self.calculate(arg, parent, at)?,
            None => charset::constant("CHARSET_ANSI").unwrap(),
        };
        let big = match options.get(1) {
            Some(arg) => self.calculate(arg, parent, at)? != 0,
            None => false,
        };
        charset::byte_encoding(id, big, at.line)
    }
}
