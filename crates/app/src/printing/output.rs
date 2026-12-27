use super::layout::{Layout, Settings, Source};
use crate::interface::tr;
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref, Str};
use std::{
    io::{self, Write},
    path::Path,
};

const MAX_SHEETS: u64 = 4096;

#[derive(Clone, Copy)]
pub(super) struct Batch {
    pub first: u64,
    pub last: u64,
    pub copies: u8,
    pub collate: bool,
}
impl Batch {
    pub fn sheets(self, total: u64) -> io::Result<u64> {
        if self.first == 0
            || self.first > self.last
            || self.last > total
            || !(1..=99).contains(&self.copies)
        {
            return Err(io::Error::other(tr(
                "Plage de pages ou nombre de copies invalide.",
            )));
        }
        (self.last - self.first + 1)
            .checked_mul(u64::from(self.copies))
            .filter(|&n| n <= MAX_SHEETS)
            .ok_or_else(|| {
                io::Error::other(tr(
                    "Limite de 4096 pages par envoi, copies comprises. Réduisez la plage.",
                ))
            })
    }
    fn number(self, index: u64) -> u64 {
        self.first
            + if self.collate {
                index % (self.last - self.first + 1)
            } else {
                index / u64::from(self.copies)
            }
    }
}

fn interrupted() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, tr("Impression annulée."))
}

pub(super) fn render(
    source: &Source,
    settings: &Settings,
    batch: Batch,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> io::Result<Vec<u8>> {
    let layout = settings.layout(source)?;
    source.data.check_sources()?;
    let sheets = batch.sheets(layout.pages)?;
    let mut pdf = Pdf::new();
    let root = Ref::new(1);
    let tree = Ref::new(2);
    let font = Ref::new(3);
    let font_name = Name(b"F");
    pdf.catalog(root).pages(tree);
    pdf.type1_font(font)
        .base_font(Name(settings.font().as_bytes()))
        .encoding_predefined(Name(b"WinAnsiEncoding"));
    let page_ref = |i| Ref::new(4 + i as i32);
    let stream_ref = |n: u64| page_ref(sheets + (n - batch.first));
    pdf.pages(tree)
        .kids((0..sheets).map(page_ref))
        .count(sheets as i32);
    // Each distinct page is read only once, even when the job has many copies.
    let mut highest = 0;
    for i in 0..sheets {
        if !progress(i, sheets) {
            return Err(interrupted());
        }
        let n = batch.number(i);
        if n > highest {
            let stream = page_content(source, settings, &layout, n, font_name)?;
            if pdf.len() + stream.len() > (64 << 20) {
                return Err(io::Error::other(tr(
                    "PDF trop volumineux. Réduisez la plage de pages.",
                )));
            }
            pdf.stream(stream_ref(n), &stream);
            highest = n;
        }
        let mut page = pdf.page(page_ref(i));
        page.media_box(Rect::new(0., 0., layout.width, layout.height));
        page.parent(tree).contents(stream_ref(n));
        page.resources().fonts().pair(font_name, font);
        page.finish();
    }
    if !progress(sheets, sheets) {
        return Err(interrupted());
    }
    source.data.check_sources()?;
    let bytes = pdf.finish();
    if bytes.len() > (64 << 20) {
        return Err(io::Error::other(tr(
            "PDF trop volumineux. Réduisez la plage de pages.",
        )));
    }
    Ok(bytes)
}

fn page_content(
    source: &Source,
    settings: &Settings,
    layout: &Layout,
    n: u64,
    font: Name<'_>,
) -> io::Result<pdf_writer::Buf> {
    let mut text = Content::new();
    text.begin_text().set_font(font, f32::from(settings.size));
    for (y, line) in layout.page(source, settings, n)?.lines {
        text.set_text_matrix([1., 0., 0., 1., layout.left, layout.height - y]);
        let encoded = encoding_rs::WINDOWS_1252.encode(&line).0;
        text.show(Str(&encoded));
    }
    text.end_text();
    Ok(text.finish())
}

pub(super) fn save_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap_or_else(|| Path::new(".")))?;
    tmp.write_all(bytes)?;
    tmp.as_file_mut().sync_all()?;
    tmp.persist_noclobber(path).map_err(|e| e.error)?;
    Ok(())
}

#[cfg(target_os = "linux")]
pub(super) fn spool<R>(bytes: &[u8], send: impl FnOnce(&Path) -> io::Result<R>) -> io::Result<R> {
    let mut tmp = tempfile::Builder::new()
        .prefix("hexaforge-")
        .suffix(".pdf")
        .tempfile()?;
    tmp.write_all(bytes)?;
    tmp.flush()?;
    send(tmp.path())
}
