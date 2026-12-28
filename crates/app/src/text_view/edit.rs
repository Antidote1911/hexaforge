use super::*;
use crate::interface::tr;
use crate::{documents::Completion, range_edit};
use hexaforge_core::scratch::Cache;
use hexaforge_editor::text::rewrite::{
    Change::{self, *},
    Rewrite,
};
pub const TRANSFORMS: &[(&str, &str, &str, Action)] = &[
    (
        "text-upper",
        "Mettre en majuscules",
        "Ctrl+Alt+U",
        Action::Rewrite(Upper),
    ),
    (
        "text-lower",
        "Mettre en minuscules",
        "Ctrl+U",
        Action::Rewrite(Lower),
    ),
    (
        "text-title",
        "Mettre les initiales en majuscules",
        "",
        Action::Rewrite(Title),
    ),
    ("indent", "Indenter les lignes", "", Action::Rewrite(Indent)),
    (
        "unindent",
        "Désindenter les lignes",
        "",
        Action::Rewrite(Unindent),
    ),
    (
        "line-comment",
        "Commenter les lignes avec //",
        "",
        Action::Rewrite(Comment),
    ),
    (
        "line-uncomment",
        "Décommenter les lignes",
        "",
        Action::Rewrite(Uncomment),
    ),
    (
        "expand-tabs",
        "Remplacer les tabulations par des espaces",
        "",
        Action::Rewrite(Spaces),
    ),
    (
        "compress-spaces",
        "Remplacer les espaces par des tabulations",
        "",
        Action::Rewrite(Tabify),
    ),
    (
        "trim-lines",
        "Retirer les espaces en fin de ligne",
        "",
        Action::Rewrite(Trim),
    ),
    (
        "remove-blank",
        "Retirer les lignes vides",
        "",
        Action::Rewrite(RemoveBlank),
    ),
];

use crate::Action::{self, LineCommand};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Duplicate,
    MoveUp,
    MoveDown,
    DeleteLine,
    DeleteEnd,
    DeletePrevious,
    DeleteNext,
}
use Command::*;
pub const COMMANDS: &[(&str, &str, &str, Action)] = &[
    (
        "duplicate",
        "Dupliquer la sélection ou la ligne",
        "Ctrl+Alt+J",
        LineCommand(Duplicate),
    ),
    (
        "move-lines-up",
        "Monter les lignes",
        "Alt+Haut",
        LineCommand(MoveUp),
    ),
    (
        "move-lines-down",
        "Descendre les lignes",
        "Alt+Bas",
        LineCommand(MoveDown),
    ),
    (
        "delete-lines",
        "Supprimer les lignes",
        "Ctrl+Maj+L",
        LineCommand(DeleteLine),
    ),
    (
        "delete-end",
        "Supprimer jusqu’à la fin de ligne",
        "Ctrl+K",
        LineCommand(DeleteEnd),
    ),
    (
        "delete-word-back",
        "Effacer le mot précédent",
        "Ctrl+Backspace",
        LineCommand(DeletePrevious),
    ),
    (
        "delete-word-next",
        "Effacer le mot suivant",
        "Ctrl+Suppr",
        LineCommand(DeleteNext),
    ),
];
impl Command {
    pub fn enabled(self, t: &Tab) -> bool {
        let caps = t.doc.capabilities();
        match self {
            Duplicate => caps.can_insert() && (!t.doc.is_empty() || t.text.visible),
            MoveUp | MoveDown => caps.overwrite && !t.doc.is_empty(),
            DeleteLine | DeleteEnd => caps.can_delete() && !t.doc.is_empty(),
            DeletePrevious | DeleteNext => caps.can_delete() && t.text.visible,
        }
    }
}
#[derive(Clone, Debug)]
struct Span {
    start: u64,
    body_end: u64,
    end: u64,
}
impl Span {
    fn whole(&self) -> Range<u64> {
        self.start..self.end
    }
    fn body(&self) -> Range<u64> {
        self.start..self.body_end
    }
    fn separator(&self) -> Range<u64> {
        self.body_end..self.end
    }
}
struct Lines {
    idx: Option<Arc<Index>>,
    cols: u64,
    len: u64,
}
impl Lines {
    fn new(t: &mut Tab) -> io::Result<Self> {
        Ok(Self {
            idx: if t.text.visible {
                Some(t.text.ready(&t.doc)?)
            } else {
                None
            },
            cols: t.grid.cols.max(1),
            len: t.doc.len(),
        })
    }
    fn number(&self, at: u64) -> io::Result<u64> {
        if let Some(idx) = &self.idx {
            Ok(idx.locate(at)?.number)
        } else {
            Ok(at.min(self.len.saturating_sub(1)) / self.cols + 1)
        }
    }
    fn count(&self) -> u64 {
        self.idx
            .as_ref()
            .map_or_else(|| self.len.div_ceil(self.cols).max(1), |idx| idx.lines)
    }
    fn span(&self, first: u64, last: u64) -> io::Result<Span> {
        if first == 0 || last > self.count() {
            return Err(io::Error::other(tr(
                "Aucune ligne voisine dans cette direction",
            )));
        }
        if let Some(idx) = &self.idx {
            let start = idx.line(first)?.start;
            let (body_end, end) = if last == idx.lines {
                (self.len, self.len)
            } else {
                let end = idx.line(last + 1)?.start;
                (idx.locate(end - 1)?.content_end, end)
            };
            Ok(Span {
                start,
                body_end,
                end,
            })
        } else {
            let end = last.saturating_mul(self.cols).min(self.len);
            Ok(Span {
                start: (first - 1) * self.cols,
                body_end: end,
                end,
            })
        }
    }
}

