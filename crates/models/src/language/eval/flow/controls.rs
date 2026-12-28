//! Copy-on-write editor state. The original host remains the authority for
//! access rights, even after a nested call changes a setting.
use super::*;
use crate::language::Bookmark;
use hexaforge_core::language::tr;
use hexaforge_core::say;
use hexaforge_editor::{lines::Layout, text::Encoding};

fn rgb(value: i128, line: usize) -> Result<Option<[u8; 3]>> {
    match value {
        -1 => Ok(None),
        0..=0xffffff => {
            let [r, g, b, _] = (value as u32).to_le_bytes();
            Ok(Some([r, g, b]))
        }
        _ => Err(Error::new(line, tr("Couleur de signet incorrecte"))),
    }
}

impl Engine<'_, '_> {
    pub(super) fn set_cursor(&mut self, pos: u64) {
        let view = Arc::make_mut(&mut self.request.editor);
        view.cursor = pos;
        for mark in &mut view.bookmarks {
            if mark.moving {
                mark.position = pos;
            }
        }
    }

    pub(super) fn editor_control(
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
        if matches!(name, "FindOpenFile" | "FindOpenFileW") {
            let [arg] = args else { return Err(bad()) };
            let path = self.string_value(arg, parent, at)?.string();
            let editor = &self.request.editor;
            return Ok(if !path.is_empty() && path == editor.document {
                editor.file_index as i128
            } else {
                -1
            });
        }
        if self.protected_scopes != 0 || self.writing {
            return Err(Error::new(
                at.line,
                tr("Vue du modèle protégée en écriture"),
            ));
        }
        match (name, args) {
            ("SetCursorPos", [value]) => {
                let pos = self.value(value, parent, at)?;
                self.local_range(pos, 0, at)?;
                self.set_cursor(pos);
            }
            ("SetSelection", [start, size]) => {
                let start = self.value(start, parent, at)?;
                let size = self.value(size, parent, at)?;
                self.local_range(start, size, at)?;
                Arc::make_mut(&mut self.request.editor).selection =
                    (size != 0).then_some(start..start + size);
            }
            ("SetStartingAddress", [value]) => {
                let base = self.value(value, parent, at)?;
                Arc::make_mut(&mut self.request.editor).starting_address = base;
            }
            ("SetBytesPerLine", [value]) => {
                let n = self.value(value, parent, at)?;
                if n > 1024 {
                    return Err(bad());
                }
                Arc::make_mut(&mut self.request.editor).columns =
                    if n == 0 { self.launch.columns } else { n };
            }
            ("SetReadOnly", [value]) => {
                let lock = self.calculate(value, parent, at)? != 0;
                if !lock && self.launch.read_only {
                    return Ok(-1);
                }
                Arc::make_mut(&mut self.request.editor).read_only = lock;
            }
            ("SetFileInterface" | "SetFileCharSet", [value]) => {
                let encoding = if name == "SetFileInterface" {
                    let interface = self.string_value(value, parent, at)?.string();
                    match interface.as_str() {
                        "Hex" => None,
                        "Text" => Some(Encoding::Utf8),
                        "Unicode" => Some(if at.big {
                            Encoding::Utf16Be
                        } else {
                            Encoding::Utf16Le
                        }),
                        _ => return Ok(-1),
                    }
                } else {
                    Some(charset::byte_encoding(
                        self.calculate(value, parent, at)?,
                        at.big,
                        at.line,
                    )?)
                };
                let editor = Arc::make_mut(&mut self.request.editor);
                editor.text = encoding.map(|encoding| Layout {
                    encoding,
                    ..editor.text.or(self.launch.text).unwrap_or_default()
                });
                self.text_index = None;
            }
            ("RemoveBookmark", [expr]) => {
                let i = usize::try_from(self.value(expr, parent, at)?).map_err(|_| bad())?;
                if i >= self.request.editor.bookmarks.len() {
                    return Err(bad());
                }
                Arc::make_mut(&mut self.request.editor).bookmarks.remove(i);
            }
            ("AddBookmark", [pos, label, ty, options @ ..]) if options.len() <= 4 => {
                let pos = self.value(pos, parent, at)?;
                let label = self.string_value(label, parent, at)?.string();
                let ty = self.string_value(ty, parent, at)?.string();
                let mut values = [-1, -1, 0xffffc4, 0];
                for (value, expr) in values.iter_mut().zip(options) {
                    *value = self.calculate(expr, parent, at)?;
                }
                let [size, fore, back, moving] = values;
                let array = match size {
                    -1 => None,
                    1.. => Some(u64::try_from(size).map_err(|_| bad())?),
                    _ => return Err(bad()),
                };
                let resolved = self.resolve(&ty, at.line)?;
                if scalar(resolved, Language::Template).is_none()
                    && !self.program.types.contains_key(resolved)
                {
                    return Err(Error::new(at.line, tr("Type de signet inconnu")));
                }
                self.local_range(pos, 1, at)?;
                let mark = Bookmark {
                    name: label,
                    ty,
                    position: pos,
                    array,
                    moving: moving != 0,
                    foreground: rgb(fore, at.line)?,
                    background: rgb(back, at.line)?,
                };
                self.budget
                    .charge(at.line, 160 + mark.name.len() + mark.ty.len())?;
                Arc::make_mut(&mut self.request.editor).bookmarks.push(mark);
            }
            _ => return Err(bad()),
        }
        Ok(0)
    }

    pub(super) fn tool_range(
        &self,
        start: u64,
        size: u64,
        at: Place,
    ) -> Result<std::ops::Range<u64>> {
        let mut range = self.local_range(start, size, at)?;
        if size == 0 {
            range.end = self.request.range.end;
        }
        Ok(range)
    }

    pub(super) fn local_range(
        &self,
        start: u64,
        size: u64,
        at: Place,
    ) -> Result<std::ops::Range<u64>> {
        let window = &self.request.range;
        let begin = window.start.checked_add(start);
        let end = begin.and_then(|n| n.checked_add(size));
        match (begin, end) {
            (Some(begin), Some(end)) if end <= window.end => Ok(begin..end),
            _ => Err(Error::new(
                at.line,
                tr("Position ou taille hors de la plage autorisée"),
            )),
        }
    }
}
