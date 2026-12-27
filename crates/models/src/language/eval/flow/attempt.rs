use super::*;

impl Engine<'_, '_> {
    /// Restore the model's visible state after a failed tentative read, including
    /// bindings from nested calls and page caches. Diagnostics and the work done
    /// are retained. The immutable document and completed fields are never copied.
    pub(super) fn attempt(
        &mut self,
        body: &[Statement],
        fallback: &[Statement],
        frame: &mut Frame,
    ) -> Result<Exit> {
        let at = frame.at;
        self.budget
            .check(at.line, at.pos.saturating_sub(self.request.range.start))?;
        // Reserve conservatively from the existing allocation budget. Nested
        // attempts do not clone their parents' checkpoints.
        let reserved = self.budget.bytes.saturating_sub(self.checkpoints).max(1);
        self.budget.charge(at.line, reserved)?;
        self.checkpoints += reserved;
        let cursors = (
            frame.end,
            frame.packing.clone(),
            frame.counts.clone(),
            frame.loops,
            self.bits,
        );
        let fields = frame.fields.len();
        let scopes = (
            self.locals.clone(),
            self.recorded.clone(),
            self.slots.clone(),
            self.links.clone(),
            self.calls.len(),
            self.frame_base,
            self.protected_scopes,
            self.nesting,
        );
        let maps = (
            self.objects.clone(),
            self.values.clone(),
            self.strings.clone(),
            self.aliases.clone(),
            self.pending.clone(),
            self.loaded.clone(),
        );
        let sections = self.memory.clone();
        let random = self.random.clone();
        let result = self.scoped(body, frame);
        self.budget.bytes -= reserved;
        self.checkpoints -= reserved;
        match result {
            Err(error) if error.recoverable => {
                frame.at = at;
                frame.fields.truncate(fields);
                (
                    frame.end,
                    frame.packing,
                    frame.counts,
                    frame.loops,
                    self.bits,
                ) = cursors;
                let calls;
                (
                    self.locals,
                    self.recorded,
                    self.slots,
                    self.links,
                    calls,
                    self.frame_base,
                    self.protected_scopes,
                    self.nesting,
                ) = scopes;
                self.calls.truncate(calls);
                (
                    self.objects,
                    self.values,
                    self.strings,
                    self.aliases,
                    self.pending,
                    self.loaded,
                ) = maps;
                self.memory.restore(sections);
                self.random = random;
                self.scoped(fallback, frame)
            }
            result => result,
        }
    }
}
