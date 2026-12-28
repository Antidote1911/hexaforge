use super::options::{Mode, Palette, Settings};
use crate::interface::tr;
use eframe::egui::{Color32, ColorImage};
use hexaforge_core::Snapshot;
use std::{io, ops::Range};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Geometry {
    pub span: Range<u64>,
    pub step: u64,
    pub columns: usize,
    pub rows: usize,
}
impl Geometry {
    pub fn new(span: Range<u64>, height: usize, settings: Settings) -> Self {
        let unit = settings.mode.unit();
        let size = span.end - span.start;
        let columns = (settings.columns as usize).min(size.div_ceil(unit).max(1) as usize);
        let capacity =
            (height.clamp(1, 1024) * columns).min(if size > 64 << 20 { 16384 } else { 65536 });
        let units = size.div_ceil(unit);
        let step = units.div_ceil(capacity as u64).max(1) * unit;
        let rows = size.div_ceil(step).div_ceil(columns as u64).max(1) as usize;
        Self {
            span,
            step,
            columns,
            rows,
        }
    }
    pub fn at(&self, index: usize) -> u64 {
        self.span
            .start
            .saturating_add((index as u64).saturating_mul(self.step))
            .min(self.span.end)
    }
    pub fn index(&self, at: u64) -> usize {
        (at.saturating_sub(self.span.start) / self.step) as usize
    }
    pub fn row(&self, at: u64) -> usize {
        self.index(at) / self.columns
    }
}
pub fn class(b: u8) -> Color32 {
    let [r, g, b] = match b {
        0 => [43, 54, 76],
        1..=31 | 127 => [210, 143, 80],
        32..=126 => [73, 183, 165],
        255 => [222, 225, 247],
        _ => [81, 110, 171],
    };
    Color32::from_rgb(r, g, b)
}
fn ramp(colors: &[[u8; 3]], value: u8) -> Color32 {
    let scaled = value as usize * (colors.len() - 1);
    let at = (scaled / 255).min(colors.len() - 2);
    let t = scaled - 255 * at;
    let [r, g, b] = std::array::from_fn(|i| {
        ((colors[at][i] as usize * (255 - t) + colors[at + 1][i] as usize * t) / 255) as u8
    });
    Color32::from_rgb(r, g, b)
}
fn palette(s: Settings, b: u8) -> Color32 {
    match s.palette {
        Palette::Ascii => class(b),
        Palette::Rainbow => ramp(
            &[
                [69, 39, 110],
                [61, 109, 218],
                [51, 214, 178],
                [232, 218, 87],
                [220, 66, 100],
            ],
            b,
        ),
        Palette::Heat => ramp(
            &[
                [25, 19, 40],
                [134, 44, 90],
                [233, 87, 48],
                [255, 186, 67],
                [255, 251, 209],
            ],
            b,
        ),
        Palette::Ocean => ramp(
            &[
                [15, 26, 52],
                [41, 75, 142],
                [30, 153, 187],
                [116, 226, 201],
                [235, 251, 219],
            ],
            b,
        ),
        Palette::Gray => Color32::from_gray(b),
        Palette::Gradient => ramp(&[s.low, s.high], b),
    }
}
fn adjust(c: Color32, s: Settings) -> Color32 {
    if s.contrast == 0 && s.brightness == 0 {
        return c;
    }
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let f = |v: u8| {
        ((((v as i32 - 128) * (s.contrast as i32 + 100)) / 100
            + 128
            + s.brightness as i32 * 255 / 100)
            .clamp(0, 255)) as u8
    };
    Color32::from_rgba_unmultiplied(f(r), f(g), f(b), a)
}
fn density(bytes: &[u8], mode: Mode) -> u8 {
    if mode == Mode::Entropy {
        let mut counts = [0u16; 256];
        for &b in bytes {
            counts[b as usize] += 1;
        }
        let entropy = counts
            .iter()
            .filter(|&&n| n > 0)
            .map(|&n| {
                let p = n as f64 / bytes.len() as f64;
                -p * p.log2()
            })
            .sum::<f64>();
        return (entropy / 8. * 255.).round() as u8;
    }
    let count = bytes
        .iter()
        .filter(|&&v| {
            if mode == Mode::Ascii {
                (32..=126).contains(&v)
            } else {
                v == 0
            }
        })
        .count();
    (count * 255 / bytes.len()) as u8
}
fn color(s: Settings, big: bool, bytes: &[u8]) -> Color32 {
    let Some(&v) = bytes.first() else {
        return Color32::TRANSPARENT;
    };
    let c = match s.mode {
        Mode::Class => class(v),
        Mode::Value => palette(s, v),
        Mode::Zeros => {
            if v == 0 {
                Color32::from_rgb(90, 209, 187)
            } else {
                Color32::from_rgb(33, 43, 61)
            }
        }
        Mode::Entropy | Mode::ZeroCount | Mode::Ascii => palette(s, density(bytes, s.mode)),
        Mode::Rgba if bytes.len() >= 4 => {
            Color32::from_rgba_unmultiplied(v, bytes[1], bytes[2], bytes[3])
        }
        Mode::Rgb565 if bytes.len() >= 2 => {
            let pair = [v, bytes[1]];
            let n = if big {
                u16::from_be_bytes(pair)
            } else {
                u16::from_le_bytes(pair)
            };
            Color32::from_rgb(
                ((n >> 11) * 255 / 31) as u8,
                (((n >> 5) & 63) * 255 / 63) as u8,
                ((n & 31) * 255 / 31) as u8,
            )
        }
        _ => Color32::TRANSPARENT,
    };
    adjust(c, s)
}
pub fn render(
    source: &Snapshot,
    g: &Geometry,
    s: Settings,
    big: bool,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<ColorImage> {
    let mut image = ColorImage::filled([g.columns, g.rows], Color32::TRANSPARENT);
    if s.mode == Mode::Marks {
        return Ok(image);
    }
    let runs = source.mapped_ranges(g.span.clone())?;
    let mut run = 0;
    let mut data = [0u8; 256];
    let mut last = None;
    let count = image.pixels().len() as u64;
    for (i, pixel) in image.pixels_mut().iter_mut().enumerate() {
        if i % 64 == 0 && !progress(i as u64, count) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                tr("Mini-carte annulée"),
            ));
        }
        let start = g.at(i);
        if start >= g.span.end {
            break;
        }
        while run < runs.len() && runs[run].end <= start {
            run += 1;
        }
        let Some(range) = runs.get(run) else {
            break;
        };
        let at = start.max(range.start);
        if at >= g.at(i + 1) {
            continue;
        }
        let (from, n) = if s.mode.aggregate() {
            let block = if g.step < 128 {
                at - (at - range.start) % 128
            } else {
                at
            };
            (block, (range.end - block).min(g.step.clamp(128, 256)))
        } else {
            (at, s.mode.unit().min(range.end - at))
        };
        if let Some((before, c)) = last
            && before == from
        {
            *pixel = c;
            continue;
        }
        let buf = &mut data[..n as usize];
        if g.step >= 4096 {
            source.read_sample(from, buf)?;
        } else {
            source.read(from, buf)?;
        }
        *pixel = color(s, big, buf);
        last = Some((from, *pixel));
    }
    Ok(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_classes_and_color_formats() {
        let mut s = Settings::default();
        for b in [0, 1, 32, 89, 127, 201, 255] {
            assert_eq!(color(s, false, &[b]), class(b));
        }
        s.mode = Mode::Rgb565;
        assert_eq!(color(s, false, &[0, 248]), Color32::RED);
        assert_eq!(color(s, true, &[0, 31]), Color32::BLUE);
        assert_eq!(color(s, false, &[255]), Color32::TRANSPARENT);
        s.mode = Mode::Rgba;
        assert_eq!(
            color(s, false, &[7, 19, 32, 255]),
            Color32::from_rgb(7, 19, 32)
        );
        assert_eq!(color(s, true, &[1, 2, 3, 0]), Color32::TRANSPARENT);
        s.mode = Mode::Zeros;
        assert_ne!(color(s, true, &[0]), color(s, true, &[255]));
    }
    #[test]
    fn densities_entropy_and_palette_extremes() {
        assert_eq!(density(&[0, 1, 2, 0], Mode::ZeroCount), 127);
        assert_eq!(density(&[31, 32, 65, 127], Mode::Ascii), 127);
        assert_eq!(density(&[55; 128], Mode::Entropy), 0);
        assert_eq!(density(&(0..=255).collect::<Vec<_>>(), Mode::Entropy), 255);
        let mut s = Settings {
            palette: Palette::Gradient,
            low: [3, 17, 245],
            high: [218, 186, 149],
            ..Default::default()
        };
        assert_eq!(palette(s, 0), Color32::from_rgb(3, 17, 245));
        assert_eq!(palette(s, 255), Color32::from_rgb(218, 186, 149));
        for p in [
            Palette::Gray,
            Palette::Rainbow,
            Palette::Ascii,
            Palette::Heat,
            Palette::Ocean,
            Palette::Gradient,
        ] {
            s.palette = p;
            assert_ne!(palette(s, 0), palette(s, 255));
        }
        s.brightness = 100;
        assert_eq!(adjust(Color32::BLACK, s), Color32::WHITE);
    }
    #[test]
    fn holes_are_not_zeroes_and_jobs_can_cancel() -> io::Result<()> {
        let source = Snapshot::from_regions(vec![(0, vec![0, 255]), (5, vec![42, 65])])?;
        let s = Settings {
            columns: 4,
            ..Default::default()
        };
        let g = Geometry::new(0..7, 32, s);
        let image = render(&source, &g, s, false, &mut |_, _| true)?;
        assert_eq!(
            image.pixels(),
            [
                class(0),
                class(255),
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                Color32::TRANSPARENT,
                class(42),
                class(65),
                Color32::TRANSPARENT
            ]
        );
        assert!(render(&source, &g, s, false, &mut |_, _| false).is_err());
        Ok(())
    }
    #[test]
    fn late_data_in_a_sparse_document_is_visible_without_reading_gaps() -> io::Result<()> {
        let size = 5u64 << 30;
        let source = Snapshot::from_regions(vec![(1, vec![65]), (size - 2, vec![234, 255])])?;
        let s = Settings::default();
        let g = Geometry::new(0..size, 900, s);
        let image = render(&source, &g, s, false, &mut |_, _| true)?;
        assert!(image.pixels().len() <= 16384);
        assert_eq!(image.pixels()[0], class(65));
        assert_eq!(image.pixels()[g.index(size - 2)], class(234));
        assert_eq!(image.pixels()[g.index(size / 2)], Color32::TRANSPARENT);
        Ok(())
    }
}
