//! Three-way text merge. Lines retain their original terminators, so accepting
//! one side verbatim also preserves CRLF and a missing final newline.
use crate::language::tr;
use similar::{Algorithm, DiffTag, capture_diff_slices_deadline};
use std::{
    io,
    ops::Range,
    time::{Duration, Instant},
};

const MAX_LINES: usize = 32768;
const MAX_SIZE: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Local,
    Incoming,
    Base,
    Both,
}

#[derive(Debug)]
pub struct Change {
    pub lines: Range<usize>,
    pub base: String,
    pub local: String,
    pub incoming: String,
    pub automatic: Option<Choice>,
}

impl Change {
    fn append(&self, choice: Choice, out: &mut String) {
        match choice {
            Choice::Base => out.push_str(&self.base),
            Choice::Incoming => out.push_str(&self.incoming),
            Choice::Local => out.push_str(&self.local),
            Choice::Both => {
                out.push_str(&self.local);
                out.push_str(&self.incoming);
            }
        }
    }
}

#[derive(Debug)]
pub struct Merge {
    context: Vec<String>,
    changes: Vec<Change>,
}

struct Edit {
    base: Range<usize>,
    replacement: Range<usize>,
    local: bool,
}

fn lines(text: &str) -> io::Result<Vec<&str>> {
    if text.len() > MAX_SIZE || text.contains('\0') {
        return Err(io::Error::other(tr(
            "Fusion réservée au texte de 1 Mio au maximum",
        )));
    }
    let out: Vec<_> = text.split_inclusive('\n').take(MAX_LINES + 1).collect();
    if out.len() > MAX_LINES {
        return Err(io::Error::other(tr("Fusion limitée à 32 768 lignes")));
    }
    Ok(out)
}

fn edits(base: &[&str], side: &[&str], local: bool, deadline: Instant) -> io::Result<Vec<Edit>> {
    let ops = capture_diff_slices_deadline(Algorithm::Myers, base, side, Some(deadline));
    if Instant::now() >= deadline {
        return Err(io::Error::other(tr("Comparaison des versions trop longue")));
    }
    Ok(ops
        .into_iter()
        .filter(|op| op.tag() != DiffTag::Equal)
        .map(|op| Edit {
            base: op.old_range(),
            replacement: op.new_range(),
            local,
        })
        .collect())
}

fn render(base: &[&str], side: &[&str], span: Range<usize>, edits: &[Edit], local: bool) -> String {
    let mut result = String::new();
    let mut cursor = span.start;
    for edit in edits.iter().filter(|e| e.local == local) {
        for line in &base[cursor..edit.base.start] {
            result.push_str(line);
        }
        for line in &side[edit.replacement.clone()] {
            result.push_str(line);
        }
        cursor = edit.base.end;
    }
    for line in &base[cursor..span.end] {
        result.push_str(line);
    }
    result
}

