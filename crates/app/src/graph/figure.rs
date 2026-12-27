use super::*;
use crate::raster;
use std::sync::{Arc, OnceLock};

impl Kind {
    pub fn visual(self) -> bool {
        matches!(
            self,
            Self::Image | Self::Rgba | Self::Histogram | Self::Digram | Self::Layers
        )
    }
}

pub(super) struct Figure {
    kind: Kind,
    image: Arc<ColorImage>,
    counts: Vec<u32>,
    length: usize,
    texture: OnceLock<TextureHandle>,
    pub label: String,
}

fn densities(kind: Kind, data: &[u8]) -> Vec<u32> {
    let mut counts = vec![
        0;
        if kind == Kind::Histogram {
            256
        } else {
            256 * 256
        }
    ];
    match kind {
        Kind::Digram => {
            for pair in data.windows(2) {
                counts[pair[0] as usize + 256 * pair[1] as usize] += 1;
            }
        }
        Kind::Layers => {
            for (i, &byte) in data.iter().enumerate() {
                counts[(i * 256 / data.len()) + 256 * byte as usize] += 1;
            }
        }
        Kind::Histogram => {
            for &v in data {
                counts[v as usize] += 1
            }
        }
        _ => unreachable!(),
    }
    counts
}

fn distribution(kind: Kind, counts: &[u32]) -> ColorImage {
    let max = counts.iter().copied().max().unwrap_or_default().max(1);
    let bg = Color32::from_rgb(12, 21, 32);
    let level = |n: u32| (n as f32).ln_1p() / (max as f32).ln_1p();
    if kind == Kind::Histogram {
        let mut pixels = vec![bg; 256 * 160];
        for (x, &n) in counts.iter().enumerate() {
            let h = (level(n) * 157.).ceil() as usize;
            for y in 0..h {
                pixels[x + 256 * (159 - y)] =
                    Color32::from_rgb(52 + (y / 3) as u8, 154 + (y / 2) as u8, 218);
            }
        }
        return ColorImage::new([256, 160], pixels);
    }
    let pixels = counts
        .iter()
        .map(|&n| {
            if n == 0 {
                return bg;
            }
            let v = level(n);
            Color32::from_rgb(
                (50. + 200. * v * v) as u8,
                (128. + 106. * v) as u8,
                (245. - 124. * v) as u8,
            )
        })
        .collect();
    ColorImage::new([256, 256], pixels)
}

impl Figure {
    pub fn make(kind: Kind, bytes: &[u8], dims: Option<(u64, u64)>) -> Result<Self, String> {
        if bytes.is_empty() {
            return Err(tr("Tampon vide").into());
        }
        let mut counts = vec![];
        let (image, label) = match kind {
            Kind::Image => {
                let frame = raster::read_encoded(bytes).map_err(|e| e.to_string())?;
                let [w, h] = frame.pixels.resolution();
                (frame.pixels, format!("{} · {w} × {h}", frame.name))
            }
            Kind::Rgba => {
                let (w, h) = dims.ok_or(tr("Dimensions manquantes."))?;
                let side = |n| u32::try_from(n).map_err(|_| tr("Dimensions hors limites."));
                let [w, h] = raster::dimensions(side(w)?, side(h)?).map_err(|e| e.to_string())?;
                if bytes.len() != w * h * 4 {
                    return Err(tr("Taille attendue de quatre octets par pixel.").into());
                }
                (
                    Arc::new(ColorImage::from_rgba_unmultiplied([w, h], bytes)),
                    format!("RGBA · {w} × {h}"),
                )
            }
            Kind::Digram if bytes.len() < 2 => return Err(tr("Deux octets au minimum.").into()),
            _ => {
                counts = densities(kind, bytes);
                let label = if kind == Kind::Digram {
                    format!("{} {}", bytes.len() - 1, tr("paires"))
                } else {
                    format!("{} {}", bytes.len(), tr("octets"))
                };
                (Arc::new(distribution(kind, &counts)), label)
            }
        };
        Ok(Self {
            kind,
            image,
            counts,
            length: bytes.len(),
            texture: OnceLock::new(),
            label,
        })
    }

    pub fn storage(&self) -> usize {
        self.image.pixels().len() * 4 + self.counts.len() * 4
    }

    fn detail(&self, x: usize, y: usize) -> String {
        match self.kind {
            Kind::Histogram => format!(
                "0x{x:02X}  ·  {}  ·  {:.2} %",
                self.counts[x],
                100. * self.counts[x] as f64 / self.length as f64
            ),
            Kind::Digram => format!("{x:02X} → {y:02X}  ·  {} ×", self.counts[256 * y + x]),
            Kind::Layers => {
                let offset = |v: usize| (self.length * v).div_ceil(256);
                format!(
                    "[0x{:X}, 0x{:X})  ·  {y:02X}  ·  {} ×",
                    offset(x),
                    offset(x + 1),
                    self.counts[256 * y + x]
                )
            }
            _ => {
                let [r, g, b, a] =
                    self.image.pixels()[y * self.image.resolution()[0] + x].to_srgba_unmultiplied();
                format!("({x}, {y})  ·  #{r:02X}{g:02X}{b:02X}{a:02X}")
            }
        }
    }

