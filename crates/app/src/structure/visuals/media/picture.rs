use super::*;
use crate::raster::{Frame, SIDE, dimensions, read_encoded};
use std::sync::Arc;
const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Channels {
    Gray,
    Rgb,
    Bgr,
    Rgba,
    Bgra,
}

impl Channels {
    fn width(self) -> usize {
        match self {
            Self::Gray => 1,
            Self::Rgb | Self::Bgr => 3,
            _ => 4,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Gray => "L8",
            Self::Rgb => "RGB",
            Self::Bgr => "BGR",
            Self::Rgba => "RGBA",
            Self::Bgra => "BGRA",
        }
    }
    fn rgba(self, bytes: &[u8]) -> [u8; 4] {
        if self == Self::Gray {
            return [bytes[0], bytes[0], bytes[0], 255];
        }
        let (r, b) = if matches!(self, Self::Bgr | Self::Bgra) {
            (2, 0)
        } else {
            (0, 2)
        };
        [
            bytes[r],
            bytes[1],
            bytes[b],
            bytes.get(3).copied().unwrap_or(255),
        ]
    }
    fn color(self, bytes: &[u8]) -> Color32 {
        let [r, g, b, a] = self.rgba(bytes);
        Color32::from_rgba_unmultiplied(r, g, b, a)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Bitmap {
    width: u32,
    height: u32,
    channels: Channels,
    bottom_up: bool,
}

impl Bitmap {
    fn guess(n: u64) -> Self {
        for channels in [Channels::Rgb, Channels::Rgba, Channels::Gray] {
            let stride = channels.width() as u64;
            let side = (n / stride).isqrt();
            if side * side * stride == n && side <= SIDE as u64 {
                return Self {
                    width: side as u32,
                    height: side as u32,
                    channels,
                    bottom_up: false,
                };
            }
        }
        Self {
            width: 0,
            height: 0,
            channels: Channels::Rgb,
            bottom_up: false,
        }
    }
    fn check(&self, len: u64) -> io::Result<[usize; 2]> {
        let size = dimensions(self.width, self.height)?;
        let required = self.width as u64 * self.height as u64 * self.channels.width() as u64;
        if required != len {
            return Err(io::Error::other(format!(
                "{required} {} · {len} {}",
                tr("octets attendus"),
                tr("octets disponibles")
            )));
        }
        Ok(size)
    }
    fn pixel(&self, x: usize, y: usize, start: u64) -> Range<u64> {
        let row = if self.bottom_up {
            self.height as usize - 1 - y
        } else {
            y
        };
        let at = start + ((row * self.width as usize + x) * self.channels.width()) as u64;
        at..at + self.channels.width() as u64
    }
    fn read(self, bytes: &[u8]) -> io::Result<ColorImage> {
        let [w, h] = self.check(bytes.len() as u64)?;
        let mut pixels = Vec::with_capacity(w * h);
        for y in 0..h {
            let start = self.pixel(0, y, 0).start as usize;
            let bytes = &bytes[start..start + w * self.channels.width()];
            pixels.extend(
                bytes
                    .chunks_exact(self.channels.width())
                    .map(|b| self.channels.color(b)),
            );
        }
        Ok(ColorImage::new([w, h], pixels))
    }
    fn controls(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(tr("Largeur"));
            ui.add(DragValue::new(&mut self.width).range(0..=SIDE));
            ui.label(tr("Hauteur"));
            ui.add(DragValue::new(&mut self.height).range(0..=SIDE));
            ComboBox::from_id_salt("channels")
                .width(79.)
                .selected_text(self.channels.label())
                .show_ui(ui, |ui| {
                    for v in [
                        Channels::Gray,
                        Channels::Rgb,
                        Channels::Bgr,
                        Channels::Rgba,
                        Channels::Bgra,
                    ] {
                        ui.selectable_value(&mut self.channels, v, v.label());
                    }
                });
            ui.checkbox(&mut self.bottom_up, tr("De bas en haut"));
        });
    }
}

