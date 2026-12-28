use crate::interface::say;
use crate::interface::tr;
use crate::{Tab, theme::*};
use eframe::egui::*;
use hexaforge_core::Document;
use std::{
    io,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Insertions {
    last: Option<u64>,
    latest: u64,
    notice: Option<(u64, Instant)>,
}
impl Insertions {
    pub fn observe(&mut self, doc: &Document) {
        let version = doc.revision();
        let previous = self.last.replace(version);
        if previous == Some(version) {
            return;
        }
        self.notice = None;
        if previous.is_some()
            && version > self.latest
            && let Some(edit) = doc.undo_edit()
            && edit.added > edit.removed
        {
            self.notice = Some((
                edit.added - edit.removed,
                Instant::now() + Duration::from_secs(4),
            ));
        }
        self.latest = self.latest.max(version);
    }
    pub fn show(&mut self, ui: &mut Ui, enabled: bool) {
        let Some((count, until)) = self.notice else {
            return;
        };
        let duration = until.saturating_duration_since(Instant::now());
        if !enabled || duration.is_zero() {
            self.notice = None;
            return;
        }
        ui.ctx().request_repaint_after(duration);
        ui.colored_label(
            colors().warning,
            say!("Insertion +{count} o" => "Insertion +{count} B"),
        )
        .on_hover_text(tr(
            "La taille du document a augmenté. Les adresses suivantes ont été décalées.",
        ));
    }
}

impl Tab {
    pub fn guard_grid_delete(&self, event: &Event, allowed: bool) -> io::Result<()> {
        if allowed || self.text.visible || self.cursor.insert {
            return Ok(());
        }
        if let Event::Key {
            key: key @ (Key::Delete | Key::Backspace),
            pressed: true,
            ..
        } = event
        {
            if *key == Key::Backspace
                && (self.cursor.high.is_some() || !self.cursor.digits.is_empty())
            {
                return Ok(());
            }
            return Err(io::Error::other(tr(
                "Suppression désactivée en écrasement. Passez en insertion avec Inser.",
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::App;
    #[test]
    fn growth_warns_once_and_replaying_history_is_not_new_input() -> io::Result<()> {
        let mut d = Document::default();
        let mut obs = Insertions::default();
        obs.observe(&d);
        d.replace(0..0, vec![42; 8], "Insert")?;
        obs.observe(&d);
        assert_eq!(obs.notice.unwrap().0, 8);
        d.undo().unwrap();
        obs.observe(&d);
        assert!(obs.notice.is_none());
        d.redo().unwrap();
        obs.observe(&d);
        assert!(obs.notice.is_none());
        d.replace(3..5, vec![19; 2], "Replace")?;
        obs.observe(&d);
        assert!(obs.notice.is_none());
        d.replace(2..4, vec![19; 3], "Replace")?;
        obs.observe(&d);
        assert_eq!(obs.notice.unwrap().0, 1);
        Ok(())
    }
    #[test]
    fn overwrite_guard_preserves_pending_input_and_respects_insert_mode() -> io::Result<()> {
        let ctx = Context::default();
        let mut app = App::new(&ctx);
        app.layout.overwrite_delete = false;
        app.tabs[0].doc.replace(0..0, vec![5; 4], "Test")?;
        let key = |key| Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        app.tabs[0].cursor.select(0..2);
        assert!(app.event(key(Key::Delete), &ctx).is_err());
        assert_eq!(app.tabs[0].doc.len(), 4);
        app.tabs[0].cursor.high = Some(0xE);
        app.event(key(Key::Backspace), &ctx)?;
        assert!(app.tabs[0].cursor.high.is_none());
        assert_eq!(app.tabs[0].doc.len(), 4);
        app.tabs[0].cursor.insert = true;
        app.event(key(Key::Delete), &ctx)?;
        assert_eq!(app.tabs[0].doc.len(), 2);
        Ok(())
    }
}