impl Tab {
    pub fn rewrite(
        &mut self,
        change: Change,
        cache: Cache,
        budget: range_edit::Settings,
    ) -> io::Result<()> {
        if !self.text.visible || self.save.is_some() || !self.doc.capabilities().overwrite {
            return Err(io::Error::other(tr(
                "Ouvrez un document modifiable en vue texte",
            )));
        }
        let lines = Lines::new(self)?;
        let idx = lines.idx.as_ref().unwrap();
        let selection = self.cursor.selection(self.doc.len());
        let range = match change {
            Upper | Lower | Title => {
                let mut r = if let Some(r) = selection {
                    r
                } else {
                    ui::word(&idx.locate(self.cursor.pos)?, self.cursor.pos)
                };
                r.start = r.start.max(idx.start);
                r
            }
            Indent | Unindent | Comment | Uncomment => {
                let first =
                    lines.number(selection.as_ref().map_or(self.cursor.pos, |r| r.start))?;
                let last =
                    lines.number(selection.as_ref().map_or(self.cursor.pos, |r| r.end - 1))?;
                lines.span(first, last)?.whole()
            }
            _ => {
                if let Some(r) = selection {
                    lines
                        .span(lines.number(r.start)?, lines.number(r.end - 1)?)?
                        .whole()
                } else {
                    idx.start..self.doc.len()
                }
            }
        };
        if range.is_empty() {
            return Err(io::Error::other(tr("Sélectionnez le texte à transformer")));
        }
        let plan = Rewrite {
            change,
            range,
            encoding: self.text.encoding,
            tab: self.text.tab,
        };
        let source = self.doc.snapshot().clone();
        budget.validate()?;
        self.save = Some(Job::blocking(tr("Édition de lignes"), move |progress| {
            let percent = |n: u64, total: u64| (5000 * n as u128 / total.max(1) as u128) as u64;
            let size = plan.run(&source, &mut io::sink(), &mut |n, total| {
                progress(percent(n, total), 10000)
            })?;
            let old = plan.range.end - plan.range.start;
            (source.len() - old)
                .checked_add(size)
                .ok_or_else(|| io::Error::other(tr("Texte converti trop grand")))?;
            let block =
                cache.generate(size, budget.limit(), budget.directory.as_deref(), |out| {
                    plan.run(&source, out, &mut |n, total| {
                        progress(5000 + percent(n, total), 10000)
                    })?;
                    Ok(())
                })?;
            let edit = range_edit::Edit::replacement(plan.range, size, "Transformation du texte");
            Ok(Completion::Edit { edit, block })
        }));
        Ok(())
    }

