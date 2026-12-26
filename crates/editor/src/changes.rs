use hexaforge_core::PositionMap;
use std::ops::Range;

pub(crate) struct Changes(pub(crate) Vec<(Range<u64>, Range<u64>)>);
impl PositionMap for Changes {
    fn translate(&self, offset: u64, reverse: bool) -> u64 {
        let i = self.0.partition_point(|(old, new)| {
            if reverse {
                new.start <= offset
            } else {
                old.start <= offset
            }
        });
        if i == 0 {
            return offset;
        }
        let (old, new) = &self.0[i - 1];
        let (from, to) = if reverse { (new, old) } else { (old, new) };
        if offset < from.end {
            to.start + (offset - from.start).min((to.end - to.start).saturating_sub(1))
        } else {
            to.end.saturating_add(offset - from.end)
        }
    }
}
