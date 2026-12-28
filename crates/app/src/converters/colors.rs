use super::*;
use crate::interface::tr;
use color::{Srgb, parse_color};
use std::sync::OnceLock;

// For the reverse lookup keep one spelling per RGB triplet. Input accepts
// alternate CSS spellings and aliases through the same parser as hex colors.
const CSS: &str = "
aliceblue antiquewhite aqua aquamarine azure beige bisque black blanchedalmond blue
blueviolet brown burlywood cadetblue chartreuse chocolate coral cornflowerblue cornsilk crimson
darkblue darkcyan darkgoldenrod darkgray darkgreen darkkhaki darkmagenta darkolivegreen darkorange
darkorchid darkred darksalmon darkseagreen darkslateblue darkslategray darkturquoise darkviolet
deeppink deepskyblue dimgray dodgerblue firebrick floralwhite forestgreen fuchsia gainsboro
ghostwhite gold goldenrod gray green greenyellow honeydew hotpink indianred indigo ivory khaki
lavender lavenderblush lawngreen lemonchiffon lightblue lightcoral lightcyan lightgoldenrodyellow
lightgray lightgreen lightpink lightsalmon lightseagreen lightskyblue lightslategray lightsteelblue
lightyellow lime limegreen linen maroon mediumaquamarine mediumblue mediumorchid mediumpurple
mediumseagreen mediumslateblue mediumspringgreen mediumturquoise mediumvioletred midnightblue
mintcream mistyrose moccasin navajowhite navy oldlace olive olivedrab orange orangered orchid
palegoldenrod palegreen paleturquoise palevioletred papayawhip peachpuff peru pink plum powderblue
purple rebeccapurple red rosybrown royalblue saddlebrown salmon sandybrown seagreen seashell sienna
silver skyblue slateblue slategray snow springgreen steelblue tan teal thistle tomato turquoise
violet wheat white whitesmoke yellow yellowgreen transparent";

type Rgba = [u8; 4];

fn css(text: &str) -> Option<Rgba> {
    Some(
        parse_color(text.trim())
            .ok()?
            .to_alpha_color::<Srgb>()
            .to_rgba8()
            .to_u8_array(),
    )
}

fn name(rgba: Rgba) -> Option<&'static str> {
    static TABLE: OnceLock<Vec<(&str, Rgba)>> = OnceLock::new();
    TABLE
        .get_or_init(|| {
            CSS.split_whitespace()
                .filter_map(|s| Some((s, css(s)?)))
                .collect()
        })
        .iter()
        .find(|(_, value)| *value == rgba)
        .map(|(key, _)| *key)
}

fn parse(text: &str) -> Option<Rgba> {
    let text = text.trim();
    if let Some(value) = css(text) {
        return Some(value);
    }
    let text = text
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(text);
    let mut rgba = [255; 4];
    let mut count = 0;
    for (index, word) in text.split(',').enumerate() {
        let word = word.trim();
        let value = if let Some(percent) = word.strip_suffix('%') {
            percent.parse::<f64>().ok()? / 100.
        } else {
            word.parse::<f64>().ok()?
        };
        if !(0.0..=1.0).contains(&value) {
            return None;
        }
        *rgba.get_mut(index)? = (value * 255.).round() as u8;
        count += 1;
    }
    (count >= 3).then_some(rgba)
}

fn hex([r, g, b, a]: Rgba) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

fn vector(rgba: Rgba, percent: bool) -> String {
    let parts = rgba.map(|v| {
        let normalized = v as f64 / 255.;
        if percent {
            format!("{:.1}%", normalized * 100.)
        } else {
            format!("{normalized:.4}")
        }
    });
    format!("[{}]", parts.join(", "))
}

#[derive(Clone)]
pub(super) struct Picker {
    rgba: Rgba,
    input: String,
    error: Option<&'static str>,
}

impl Default for Picker {
    fn default() -> Self {
        Self {
            rgba: [100, 149, 237, 255],
            input: "cornflowerblue".into(),
            error: None,
        }
    }
}

impl Picker {
    fn set(&mut self, rgba: Rgba) {
        self.rgba = rgba;
        self.input = hex(rgba);
        self.error = None;
    }