impl Merge {
    pub fn compare(base: &str, local: &str, incoming: &str) -> io::Result<Self> {
        let base = lines(base)?;
        let local = lines(local)?;
        let incoming = lines(incoming)?;
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut edits = edits(&base, &local, true, deadline)?;
        edits.extend(self::edits(&base, &incoming, false, deadline)?);
        edits.sort_by_key(|e| (e.base.start, e.base.end));
        let mut start = 0;
        let mut cursor = 0;
        let mut context = Vec::new();
        let mut changes = Vec::new();
        while start < edits.len() {
            let from = edits[start].base.start;
            let mut to = edits[start].base.end;
            let mut end = start + 1;
            // Group overlapping edits transitively. Two insertions in the same
            // gap compete. Adjacent replacements and edits at a boundary do not.
            while end < edits.len() {
                let next = &edits[end].base;
                if next.start >= to && !(from == to && next.is_empty() && next.start == from) {
                    break;
                }
                to = to.max(next.end);
                end += 1;
            }
            let lines = from..to;
            let before = base[lines.clone()].concat();
            let block = &edits[start..end];
            let ours = render(&base, &local, lines.clone(), block, true);
            let theirs = render(&base, &incoming, lines.clone(), block, false);
            let automatic = if ours == theirs || theirs == before {
                Some(Choice::Local)
            } else if ours == before {
                Some(Choice::Incoming)
            } else {
                None
            };
            context.push(base[cursor..from].concat());
            changes.push(Change {
                lines,
                base: before,
                local: ours,
                incoming: theirs,
                automatic,
            });
            start = end;
            cursor = to;
        }
        context.push(base[cursor..].concat());
        Ok(Self { context, changes })
    }
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }

    pub fn resolve(&self, choices: &[Option<Choice>]) -> io::Result<String> {
        if choices.len() != self.changes.len() {
            return Err(io::Error::other(tr("Nombre de résolutions incorrect")));
        }
        let mut out = String::new();
        for (i, (block, choice)) in self.changes.iter().zip(choices).enumerate() {
            out.push_str(&self.context[i]);
            block.append(
                choice.ok_or_else(|| io::Error::other(tr("Conflit non résolu")))?,
                &mut out,
            );
        }
        out.push_str(self.context.last().unwrap());
        if out.len() > MAX_SIZE {
            return Err(io::Error::other(tr("Fusion supérieure à 1 Mio")));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn auto(base: &str, left: &str, right: &str) -> io::Result<String> {
        let merge = Merge::compare(base, left, right)?;
        merge.resolve(
            &merge
                .changes()
                .iter()
                .map(|c| c.automatic)
                .collect::<Vec<_>>(),
        )
    }
    #[test]
    fn disjoint_edits_and_repeated_changes_preserve_every_other_byte() {
        let base = "A\r\nB\r\nC\r\né";
        assert_eq!(
            auto(base, "A\r\nX\r\nC\r\né", "A\r\nB\r\nY\r\né").unwrap(),
            "A\r\nX\r\nY\r\né"
        );
        assert_eq!(
            auto("a\nb\nc\n", "a\nc\n", "a\nb\nc\nd\n").unwrap(),
            "a\nc\nd\n"
        );
        assert_eq!(
            auto("a\nb\n", "a\nx\nb\n", "a\nx\nb\n").unwrap(),
            "a\nx\nb\n"
        );
        assert_eq!(auto("a\nb\n", "a\nx\nb\n", "a\nc\n").unwrap(), "a\nx\nc\n");
        assert_eq!(auto("", "", "a").unwrap(), "a");
        assert_eq!(auto("x\n", "x\n", "").unwrap(), "");
    }
    #[test]
    fn conflicting_insertions_or_overlapping_replacements_require_a_decision() {
        let m = Merge::compare("a\nb\n", "a\nx\nb\n", "a\ny\nb\n").unwrap();
        assert_eq!(m.changes().len(), 1);
        assert!(m.resolve(&[None]).is_err());
        assert_eq!(m.resolve(&[Some(Choice::Both)]).unwrap(), "a\nx\ny\nb\n");
        let m = Merge::compare("a\nb\nc\nd\n", "L\nc\nd\n", "a\nR\nd\n").unwrap();
        assert_eq!(m.changes()[0].lines, 0..3);
        assert!(m.changes()[0].automatic.is_none());
        assert_eq!(m.resolve(&[Some(Choice::Incoming)]).unwrap(), "a\nR\nd\n");
        assert!(m.resolve(&[]).is_err());
    }
    #[test]
    fn taking_a_complete_side_is_lossless_for_all_small_line_sequences() {
        let items = [
            "",
            "a",
            "a\n",
            "a\nb\n",
            "b\na\n",
            "b\n",
            "a\na\n",
            "a\r\nb\r\n",
            "x\ny\nz",
        ];
        for base in items {
            for left in items {
                for right in items {
                    let m = Merge::compare(base, left, right).unwrap();
                    for (choice, want) in [
                        (Choice::Base, base),
                        (Choice::Local, left),
                        (Choice::Incoming, right),
                    ] {
                        assert_eq!(
                            m.resolve(&vec![Some(choice); m.changes().len()]).unwrap(),
                            want
                        );
                    }
                }
            }
        }
    }
}
