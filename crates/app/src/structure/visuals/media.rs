mod audio;
mod geo;
mod picture;
mod time;

use super::*;
use crate::interface::tr;

pub(super) fn texture(
    source: &Snapshot,
    range: Range<u64>,
) -> io::Result<std::sync::Arc<ColorImage>> {
    picture::texture(source, range)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Encoded,
    Raw,
    Audio,
    Date,
    Geo,
}

pub(super) struct Media {
    tab: Tab,
    picture: picture::Picture,
    audio: audio::Audio,
    geo: geo::Coordinates,
    big: bool,
}

impl Media {
    pub fn new(field: &Field) -> Self {
        let n = field.range.end.saturating_sub(field.range.start);
        Self {
            tab: if matches!(
                field.name.to_ascii_lowercase().as_str(),
                "gps" | "latlon" | "coordonnees" | "coordinates"
            ) {
                Tab::Geo
            } else if matches!(n, 2 | 4 | 8) {
                Tab::Date
            } else {
                Tab::Encoded
            },
            picture: picture::Picture::new(n),
            audio: audio::Audio::new(field.big),
            geo: geo::Coordinates::new(field),
            big: field.big,
        }
    }

    pub fn stop(&mut self) {
        self.audio.stop();
        self.geo.cancel_confirmation();
    }

    pub fn draw(
        &mut self,
        ui: &mut Ui,
        source: &Snapshot,
        range: &Range<u64>,
        base: Base,
        online: bool,
    ) -> Option<Range<u64>> {
        ui.horizontal_wrapped(|ui| {
            for (tab, name) in [
                (Tab::Encoded, tr("Image encodée")),
                (Tab::Raw, tr("Bitmap brut")),
                (Tab::Audio, tr("Audio PCM")),
                (Tab::Date, tr("Horodatage")),
                (Tab::Geo, tr("Coordonnées")),
            ] {
                ui.selectable_value(&mut self.tab, tab, tr(name));
            }
        });
        if self.tab != Tab::Audio {
            self.audio.stop();
        }
        if self.tab != Tab::Geo {
            self.geo.cancel_confirmation();
        }
        match self.tab {
            Tab::Geo => self.geo.draw(ui, source, range, base, online),
            Tab::Encoded | Tab::Raw => self.picture.draw(ui, source, range, self.tab == Tab::Raw),
            Tab::Audio => self.audio.draw(ui, source, range, base),
            Tab::Date => {
                time::draw(ui, source, range, &mut self.big);
                None
            }
        }
    }
}

fn order(ui: &mut Ui, big: &mut bool) {
    ui.selectable_value(big, false, "LE")
        .on_hover_text("Little endian");
    ui.selectable_value(big, true, "BE")
        .on_hover_text("Big endian");
}

#[cfg(test)]
mod tests;