    pub fn paint(&self, p: &Painter, frame: Rect) -> Option<Rect> {
        let [w, h] = self.image.resolution();
        if w.max(h) > p.ctx().input(|i| i.max_texture_side) {
            p.text(
                frame.center(),
                Align2::CENTER_CENTER,
                tr("Image trop grande pour cette carte graphique."),
                FontId::proportional(11.),
                colors().warning,
            );
            return None;
        }
        let tex = self.texture.get_or_init(|| {
            p.ctx()
                .load_texture("graph-figure", self.image.clone(), TextureOptions::NEAREST)
        });
        let size = tex.resolution_vec2();
        let r = Rect::from_center_size(frame.center(), size * (frame.size() / size).min_elem());
        p.rect_filled(r, 0., Color32::from_rgb(12, 21, 32));
        p.image(
            tex.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            Color32::WHITE,
        );
        Some(r)
    }
}

impl Editor {
    pub(super) fn figure(&self, k: NodeId) -> Option<&Figure> {
        self.run.report.as_ref()?.figures.get(&k)
    }

    pub(super) fn enlarged_figure(&mut self, ui: &mut Ui) -> bool {
        let Some(key) = self.enlarged else {
            return false;
        };
        if self.figure(key).is_none() {
            if self.run.report.is_some() {
                self.enlarged = None
            }
            return false;
        }
        let back = ui
            .horizontal(|ui| {
                let back = ui.button(tr("Retour au graphe")).clicked();
                ui.label(self.sheet.nodes[&key].kind.spec().title);
                back
            })
            .inner;
        if back || ui.input_mut(|i| i.consume_key(Modifiers::NONE, eframe::egui::Key::Escape)) {
            self.enlarged = None;
            return false;
        }
        let Some(fig) = self.figure(key) else {
            return false;
        };
        let size = vec2(
            ui.available_width().max(180.),
            (ui.available_height() - 103.).max(140.),
        );
        let (area, response) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter_at(area);
        p.rect_filled(area, 6., colors().background);
        let mut message = tr("Survolez l’image pour lire une valeur.").to_owned();
        if let Some(rect) = fig.paint(&p, area.shrink(5.))
            && let Some(point) = response.hover_pos().filter(|pos| rect.contains(*pos))
        {
            let pos = (point - rect.min) / rect.size();
            let [w, h] = fig.image.resolution();
            let pixel = |q: f32, n: usize| ((q * n as f32) as usize).min(n - 1);
            message = fig.detail(pixel(pos.x, w), pixel(pos.y, h));
            p.vline(
                point.x,
                rect.y_range(),
                (1., Color32::WHITE.gamma_multiply(0.45)),
            );
            p.hline(
                rect.x_range(),
                point.y,
                (1., Color32::WHITE.gamma_multiply(0.45)),
            );
        }
        ui.label(mono(message, colors().accent));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distributions_include_boundary_bytes_with_exact_multiplicity() {
        let bytes = [0, 255, 255, 0, 255];
        let h = Figure::make(Kind::Histogram, &bytes, None).unwrap();
        assert_eq!((h.counts[0], h.counts[255]), (2, 3));
        assert!(h.detail(255, 0).contains("60.00 %"));
        let pairs = Figure::make(Kind::Digram, &bytes, None).unwrap();
        assert_eq!(pairs.counts[65535], 1);
        assert_eq!(pairs.counts[255 * 256], 2);
        assert_eq!(pairs.counts[255], 1);
        assert_eq!(pairs.counts.iter().sum::<u32>(), 4);
        assert!(pairs.detail(0, 255).contains("00 → FF"));
        assert!(Figure::make(Kind::Digram, &[0], None).is_err());
        let layers = Figure::make(Kind::Layers, &[255; 512], None).unwrap();
        assert!(layers.counts[255 * 256..].iter().all(|&n| n == 2));
        assert!(layers.detail(255, 255).contains("[0x1FE, 0x200)"));
    }

    #[test]
    fn images_validate_dimensions_before_unpacking_and_share_the_field_decoder() {
        let bytes = &include_bytes!("../../../../examples/models/medias.bin")[8..824];
        let fig = Figure::make(Kind::Image, bytes, None).unwrap();
        assert_eq!(fig.image.resolution(), [64, 64]);
        assert!(Figure::make(Kind::Image, &bytes[..32], None).is_err());
        let rgba = [0x37, 0x68, 0xF9, 0xFF];
        let fig = Figure::make(Kind::Rgba, &rgba, Some((1, 1))).unwrap();
        assert!(fig.detail(0, 0).contains("#3768F9FF"));
        for size in [(0, 1), (u64::MAX, 1), (4097, 1), (4096, 1025), (2, 2)] {
            assert!(Figure::make(Kind::Rgba, &rgba, Some(size)).is_err());
        }
    }

    #[test]
    fn too_many_previews_fail_individually_without_preventing_other_outputs() {
        let mut sheet = Sheet::gallery(false);
        for _ in 0..15 {
            let k = sheet.add(Kind::Histogram, [0., 0.]).unwrap();
            sheet.connect(Pin::output(2, 0), Pin::input(k, 0)).unwrap();
        }
        let k = sheet.add(Kind::Length, [0., 0.]).unwrap();
        let data = eval::Input {
            model: None,
            keys: Default::default(),
            source: hexaforge_core::Snapshot::bytes(vec![0, 255, 1]),
            selection: Some(0..3),
        };
        let report = sheet.evaluate(&data, &mut |_, _| true).unwrap();
        assert_eq!(report.entries[&k].as_deref().unwrap(), "3");
        assert_eq!(report.figures.len(), 16);
        assert_eq!(report.errors(), 2);
    }
}