    pub(super) fn outputs(&self) -> [(&'static str, Option<String>); 4] {
        [
            (tr("Hexadécimal"), Some(hex(self.rgba))),
            (tr("Vecteur"), Some(vector(self.rgba, false))),
            (tr("Pourcentage"), Some(vector(self.rgba, true))),
            (tr("Nom CSS"), name(self.rgba).map(str::to_owned)),
        ]
    }
    pub(super) fn valid(&self) -> bool {
        self.error.is_none()
    }
    pub(super) fn picker(&mut self, ui: &mut Ui, tab: &Tab) {
        ui.horizontal_wrapped(|ui| {
            // egui's picker round-trips through premultiplied components even
            // when untouched. Keep the sampled bytes until the user edits it.
            let mut picked = self.rgba;
            if ui
                .color_edit_button_srgba_unmultiplied(&mut picked)
                .changed()
            {
                self.set(picked);
            }
            let mut current = self.rgba;
            let mut changed = false;
            for (index, channel) in ["R", "G", "B", "A"].into_iter().enumerate() {
                ui.label(small(channel));
                changed |= ui
                    .add(DragValue::new(&mut current[index]).range(0..=255))
                    .changed();
            }
            if changed {
                self.set(current);
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add(
                    TextEdit::singleline(&mut self.input)
                        .font(TextStyle::Monospace)
                        .desired_width(292.)
                        .char_limit(180),
                )
                .changed()
            {
                if let Some(value) = parse(&self.input) {
                    self.rgba = value;
                    self.error = None;
                } else {
                    self.error = Some("Couleur CSS, vecteur ou pourcentages attendus.");
                }
            }
            for (label, width) in [("RGB", 3), ("RGBA", 4)] {
                if ui
                    .button(label)
                    .on_hover_text(tr("Lire dans le document"))
                    .clicked()
                {
                    if let Some(bytes) = sample(tab, width) {
                        let mut rgba = [255; 4];
                        rgba[..width].copy_from_slice(&bytes);
                        self.set(rgba);
                    } else {
                        self.error = Some("Lecture incomplète à cette position.");
                    }
                }
            }
        });
        if let Some(error) = self.error {
            warning(ui, error);
        }
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
        eframe::egui::color_picker::show_color_at(
            ui.painter(),
            Color32::from_rgba_unmultiplied(self.rgba[0], self.rgba[1], self.rgba[2], self.rgba[3]),
            rect,
        );
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, tab: &Tab) {
        self.picker(ui, tab);
        Grid::new("color-outputs")
            .spacing([12., 8.])
            .show(ui, |ui| {
                for (label, value) in self.outputs() {
                    ui.label(tr(label));
                    if let Some(value) = value {
                        ui.label(mono(&value, colors().text));
                        copy(ui, &value);
                    } else {
                        ui.label(small(tr("Aucun nom exact")));
                    }
                    ui.end_row();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_names_and_short_hex() {
        for keyword in CSS.split_whitespace() {
            let value = parse(keyword).unwrap_or_else(|| panic!("{keyword}"));
            assert_eq!(name(value), Some(keyword));
        }
        assert_eq!(parse("#abc8"), Some([170, 187, 204, 136]));
        assert_eq!(parse("ReBeccAPurple"), Some([102, 51, 153, 255]));
        assert_eq!(name([1, 2, 3, 255]), None);
        assert_eq!(parse("cyan"), parse("aqua"));
        assert_eq!(parse("0.5, 0, 1"), Some([128, 0, 255, 255]));
        for bad in [
            "red?",
            "[0.5]",
            "2, 0, 0",
            "0,0,0,0,0",
            "NaN,0,1",
            "-1%,0,0",
        ] {
            assert_eq!(parse(bad), None);
        }
    }
    #[test]
    fn all_components_and_alpha_round_trip() {
        for value in 0..=255 {
            let rgba = [value, 255 - value, 42, value];
            assert_eq!(parse(&hex(rgba)), Some(rgba));
            assert_eq!(parse(&vector(rgba, false)), Some(rgba));
            assert_eq!(parse(&vector(rgba, true)), Some(rgba));
        }
    }
}
