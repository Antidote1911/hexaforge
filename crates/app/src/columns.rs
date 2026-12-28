use crate::interface::say;
use crate::interface::tr;
use crate::{Action, Tab, theme::*};
use eframe::egui::*;
use hexaforge_core::Document;
use hexaforge_editor::{
    Cursor,
    columns::{Block, Point},
};
use std::{io, ops::Range};

#[derive(Default)]
pub struct Columns {
    pub block: Option<Block>,
    revision: u64,
    grid: Option<(u64, u64)>,
}
pub fn grid_point(at: u64, page: &Range<u64>, cols: u64) -> io::Result<Point> {
    if cols == 0 || !page.contains(&at) {
        return Err(io::Error::other(tr(
            "Sélectionnez des octets dans la page affichée",
        )));
    }
    let rel = at - page.start;
    Ok(Point {
        row: rel / cols,
        col: rel % cols,
    })
}
impl Columns {
    pub fn active(&self) -> bool {
        self.block.is_some()
    }
    pub fn anchor(&self, point: Point, restart: bool) -> Point {
        self.block
            .as_ref()
            .filter(|_| !restart)
            .map_or(point, |b| b.anchor)
    }
    pub fn set(
        &mut self,
        doc: &Document,
        cursor: &mut Cursor,
        block: Block,
        grid: Option<(u64, u64)>,
    ) {
        cursor.go(block.caret(), false, doc.len());
        self.grid = grid;
        self.revision = doc.revision();
        self.block = Some(block);
    }
    pub fn contains(&self, offset: u64) -> bool {
        self.block.as_ref().is_some_and(|b| b.contains(offset))
    }
    pub fn caret(&self, offset: u64) -> bool {
        self.block.as_ref().is_some_and(|b| b.has_caret(offset))
    }
    pub fn show(&self, ui: &mut Ui, action: &mut Option<Action>, write: bool) {
        let Some(block) = &self.block else {
            return;
        };
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("×")
                .on_hover_text(tr("Quitter le mode colonnes · Échap"))
                .clicked()
            {
                *action = Some(Action::Rectangle);
            }
            ui.label(
                RichText::new(tr("Colonnes"))
                    .color(colors().accent)
                    .strong(),
            );
            ui.label(mono(
                say!(
                    "{} ligne{} · {} octet{}" => "{} row{} · {} byte{}",
                    block.rows(),
                    if block.rows() > 1 { "s" } else { "" },
                    block.size(),
                    if block.size() > 1 { "s" } else { "" }
                ),
                colors().value,
            ));
            if ui.button(tr("Copier")).clicked() {
                *action = Some(Action::Copy);
            }
            if ui
                .add_enabled(write, Button::new(tr("Coller par ligne")))
                .clicked()
            {
                *action = Some(Action::Paste);
            }
            ui.separator();
            ui.label(small(if block.encoding.is_some() {
                tr("Saisie commune · une ligne ou une par rangée · Échap pour quitter")
            } else {
                tr("Saisie commune · collage en hexadécimal · Échap pour quitter")
            }));
        });
    }
}
impl Tab {
    pub fn clear_columns(&mut self) {
        if self.columns.block.take().is_some() {
            self.cursor.cancel_partial();
        }
    }
    pub fn sync_columns(&mut self) {
        if let Some(b) = &self.columns.block
            && (self.cursor.anchor.is_some()
                || self.cursor.pos != b.caret()
                || self.doc.revision() != self.columns.revision
                || b.encoding != self.text.visible.then_some(self.text.encoding)
                || self.columns.grid.is_some_and(|(cols, start)| {
                    cols != self.grid.cols
                        || start
                            != self
                                .grid
                                .pages
                                .window(self.cursor.pos, self.doc.len())
                                .start
                }))
        {
            self.clear_columns();
        }
    }
    pub fn toggle_columns(&mut self) -> io::Result<()> {
        if self.columns.active() {
            self.clear_columns();
            return Ok(());
        }
        let len = self.doc.len();
        let tip = self.cursor.pos.min(len.saturating_sub(1));
        let anchor = self.cursor.anchor.unwrap_or(if self.text.visible {
            self.cursor.pos
        } else {
            tip
        });
        let (block, grid) = if self.text.visible {
            let idx = self.text.ready(&self.doc)?;
            let tip = if self.cursor.anchor.is_none() {
                self.cursor.pos
            } else {
                tip
            };
            (
                Block::text(&idx, Point::text(&idx, anchor)?, Point::text(&idx, tip)?)?,
                None,
            )
        } else {
            let page = self.grid.pages.window(tip, len);
            let cols = self.grid.cols;
            let a = grid_point(anchor, &page, cols)?;
            let b = grid_point(tip, &page, cols)?;
            (
                Block::grid(page.clone(), cols, a, b)?,
                Some((cols, page.start)),
            )
        };
        self.columns.set(&self.doc, &mut self.cursor, block, grid);
        Ok(())
    }
    pub fn column_paste(&mut self, text: &str, raw_text: bool) -> io::Result<()> {
        if self.save.is_some() {
            return Err(io::Error::other(tr("Enregistrement en cours")));
        }
        let Some(block) = &self.columns.block else {
            return Ok(());
        };
        let result = if block.encoding.is_none()
            && self.cursor.ascii
            && let Some(sheet) = &self.charset
        {
            block.paste_with(&mut self.doc, text, |line| sheet.encode(line))?
        } else {
            block.paste(&mut self.doc, text, raw_text)?
        };
        self.columns
            .set(&self.doc, &mut self.cursor, result, self.columns.grid);
        Ok(())
    }
    pub fn column_delete(&mut self) -> io::Result<()> {
        if self.save.is_some() {
            return Err(io::Error::other(tr("Enregistrement en cours")));
        }
        let Some(block) = &self.columns.block else {
            return Ok(());
        };
        let pos = block.start();
        block.remove(&mut self.doc)?;
        self.clear_columns();
        self.cursor.go(pos, false, self.doc.len());
        Ok(())
    }
    fn column_type(&mut self, text: &str) -> io::Result<()> {
        let Some(block) = &self.columns.block else {
            return Ok(());
        };
        if self.save.is_some() || !self.doc.capabilities().editable() {
            return Err(io::Error::other(tr("Saisie indisponible")));
        }
        let bytes = if let Some(enc) = block.encoding {
            enc.bytes(text)?
        } else if self.cursor.ascii
            && let Some(sheet) = &self.charset
        {
            sheet.encode(text)?
        } else {
            let mut cursor = Cursor {
                ascii: self.cursor.ascii,
                high: self.cursor.high,
                digits: self.cursor.digits.clone(),
                ..Default::default()
            };
            let mut buffer = Document::default();
            if let Some((radix, width)) = self.grid.format.numeric() {
                cursor.type_number(&mut buffer, text, radix, width)?;
            } else {
                cursor.type_text(&mut buffer, text)?;
            }
            self.cursor.high = cursor.high;
            self.cursor.digits = cursor.digits;
            buffer.snapshot().slice(0..buffer.len())?
        };
        if bytes.is_empty() {
            return Ok(());
        }
        let next = block.type_bytes(&mut self.doc, bytes)?;
        let pending = (self.cursor.high, std::mem::take(&mut self.cursor.digits));
        if next.encoding.is_none() && next.size() == 0 {
            self.clear_columns();
            self.cursor.go(next.caret(), false, self.doc.len());
        } else {
            self.columns
                .set(&self.doc, &mut self.cursor, next, self.columns.grid);
            (self.cursor.high, self.cursor.digits) = pending;
        }
        Ok(())
    }
    pub fn column_event(&mut self, event: &Event, command: bool) -> io::Result<bool> {
        let Some(b) = &self.columns.block else {
            return Ok(false);
        };
        match event {
            Event::Text(text) if !command => self.column_type(text)?,
            Event::Paste(text) => self.column_paste(text, false)?,
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => match key {
                Key::Escape | Key::Enter => self.clear_columns(),
                Key::Backspace if self.cursor.cancel_partial() => {}
                Key::Delete | Key::Backspace => self.column_delete()?,
                Key::Tab if self.text.visible => self.column_type("\t")?,
                Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
                    if modifiers.shift =>
                {
                    let mut tip = b.tip;
                    match key {
                        Key::ArrowUp => tip.row = tip.row.saturating_sub(1),
                        Key::ArrowLeft => tip.col = tip.col.saturating_sub(1),
                        Key::ArrowRight => tip.col = tip.col.saturating_add(1),
                        _ => tip.row = tip.row.saturating_add(1),
                    }
                    let next = if b.encoding.is_some() {
                        let idx = self.text.ready(&self.doc)?;
                        let last = idx.rows.saturating_sub(1);
                        tip.row = tip.row.min(last);
                        tip.col = tip.col.min(idx.layout.columns.saturating_sub(1));
                        Block::text(&idx, b.anchor, tip)?
                    } else {
                        let page = self.grid.pages.window(self.cursor.pos, self.doc.len());
                        tip.col = tip.col.min(self.grid.cols - 1);
                        tip.row = tip.row.min((page.end - page.start - 1) / self.grid.cols);
                        Block::grid(page, self.grid.cols, b.anchor, tip)?
                    };
                    self.columns
                        .set(&self.doc, &mut self.cursor, next, self.columns.grid);
                }
                Key::ArrowUp
                | Key::ArrowDown
                | Key::ArrowLeft
                | Key::ArrowRight
                | Key::Home
                | Key::End
                | Key::PageUp
                | Key::PageDown
                | Key::Tab => {
                    self.clear_columns();
                    return Ok(false);
                }
                _ => return Ok(false),
            },
            _ => return Ok(false),
        }
        Ok(true)
    }
}
