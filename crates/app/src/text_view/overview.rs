use super::{Index, Job, Syntax, Tab, syntax::Lexer};
use crate::interface::{say, tr};
use crate::{minimap::Settings, theme::*};
use eframe::egui::*;
use std::{io, sync::Arc, time::Duration};

struct Pixel {
    x: usize,
    start: u64,
    end: u64,
    value: u8,
    tint: Option<Color32>,
}
struct Sample {
    offset: u64,
    cells: Vec<Pixel>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key {
    syntax: Syntax,
    width: usize,
    rows: usize,
    coded: bool,
    palette: (u64, bool),
    foreground: Color32,
}

#[derive(Default)]
pub(crate) struct Overview {
    index: Option<Arc<Index>>,
    key: Option<Key>,
    work: Option<Job<Vec<Sample>>>,
    texture: Option<TextureHandle>,
    offsets: Vec<u64>,
    error: Option<String>,
}
fn scaled(n: u64, len: u64, denom: u64) -> u64 {
    (u128::from(n) * u128::from(len) / u128::from(denom.max(1))) as u64
}
fn render(
    index: &Index,
    key: Key,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Vec<Sample>> {
    let mut samples = Vec::with_capacity(key.rows);
    let mut lexer = Lexer::default();
    for y in 0..key.rows {
        if !progress(y as u64, key.rows as u64) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Mini-carte annulée"),
            ));
        }
        let line = scaled(y as u64, index.rows - 1, key.rows.saturating_sub(1) as u64);
        if key.rows as u64 != index.rows {
            lexer = Lexer::default();
        }
        let row = index.row(line)?;
        let syntax = lexer.paint(key.syntax, &row.cells, row.ending);
        let mut cells = Vec::new();
        let data = index.source.slice(row.start..row.content_end)?;
        for (i, g) in row.cells.iter().enumerate() {
            if g.col >= key.width as u64 {
                break;
            }
            if g.c.is_whitespace() {
                continue;
            }
            cells.push(Pixel {
                x: g.col as usize,
                start: g.begin,
                end: g.end,
                value: data[(g.begin - row.start) as usize],
                tint: syntax.get(i).copied(),
            });
        }
        samples.push(Sample {
            offset: row.start,
            cells,
        });
    }
    Ok(samples)
}
impl Overview {
    pub fn active(&self) -> bool {
        self.key.is_some()
    }
    pub fn show(&mut self, ui: &mut Ui, t: &mut Tab, settings: &mut Settings) {
        let button = ui
            .button(if settings.width < 91 {
                "•••"
            } else {
                tr("Texte")
            })
            .on_hover_text(tr("Configurer la mini-carte de texte"));
        Popup::menu(&button)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(268.);
                ui.checkbox(&mut settings.left, tr("Placer à gauche"));
                ui.add(slider(
                    Slider::new(&mut settings.width, Settings::WIDTHS).text(tr("Largeur")),
                ));
                ui.checkbox(&mut settings.marks, tr("Signets et résultats"));
                if ui.button(tr("Masquer")).clicked() {
                    settings.enabled = false;
                    ui.close();
                }
            });
        let (r, response) = ui.allocate_exact_size(
            ui.available_size().max(vec2(1., 1.)),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(r);
        p.rect_filled(r, 2., colors().background);
        let view = &t.text;
        let Some(index) = view
            .index
            .as_ref()
            .filter(|idx| idx.source.same_root(t.doc.snapshot()))
        else {
            if self.active() {
                *self = Self::default();
            }
            return;
        };
        let key = Key {
            syntax: view.syntax.unwrap_or_else(|| t.detected_syntax()),
            width: ((r.width() / 1.15) as usize).clamp(16, 192),
            rows: ((r.height() / 2.) as usize)
                .clamp(1, 512)
                .min(index.rows as usize),
            coded: view.code.ready(),
            palette: t.colors.generation(),
            foreground: colors().text,
        };
        if self.key != Some(key)
            || !self
                .index
                .as_ref()
                .is_some_and(|old| Arc::ptr_eq(index, old))
        {
            self.index = Some(index.clone());
            self.key = Some(key);
            self.texture = None;
            self.error = None;
            self.offsets.clear();
            let index = index.clone();
            let look = crate::theme::Look::current();
            self.work = Some(Job::spawn(move |progress| {
                look.install();
                render(&index, key, progress)
            }));
        }
        if let Some(result) = Job::poll(&mut self.work) {
            match result {
                Err(e) => self.error = Some(e.to_string()),
                Ok(rows) => {
                    let mut image =
                        ColorImage::filled([key.width, key.rows * 2], Color32::TRANSPARENT);
                    for (y, row) in rows.into_iter().enumerate() {
                        self.offsets.push(row.offset);
                        for cell in row.cells {
                            let tint = t
                                .colors
                                .color(cell.start..cell.end, Some(cell.value))
                                .or_else(|| view.code.color(cell.start))
                                .or(cell.tint)
                                .unwrap_or(key.foreground);
                            image[(cell.x, 2 * y)] = tint.gamma_multiply(0.83);
                        }
                    }
                    self.texture = Some(ui.ctx().load_texture(
                        "text-overview",
                        image,
                        TextureOptions::NEAREST,
                    ));
                }
            }
        }
        if self.work.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        if let Some(e) = &self.error {
            response.on_hover_text(e);
            return;
        }
        let Some(texture) = &self.texture else {
            return;
        };
        let height = (key.rows as f32 * 2.).min(r.height());
        let area = Rect::from_min_size(r.min, vec2(r.width(), height));
        p.image(
            texture.id(),
            area,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        let y = |line: u64| area.top() + height * (line as f64 / index.rows as f64) as f32;
        let start = view.code.physical(view.top).min(index.rows - 1);
        let end = view
            .code
            .physical(view.top.saturating_add(view.rows))
            .min(index.rows);
        let h = (y(end) - y(start)).max(4.).min(height);
        let frame = Rect::from_min_size(
            pos2(area.left(), y(start).min(area.bottom() - h)),
            vec2(area.width(), h),
        );
        p.rect_filled(frame, 1., colors().veil(25));
        p.rect_stroke(frame, 1., (1., colors().muted), StrokeKind::Inside);
        if settings.marks {
            for (i, &at) in self.offsets.iter().enumerate() {
                let next = self.offsets.get(i + 1).copied().unwrap_or(t.doc.len());
                let found = t
                    .search
                    .hits
                    .predecessor(next.saturating_sub(1))
                    .is_some_and(|(_, pos)| pos + t.search.width > at);
                let color = t
                    .rules
                    .highlight(at..next)
                    .or_else(|| found.then_some(colors().warning));
                if let Some(c) = color {
                    p.hline(
                        area.right() - 6. ..=area.right(),
                        area.top() + i as f32 * 2.,
                        (2., c),
                    );
                }
            }
            for (span, color) in t.book.swatches(t.cursor.pos) {
                let row = self
                    .offsets
                    .partition_point(|&v| v <= span.start)
                    .saturating_sub(1);
                p.hline(
                    area.left()..=area.left() + 6.,
                    area.top() + row as f32 * 2.,
                    (2., color),
                );
            }
        }
        let current = self
            .offsets
            .partition_point(|&v| v <= t.cursor.pos)
            .saturating_sub(1);
        p.hline(
            area.x_range(),
            area.top() + current as f32 * 2.,
            (1., colors().accent),
        );
        let target = |pt: Pos2| {
            let f = ((pt.y - area.top()) / height).clamp(0., 1.);
            ((f as f64 * index.rows as f64) as u64).min(index.rows - 1)
        };
        if let Some(pt) = response.hover_pos().filter(|pt| area.contains(*pt)) {
            let pos = target(pt);
            response
                .clone()
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(
                    say!("Ligne visuelle {} sur {}" => "Visual line {} of {}", pos + 1, index.rows),
                );
        }
        if let Some(pt) = response.interact_pointer_pos()
            && (response.clicked() || response.dragged())
            && area.contains(pt)
            && let Ok(row) = index.row(target(pt))
        {
            let col = ((pt.x - area.left()) / area.width() * key.width as f32) as u64;
            t.clear_columns();
            t.cursor.go(row.byte_at(col), false, t.doc.len());
            t.reason = Some("Mini-carte de texte");
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexaforge_core::Snapshot;
    use hexaforge_editor::{lines::Layout, text::Encoding};
    #[test]
    fn sample_preserves_glyph_addresses_and_includes_last_row() -> io::Result<()> {
        let text = "fn été() {}\n  a\n  b\n    Z";
        let data = Snapshot::bytes(text.as_bytes().to_vec());
        let idx = Index::build(
            &data,
            Layout {
                words: false,
                encoding: Encoding::Utf8,
                tab: 4,
                columns: 80,
            },
            &mut |_, _| true,
        )?;
        let key = Key {
            syntax: Syntax::Rust,
            width: 40,
            rows: 2,
            coded: false,
            palette: (0, false),
            foreground: Color32::WHITE,
        };
        let points = render(&idx, key, &mut |_, _| true)?;
        assert_eq!(points[0].cells[2].start, 3);
        assert_eq!(points[0].cells[2].end, 5);
        assert_eq!(points[1].cells[0].x, 4);
        assert_eq!(points[1].cells[0].start, data.len() - 1);
        assert!(render(&idx, key, &mut |_, _| false).is_err());
        assert_eq!(scaled(512, u64::MAX, 512), u64::MAX);
        Ok(())
    }
}
