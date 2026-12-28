use crate::interface::tr;
use crate::{addressing::Base, theme::*};
use eframe::egui::*;
use hexaforge_editor::{Cursor, number};
use std::{io, ops::Range};

#[derive(Clone)]
pub struct Pages {
    pub enabled: bool,
    size: u64,
    size_text: String,
    page_text: String,
    current: u64,
}
impl Default for Pages {
    fn default() -> Self {
        Self {
            enabled: false,
            size: 65536,
            size_text: "65536".into(),
            page_text: "1".into(),
            current: 1,
        }
    }
}
impl Pages {
    fn count(&self, len: u64) -> u64 {
        len.div_ceil(self.size).max(1)
    }
    fn page(&self, at: u64, len: u64) -> u64 {
        at.min(len.saturating_sub(1)) / self.size + 1
    }
    pub fn window(&self, at: u64, len: u64) -> Range<u64> {
        if !self.enabled {
            return 0..len;
        }
        let start = (self.page(at, len) - 1) * self.size;
        start..start.saturating_add(self.size).min(len)
    }
    fn resize(&mut self, cursor: &mut Cursor) -> io::Result<()> {
        let size = number(&self.size_text)?;
        if size == 0 {
            return Err(io::Error::other(tr("Taille de page nulle")));
        }
        self.size = size;
        cursor.reveal = true;
        self.current = 0;
        Ok(())
    }
    fn goto(&mut self, n: u64, cursor: &mut Cursor, len: u64) -> io::Result<()> {
        if n == 0 || n > self.count(len) {
            return Err(io::Error::other(tr("Numéro de page hors du document")));
        }
        cursor.go((n - 1) * self.size, false, len);
        self.current = n;
        self.page_text = n.to_string();
        Ok(())
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        cursor: &mut Cursor,
        len: u64,
        base: Base,
        message: &mut String,
    ) {
        let page = self.page(cursor.pos, len);
        let count = self.count(len);
        if self.current != page {
            self.current = page;
            self.page_text = page.to_string();
        }
        let mut target = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(tr("Page"));
            if ui
                .add_enabled(page > 1, Button::new("|<"))
                .on_hover_text(tr("Première page"))
                .clicked()
            {
                target = Some(1);
            }
            if ui
                .add_enabled(page > 1, Button::new("<"))
                .on_hover_text(tr("Page précédente"))
                .clicked()
            {
                target = Some(page - 1);
            }
            let input = ui.add(
                TextEdit::singleline(&mut self.page_text)
                    .desired_width(68.)
                    .font(TextStyle::Monospace),
            );
            if ui.button(tr("Aller")).clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                match number(&self.page_text) {
                    Ok(n) => target = Some(n),
                    Err(e) => *message = e.to_string(),
                }
            }
            ui.label(small(format!("/ {count}")));
            if ui
                .add_enabled(page < count, Button::new(">"))
                .on_hover_text(tr("Page suivante"))
                .clicked()
            {
                target = Some(page.saturating_add(1));
            }
            if ui
                .add_enabled(page < count, Button::new(">|"))
                .on_hover_text(tr("Dernière page"))
                .clicked()
            {
                target = Some(count);
            }
            ui.separator();
            ui.label(tr("Taille"));
            let input = ui.add(
                TextEdit::singleline(&mut self.size_text)
                    .desired_width(96.)
                    .font(TextStyle::Monospace),
            );
            ui.label(small(tr("octets")));
            let apply = ui.button(tr("Appliquer")).clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)));
            if apply && let Err(e) = self.resize(cursor) {
                *message = e.to_string();
            }
            if let Some(n) = target
                && let Err(e) = self.goto(n, cursor, len)
            {
                *message = e.to_string();
            }
            let range = self.window(cursor.pos, len);
            if !range.is_empty() {
                ui.separator();
                ui.label(mono(
                    format!(
                        "0x{:08X} – 0x{:08X}",
                        base.display(range.start),
                        base.display(range.end - 1)
                    ),
                    colors().accent,
                ));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .button("×")
                    .on_hover_text(tr("Revenir à la grille continue"))
                    .clicked()
                {
                    self.enabled = false;
                    cursor.reveal = true;
                }
            });
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_end_odd_width_and_large_positions() -> io::Result<()> {
        let mut pages = Pages {
            enabled: true,
            size_text: "0x13".into(),
            ..Default::default()
        };
        let mut cursor = Cursor::default();
        pages.resize(&mut cursor)?;
        assert_eq!(pages.window(0, 0), 0..0);
        assert_eq!(pages.window(19, 38), 19..38);
        assert_eq!(pages.window(38, 38), 19..38);
        assert_eq!(pages.window(38, 39), 38..39);
        assert_eq!(pages.window(u64::MAX, u64::MAX).end, u64::MAX);
        pages.goto(3, &mut cursor, 39)?;
        assert_eq!(cursor.pos, 38);
        assert!(pages.goto(4, &mut cursor, 39).is_err());
        pages.size_text = "0".into();
        assert!(pages.resize(&mut cursor).is_err());
        assert_eq!(pages.size, 19);
        pages.size_text = "1".into();
        pages.resize(&mut cursor)?;
        pages.goto(u64::MAX, &mut cursor, u64::MAX)?;
        assert_eq!(cursor.pos, u64::MAX - 1);
        assert_eq!(pages.window(cursor.pos, u64::MAX), u64::MAX - 1..u64::MAX);
        Ok(())
    }
}