    pub fn text_select(&mut self, line: bool) -> io::Result<()> {
        let lines = Lines::new(self)?;
        let idx = lines
            .idx
            .as_ref()
            .ok_or_else(|| io::Error::other(tr("Vue texte requise")))?;
        let row = idx.locate(self.cursor.pos)?;
        let r = if line {
            lines.span(row.number, row.number)?.whole()
        } else {
            ui::word(&row, self.cursor.pos)
        };
        self.cursor.select(r);
        self.text.selection = None;
        Ok(())
    }
    pub fn edit_lines(&mut self, cmd: Command) -> io::Result<()> {
        if self.save.is_some() || !cmd.enabled(self) {
            return Err(io::Error::other(tr(
                "Commande indisponible sur cette source",
            )));
        }
        let len = self.doc.len();
        let selection = self.cursor.selection(len);
        let pos = self.cursor.pos;
        let lines = Lines::new(self)?;
        let first = lines.number(selection.as_ref().map_or(pos, |r| r.start))?;
        let last = lines.number(selection.as_ref().map_or(pos, |r| r.end - 1))?;
        let group = lines.span(first, last)?;
        let src = self.doc.snapshot().clone();
        let target = match cmd {
            Duplicate => {
                let r = selection.clone().unwrap_or_else(|| group.whole());
                let mut block = src.subrange(r.clone())?;
                let mut prefix = 0;
                if selection.is_none()
                    && let Some(idx) = &lines.idx
                    && group.separator().is_empty()
                {
                    let sep = idx.layout.encoding.bytes(encoded_line(idx.preferred()))?;
                    prefix = sep.len() as u64;
                    block = Snapshot::bytes(sep).concat(&block)?;
                }
                let n = block.len();
                self.doc
                    .replace_snapshot(r.end..r.end, block, "Duplication")?;
                r.end + prefix..r.end + n
            }
            MoveUp | MoveDown => {
                let (a, b) = if cmd == MoveUp {
                    (lines.span(first - 1, first - 1)?, group)
                } else {
                    (group, lines.span(last + 1, last + 1)?)
                };
                // Les séparateurs restent aux frontières, même en l’absence de saut final.
                let first_block = src
                    .subrange(b.body())?
                    .concat(&src.subrange(a.separator())?)?;
                let middle = a.start + first_block.len();
                let result = first_block
                    .concat(&src.subrange(a.body())?)?
                    .concat(&src.subrange(b.separator())?)?;
                self.doc
                    .replace_snapshot(a.start..b.end, result, "Déplacement de lignes")?;
                if cmd == MoveUp {
                    a.start..middle
                } else {
                    middle..b.end
                }
            }
            DeleteLine | DeleteEnd | DeletePrevious | DeleteNext => {
                let r = match cmd {
                    DeleteLine if group.end == group.body_end && first > 1 && self.text.visible => {
                        lines.span(first - 1, first - 1)?.body_end..group.end
                    }
                    DeleteLine => group.whole(),
                    _ if selection.is_some() => selection.unwrap(),
                    DeleteEnd => {
                        let at = if let Some(idx) = &lines.idx {
                            idx.locate(pos)?.floor(pos)
                        } else {
                            pos
                        };
                        at..group.body_end
                    }
                    DeletePrevious | DeleteNext => {
                        let idx = lines.idx.as_ref().unwrap();
                        let row = idx.locate(pos)?;
                        let at = row.floor(pos);
                        if cmd == DeletePrevious {
                            let before = previous(idx, &row, at)?;
                            let r = ui::word(&idx.locate(before)?, before);
                            r.start..at
                        } else {
                            at..ui::word(&row, at).end
                        }
                    }
                    _ => unreachable!(),
                };
                let at = r.start;
                if !r.is_empty() {
                    self.doc.replace(r, vec![], "Suppression")?;
                }
                at..at
            }
        };
        self.cursor.select(target);
        self.text.selection = None;
        self.text.desired_col = None;
        self.reason = Some("Lignes");
        self.invalidate();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::{Access, Document};
    fn make(s: &str) -> io::Result<Tab> {
        let mut t = Tab {
            doc: Document::from_bytes(s.as_bytes().to_vec(), Access::Resizable),
            ..Default::default()
        };
        t.toggle_text()?;
        t.text.width = 8;
        Ok(t)
    }
    fn text(t: &Tab) -> String {
        String::from_utf8(t.doc.snapshot().slice(0..t.doc.len()).unwrap()).unwrap()
    }
    #[test]
    fn moves_complete_logical_lines_preserves_mixed_endings_and_no_final_newline() -> io::Result<()>
    {
        let s = "first\r\nélève qui déborde\nlast";
        let mut t = make(s)?;
        t.cursor.go(17, false, t.doc.len());
        t.edit_lines(MoveDown)?;
        assert_eq!(text(&t), "first\r\nlast\nélève qui déborde");
        assert_eq!(t.payload()?.text, "élève qui déborde");
        t.edit_lines(MoveUp)?;
        assert_eq!(text(&t), s);
        t.history(false);
        t.history(false);
        assert_eq!(text(&t), s);
        Ok(())
    }
    #[test]
    fn duplicates_last_line_selection_and_moves_several_lines() -> io::Result<()> {
        let mut t = make("a\r\nb\r\nc\r\nd")?;
        t.cursor.select(3..9);
        t.edit_lines(MoveUp)?;
        assert_eq!(text(&t), "b\r\nc\r\na\r\nd");
        t.edit_lines(MoveDown)?;
        assert_eq!(text(&t), "a\r\nb\r\nc\r\nd");
        t.cursor.go(t.doc.len(), false, t.doc.len());
        t.edit_lines(Duplicate)?;
        assert_eq!(text(&t), "a\r\nb\r\nc\r\nd\r\nd");
        t.edit_lines(Duplicate)?;
        assert_eq!(text(&t), "a\r\nb\r\nc\r\nd\r\ndd");
        t.edit_lines(DeleteLine)?;
        assert_eq!(text(&t), "a\r\nb\r\nc\r\nd");
        Ok(())
    }
    #[test]
    fn hex_rows_accept_partial_last_line_and_duplicate_exact_bytes() -> io::Result<()> {
        let mut t = make("abcdefghijklmn")?;
        t.toggle_text()?;
        t.grid.cols = 4;
        t.cursor.select(5..10);
        t.edit_lines(MoveDown)?;
        assert_eq!(text(&t), "abcdmnefghijkl");
        assert_eq!(t.cursor.selection(14), Some(6..14));
        t.history(false);
        t.cursor.select(2..7);
        t.edit_lines(Duplicate)?;
        assert_eq!(text(&t), "abcdefgcdefghijklmn");
        t.history(false);
        assert_eq!(text(&t), "abcdefghijklmn");
        Ok(())
    }
    #[test]
    fn word_and_line_navigation_and_deletion_use_text_boundaries() -> io::Result<()> {
        let mut t = make("abc élan\t東京\nxy")?;
        t.cursor.go(6, false, t.doc.len());
        t.text_select(false)?;
        assert_eq!(t.payload()?.text, "élan");
        t.edit_lines(DeleteNext)?;
        assert_eq!(text(&t), "abc \t東京\nxy");
        t.edit_lines(DeleteEnd)?;
        assert_eq!(text(&t), "abc \nxy");
        t.cursor.go(3, false, t.doc.len());
        t.edit_lines(DeletePrevious)?;
        assert_eq!(text(&t), " \nxy");
        let idx = t.text.ready(&t.doc)?;
        assert_eq!(idx.address(2, 2)?, 3);
        assert!(idx.address(2, 0).is_err());
        assert!(idx.address(2, 4).is_err());
        Ok(())
    }
}
