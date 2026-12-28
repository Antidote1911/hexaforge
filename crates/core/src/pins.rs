use crate::language::tr;
use crate::{Document, Edit};
use std::io;

pub trait PositionMap: Send + Sync {
    /// Translate a physical offset across one edit in either direction.
    fn translate(&self, offset: u64, reverse: bool) -> u64;
}
fn adjust(
    at: Option<u64>,
    edit: Edit,
    reverse: bool,
    target_len: u64,
    map: Option<&dyn PositionMap>,
) -> Option<u64> {
    let at = at?;
    if target_len == 0 {
        return None;
    }
    if let Some(map) = map {
        return Some(map.translate(at, reverse).min(target_len - 1));
    }
    let (removed, added) = if reverse {
        (edit.added, edit.removed)
    } else {
        (edit.removed, edit.added)
    };
    let updated = if at < edit.offset {
        at
    } else if at - edit.offset >= removed {
        at - removed + added
    } else {
        edit.offset + (at - edit.offset).min(added.saturating_sub(1))
    };
    Some(updated.min(target_len - 1))
}

impl Document {
    pub fn pins(&self) -> [Option<u64>; 2] {
        self.current().pins
    }
    /// Keep a position per revision. Inverting a deletion alone cannot
    /// reconstruct the original position of an endpoint inside that deletion.
    pub fn pin(&mut self, end: bool, at: u64) -> io::Result<()> {
        if at >= self.len() {
            return Err(io::Error::other(tr(
                "Placez une borne sur un octet du document",
            )));
        }
        let slot = usize::from(end);
        self.history[self.index].pins[slot] = Some(at);
        for i in (0..self.index).rev() {
            let next = &self.history[i + 1];
            self.history[i].pins[slot] = adjust(
                next.pins[slot],
                next.edit.unwrap(),
                true,
                self.history[i].bytes.len(),
                next.position_map.as_deref(),
            );
        }
        for i in self.index + 1..self.history.len() {
            let current = &self.history[i];
            self.history[i].pins[slot] = adjust(
                self.history[i - 1].pins[slot],
                current.edit.unwrap(),
                false,
                current.bytes.len(),
                current.position_map.as_deref(),
            );
        }
        Ok(())
    }
    pub fn clear_pins(&mut self) {
        for step in &mut self.history {
            step.pins = [None; 2];
        }
    }
    pub(crate) fn adjusted_pins(
        &self,
        edit: Edit,
        len: u64,
        map: Option<&dyn PositionMap>,
    ) -> [Option<u64>; 2] {
        self.pins().map(|pos| adjust(pos, edit, false, len, map))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoints_survive_deletion_undo_resize_and_branching() -> io::Result<()> {
        let mut d = Document::default();
        d.replace(0..0, vec![0; 20], "Insertion")?;
        d.pin(false, 3)?;
        d.pin(true, 10)?;
        d.replace(3..3, vec![0; 5], "Insertion")?;
        assert_eq!(d.pins(), [Some(8), Some(15)]);
        d.replace(6..18, vec![], "Suppression")?;
        assert_eq!(d.pins(), [Some(6), Some(6)]);
        d.undo();
        assert_eq!(d.pins(), [Some(8), Some(15)]);
        d.pin(false, 9)?;
        d.redo();
        assert_eq!(d.pins(), [Some(6), Some(6)]);
        d.restore(1)?;
        assert_eq!(d.pins(), [Some(4), Some(10)]);
        d.replace(0..20, vec![], "Suppression")?;
        assert_eq!(d.pins(), [None, None]);
        d.undo();
        assert_eq!(d.pins(), [Some(4), Some(10)]);
        d.clear_pins();
        assert_eq!(d.pins(), [None, None]);
        Ok(())
    }
}
