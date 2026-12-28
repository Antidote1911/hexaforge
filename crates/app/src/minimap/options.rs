use crate::interface::tr;
use crate::theme::*;
use eframe::egui::*;
use serde::{Deserialize, Serialize};

macro_rules! choices {
    ($name:ident, $($kind:ident => $label:literal),+ $(,)?) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
        pub enum $name { $($kind),+ }
        impl $name {
            pub fn label(self)->&'static str { tr(match self { $(Self::$kind => $label),+ }) }
            pub(super) fn picker(&mut self,ui:&mut Ui,title:&str) {
                ui.horizontal_wrapped(|ui|{
                    ui.label(small(tr(title)));
                    $(ui.selectable_value(self,Self::$kind,tr(Self::$kind.label()));)+
                });
            }
        }
    };
}
choices!(Mode,Class=>"Classe d’octet",Value=>"Valeur d’octet",Entropy=>"Entropie locale",
    Zeros=>"Octets nuls",ZeroCount=>"Densité de zéros",Ascii=>"Densité ASCII",
    Rgb565=>"RGB565",Rgba=>"RGBA8",Marks=>"Surlignages");
choices!(Palette,Ascii=>"ASCII",Rainbow=>"Arc-en-ciel",Heat=>"Chaleur",Ocean=>"Océan",Gray=>"Gris",Gradient=>"Dégradé");
impl Mode {
    pub fn unit(self) -> u64 {
        match self {
            Self::Rgb565 => 2,
            Self::Rgba => 4,
            _ => 1,
        }
    }
    pub fn aggregate(self) -> bool {
        matches!(self, Self::Entropy | Self::ZeroCount | Self::Ascii)
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub left: bool,
    pub width: u16,
    pub columns: u16,
    pub zoom: u16,
    pub step: u16,
    pub mode: Mode,
    pub palette: Palette,
    pub low: [u8; 3],
    pub high: [u8; 3],
    pub contrast: i16,
    pub brightness: i16,
    pub marks: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            left: false,
            width: 105,
            columns: 32,
            zoom: 1,
            step: 4,
            mode: Mode::Class,
            palette: Palette::Ocean,
            low: [18, 24, 44],
            high: [104, 226, 194],
            contrast: 0,
            brightness: 0,
            marks: true,
        }
    }
}
impl Settings {
    pub const WIDTHS: std::ops::RangeInclusive<u16> = 56..=600;
    pub fn clamp_values(&mut self) {
        self.width = self.width.clamp(*Self::WIDTHS.start(), *Self::WIDTHS.end());
        self.columns = self.columns.clamp(1, 128);
        self.zoom = self.zoom.clamp(1, 4096);
        self.step = self.step.clamp(1, 32);
        self.brightness = self.brightness.clamp(-100, 100);
        self.contrast = self.contrast.clamp(-100, 100);
    }
    pub fn menu(&mut self, ui: &mut Ui) {
        ui.set_width(302.);
        ui.horizontal(|ui| {
            ui.strong(tr("Mini-carte"));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button(tr("Masquer")).clicked() {
                    self.enabled = false;
                    ui.close();
                }
                if ui.button(tr("Réinitialiser")).clicked() {
                    *self = Self {
                        enabled: true,
                        ..Default::default()
                    };
                }
            });
        });
        ui.separator();
        ScrollArea::vertical()
            .max_height((ui.ctx().content_rect().height() - 110.).max(176.))
            .show(ui, |ui| {
                self.mode.picker(ui, tr("Données"));
                if matches!(
                    self.mode,
                    Mode::Value | Mode::Entropy | Mode::ZeroCount | Mode::Ascii
                ) {
                    self.palette.picker(ui, "Palette");
                    if self.palette == Palette::Gradient {
                        ui.horizontal(|ui| {
                            ui.label(tr("Début"));
                            ui.color_edit_button_srgb(&mut self.low);
                            ui.label(tr("Fin"));
                            ui.color_edit_button_srgb(&mut self.high);
                        });
                    }
                }
                if self.mode == Mode::Class {
                    ui.horizontal_wrapped(|ui| {
                        for (b, label) in [
                            (0, "00"),
                            (65, "ASCII"),
                            (10, tr("Contrôle")),
                            (180, tr("Étendu")),
                            (255, "FF"),
                        ] {
                            ui.colored_label(
                                colors().readable(
                                    super::raster::class(b).lerp_to_gamma(Color32::WHITE, 0.28),
                                ),
                                label,
                            );
                        }
                    });
                }
                ui.checkbox(&mut self.marks, tr("Signets et résultats"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Position");
                    ui.selectable_value(&mut self.left, true, tr("Gauche"));
                    ui.selectable_value(&mut self.left, false, tr("Droite"));
                });
                ui.add(slider(
                    Slider::new(&mut self.width, Self::WIDTHS).text(tr("Largeur")),
                ));
                ui.add(slider(
                    Slider::new(&mut self.zoom, 1..=4096)
                        .logarithmic(true)
                        .text("Zoom"),
                ));
                ui.add(slider(
                    Slider::new(&mut self.contrast, -100..=100).text(tr("Contraste")),
                ));
                ui.add(slider(
                    Slider::new(&mut self.brightness, -100..=100).text(tr("Luminosité")),
                ));
                ui.horizontal(|ui| {
                    ui.label(tr("Colonnes"));
                    if ui.button("−").clicked() {
                        self.columns = self.columns.saturating_sub(self.step).max(1);
                    }
                    ui.add(DragValue::new(&mut self.columns).range(1..=128));
                    if ui.button("+").clicked() {
                        self.columns = (self.columns + self.step).min(128);
                    }
                    ui.separator();
                    ui.label(tr("Pas"));
                    ui.add(DragValue::new(&mut self.step).range(1..=32));
                });
                ui.label(small(tr("Molette pour zoomer · glisser pour naviguer")));
            });
    }
}
