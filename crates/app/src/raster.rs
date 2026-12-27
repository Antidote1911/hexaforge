//! Shared image decoder for field and graph previews.
use crate::interface::tr;
use ::image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits};
use eframe::egui::ColorImage;
use std::io;
use std::sync::Arc;

pub(crate) const SIDE: u32 = 4096;
const MAX_PIXELS: u64 = 4 * 1024 * 1024;
pub(crate) fn dimensions(w: u32, h: u32) -> io::Result<[usize; 2]> {
    if w == 0 || h == 0 || w > SIDE || h > SIDE || u64::from(w) * u64::from(h) > MAX_PIXELS {
        return Err(io::Error::other(tr(
            "Dimensions requises de 1 à 4 096 par côté et 4 194 304 pixels au maximum.",
        )));
    }
    Ok([w as usize, h as usize])
}

pub(crate) struct Frame {
    pub name: String,
    pub pixels: Arc<ColorImage>,
}

pub(crate) fn read_encoded(bytes: &[u8]) -> io::Result<Frame> {
    let mut reader = ImageReader::new(io::Cursor::new(bytes)).with_guessed_format()?;
    let Some(
        format @ (ImageFormat::Png
        | ImageFormat::Jpeg
        | ImageFormat::WebP
        | ImageFormat::Gif
        | ImageFormat::Bmp),
    ) = reader.format()
    else {
        return Err(io::Error::other(tr(
            "Image PNG, JPEG, GIF, WebP ou BMP attendue.",
        )));
    };
    let mut limits = Limits::default();
    limits.max_image_width = Some(SIDE);
    limits.max_image_height = Some(SIDE);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let decoder = reader.into_decoder().map_err(io::Error::other)?;
    let (w, h) = decoder.dimensions();
    let size = dimensions(w, h)?;
    let image = DynamicImage::from_decoder(decoder)
        .map_err(io::Error::other)?
        .into_rgba8();
    Ok(Frame {
        name: format!("{format:?}").to_ascii_uppercase(),
        pixels: Arc::new(ColorImage::from_rgba_unmultiplied(size, &image)),
    })
}