fn decode(source: &Snapshot, range: Range<u64>, bitmap: Option<Bitmap>) -> io::Result<Frame> {
    if range.is_empty() || range.end - range.start > MAX_BYTES {
        return Err(io::Error::other(tr(
            "L’image doit occuper entre 1 octet et 16 Mio.",
        )));
    }
    if let Some(b) = bitmap {
        b.check(range.end - range.start)?;
        let bytes = source.slice(range)?;
        Ok(Frame {
            name: b.channels.label().to_owned(),
            pixels: Arc::new(b.read(&bytes)?),
        })
    } else {
        read_encoded(&source.slice(range)?)
    }
}

pub(super) fn texture(source: &Snapshot, range: Range<u64>) -> io::Result<Arc<ColorImage>> {
    Ok(decode(source, range, None)?.pixels)
}

pub(super) struct Picture {
    raw: Bitmap,
    last: Option<Bitmap>,
    job: Option<Job<Frame>>,
    ready: Option<(Frame, TextureHandle)>,
    error: String,
    zoom: u16,
    probe: Option<(usize, usize, [u8; 4])>,
}

impl Picture {
    pub fn new(len: u64) -> Self {
        Self {
            raw: Bitmap::guess(len),
            last: None,
            job: None,
            ready: None,
            error: String::new(),
            zoom: 0,
            probe: None,
        }
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: &Range<u64>,
        raw: bool,
    ) -> Option<Range<u64>> {
        if raw {
            self.raw.controls(ui);
        }
        let mode = raw.then_some(self.raw);
        if self.last != mode {
            self.last = mode;
            self.probe = None;
            self.ready = None;
            self.job = None;
            self.error.clear();
        }
        let valid = if raw {
            self.raw.check(range.end - range.start).map(|_| ())
        } else {
            Ok(())
        };
        if let Some(result) = Job::poll(&mut self.job) {
            match result {
                Ok(frame)
                    if frame
                        .pixels
                        .resolution()
                        .iter()
                        .all(|&d| d <= ui.ctx().input(|i| i.max_texture_side)) =>
                {
                    let texture = ui.ctx().load_texture(
                        "model-pixels",
                        frame.pixels.clone(),
                        TextureOptions::NEAREST,
                    );
                    self.ready = Some((frame, texture));
                }
                Ok(_) => self.error = tr("Image trop grande pour cette carte graphique.").into(),
                Err(e) => self.error = e.to_string(),
            }
        }
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    valid.is_ok() && self.job.is_none(),
                    Button::new(tr("Décoder l’image")),
                )
                .clicked()
            {
                let src = source.clone();
                let span = range.clone();
                self.error.clear();
                self.ready = None;
                self.probe = None;
                self.job = Some(Job::named(tr("Décodage de l’image"), move |check| {
                    if !check(0, 1) {
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    let frame = decode(&src, span, mode)?;
                    if !check(1, 1) {
                        return Err(io::ErrorKind::Interrupted.into());
                    }
                    Ok(frame)
                }));
            }
            if let Some((frame, _)) = &self.ready {
                let [w, h] = frame.pixels.resolution();
                ui.label(mono(
                    format!("{}  ·  {w} × {h} px", frame.name),
                    colors().value,
                ));
                let caption = |z| {
                    if z == 0 {
                        tr("Ajuster").to_string()
                    } else {
                        format!("{z} %")
                    }
                };
                ComboBox::from_id_salt("pixel-zoom")
                    .width(96.)
                    .selected_text(caption(self.zoom))
                    .show_ui(ui, |ui| {
                        for z in [0, 25, 50, 100, 200, 400, 800, 1600] {
                            ui.selectable_value(&mut self.zoom, z, caption(z));
                        }
                    });
                if let Some((x, y, [r, g, b, a])) = self.probe {
                    ui.label(mono(
                        format!("({x}, {y})  #{r:02X}{g:02X}{b:02X}{a:02X}"),
                        colors().accent,
                    ));
                }
            } else if !raw {
                ui.label(small("PNG · JPEG · GIF · WebP · BMP"));
            }
        });
        if let Err(e) = valid {
            ui.colored_label(colors().warning, e.to_string());
        }
        if !self.error.is_empty() {
            ui.colored_label(colors().warning, &self.error);
        }
        if self.job.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(32));
        }
        let (frame, texture) = self.ready.as_ref()?;
        let size = texture.resolution_vec2();
        let available = ui.available_size().max(vec2(32., 32.));
        let scale = if self.zoom == 0 {
            (available / size).min_elem().min(32.)
        } else {
            self.zoom as f32 / 100.
        };
        let draw = size * scale;
        let mut target = None;
        ScrollArea::both()
            .id_salt("image-scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let (box_rect, response) =
                    ui.allocate_exact_size(draw.max(ui.available_size()), Sense::click());
                let rect = Rect::from_center_size(box_rect.center(), draw);
                ui.painter().rect_filled(box_rect, 3., colors().background);
                ui.painter().image(
                    texture.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                    Color32::WHITE,
                );
                if let Some(p) = response.hover_pos().filter(|p| rect.contains(*p)) {
                    let [w, h] = frame.pixels.resolution();
                    let x = (((p.x - rect.left()) / scale) as usize).min(w - 1);
                    let y = (((p.y - rect.top()) / scale) as usize).min(h - 1);
                    let mut rgba = frame.pixels[(x, y)].to_srgba_unmultiplied();
                    if raw {
                        let span = self.raw.pixel(x, y, range.start);
                        // Premultiplied GPU pixels may lose the RGB components at low alpha.
                        let mut pixel = [0; 4];
                        let bytes = &mut pixel[..self.raw.channels.width()];
                        if source.read(span.start, bytes).is_ok() {
                            rgba = self.raw.channels.rgba(bytes);
                        }
                        if response.clicked() {
                            target = Some(span);
                        }
                    }
                    if self.probe != Some((x, y, rgba)) {
                        self.probe = Some((x, y, rgba));
                        ui.ctx().request_repaint();
                    }
                    if scale >= 5. {
                        let cell = Rect::from_min_size(
                            rect.min + vec2(x as f32, y as f32) * scale,
                            Vec2::splat(scale),
                        );
                        ui.painter().rect_stroke(
                            cell,
                            0.,
                            (1., Color32::WHITE),
                            StrokeKind::Inside,
                        );
                    }
                }
            });
        target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn png_is_decoded_from_an_embedded_range() {
        let data = Snapshot::bytes(
            include_bytes!("../../../../../../examples/models/medias.bin").to_vec(),
        );
        let pic = decode(&data, 8..824, None).unwrap();
        assert_eq!(pic.pixels.resolution(), [64, 64]);
        assert_eq!(pic.pixels[(0, 0)], Color32::TRANSPARENT);
        assert!(decode(&data, 9..824, None).is_err());
        assert!(decode(&data, 8..20, None).is_err());
        assert!(decode(&data, 8..MAX_BYTES + 9, None).is_err());
        let raw = Bitmap::guess(768);
        assert_eq!(raw.channels, Channels::Rgb);
        let img = decode(&data, 824..1592, Some(raw)).unwrap();
        assert_eq!(img.pixels[(3, 9)], Color32::from_rgb(51, 153, 170));
        assert_eq!(raw.pixel(3, 9, 824), 1265..1268);
    }

    #[test]
    fn bitmap_reverses_rows_and_order_without_crossing_the_field() {
        assert_eq!(Channels::Bgra.rgba(&[25, 30, 40, 0]), [40, 30, 25, 0]);
        let mut b = Bitmap {
            width: 1,
            height: 2,
            channels: Channels::Bgra,
            bottom_up: true,
        };
        let pixels = b.read(&[3, 2, 1, 255, 40, 30, 20, 255]).unwrap();
        assert_eq!(pixels[(0, 0)], Color32::from_rgb(20, 30, 40));
        assert_eq!(pixels[(0, 1)], Color32::from_rgb(1, 2, 3));
        assert_eq!(b.pixel(0, 0, 45), 49..53);
        assert_eq!(b.pixel(0, 1, 45), 45..49);
        assert!(b.check(7).is_err());
        assert!(b.check(9).is_err());
        b.width = 0;
        assert!(b.check(0).is_err());
        assert!(dimensions(u32::MAX, u32::MAX).is_err());
        assert!(dimensions(4096, 1025).is_err());
    }
}
