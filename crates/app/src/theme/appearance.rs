mod editor;
mod files;
use crate::config;
pub(crate) use editor::swatches;
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::{
    cell::Cell,
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub(crate) type Swatches = [[u8; 3]; 12];
const fn rgb(hex: u32) -> [u8; 3] {
    let [_, r, g, b] = hex.to_be_bytes();
    [r, g, b]
}
const fn scheme(hex: [u32; 12]) -> Swatches {
    let mut out = [[0; 3]; 12];
    let mut i = 0;
    while i < out.len() {
        out[i] = rgb(hex[i]);
        i += 1;
    }
    out
}
pub(crate) const THEMES: [(&str, Swatches); 11] = [
    (
        "Graphite",
        scheme([
            0x101319, 0x171b23, 0x202631, 0x2f3745, 0xdce3ee, 0x95a4b9, 0x66c4ff, 0x224b6c,
            0xffb960, 0x6cd7c1, 0x182431, 0x79899d,
        ]),
    ),
    (
        "Abysses",
        scheme([
            0x07151c, 0x0d212b, 0x122d39, 0x234453, 0xd5e9ef, 0x8eafbe, 0x31d5c6, 0x165553,
            0xffaf73, 0x83caff, 0x102e36, 0x608794,
        ]),
    ),
    (
        "Aubergine",
        scheme([
            0x15121d, 0x201b2b, 0x2d253c, 0x463b58, 0xeee9fa, 0xb7abc8, 0xc0a1ff, 0x573f78,
            0xffba7c, 0x7be6cc, 0x2d2340, 0x827298,
        ]),
    ),
    (
        "Ambre",
        scheme([
            0x151411, 0x201e1b, 0x2b2824, 0x453e33, 0xf0e8d8, 0xb8ac99, 0xffbe66, 0x664820,
            0xff8e72, 0x9bd2ae, 0x30291e, 0x8f8475,
        ]),
    ),
    (
        "Charbon",
        scheme([
            0x1a1a1a, 0x222222, 0x2d2d2d, 0x424242, 0xe4e4e4, 0xacacac, 0x7fb8e6, 0x3a4a58,
            0xf0b46c, 0x9ccf9c, 0x272727, 0x858585,
        ]),
    ),
    (
        "Noir",
        scheme([
            0x000000, 0x0c0c0c, 0x1b1b1b, 0x363636, 0xf2f2f2, 0xaaaaaa, 0x5cc8ff, 0x123f5a,
            0xffb454, 0x74dfb4, 0x141414, 0x7d7d7d,
        ]),
    ),
    (
        "Sapin",
        scheme([
            0x121712, 0x1a211a, 0x252e25, 0x3a483a, 0xe2eadf, 0xa3b39f, 0x9bd67a, 0x35522b,
            0xf4b76a, 0x7fd3c4, 0x1f2a1e, 0x7b8b78,
        ]),
    ),
    (
        "Papier",
        scheme([
            0xffffff, 0xf4f4f4, 0xe6e6e6, 0xc6c6c6, 0x1f1f1f, 0x595959, 0x0b5cad, 0xc5defa,
            0xa34700, 0x12693f, 0xf0f5fb, 0x767676,
        ]),
    ),
    (
        "Brume",
        scheme([
            0xf3f5f8, 0xe8ecf1, 0xd9dfe7, 0xb7c1ce, 0x1d2631, 0x4d5a6a, 0x1257a0, 0xb9d3f0,
            0x9a4200, 0x0c6358, 0xe4ebf4, 0x6b7888,
        ]),
    ),
    (
        "Sable",
        scheme([
            0xfbf6ea, 0xf2ebda, 0xe5dcc6, 0xc9bc9f, 0x33291b, 0x655740, 0x8a4b00, 0xf0d6a0,
            0xa8321a, 0x2f6530, 0xf3ead2, 0x80725a,
        ]),
    ),
    (
        "Sauge",
        scheme([
            0xf5f8f3, 0xe9efe5, 0xdae3d5, 0xb8c6b1, 0x1f2a1d, 0x4f5f4a, 0x25682f, 0xc4e2bd,
            0x9b4500, 0x14606b, 0xe7f0e3, 0x6d7c68,
        ]),
    ),
];
#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Color32,
    pub panel: Color32,
    pub surface: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub warning: Color32,
    pub value: Color32,
    pub row: Color32,
    pub zero: Color32,
}
impl Colors {
    pub fn light(&self) -> bool {
        self.background.intensity() > self.text.intensity()
    }
    /// Background of search results, under text in the warning colour.
    pub fn mark(&self) -> Color32 {
        if self.light() {
            Color32::from_rgb(255, 224, 150)
        } else {
            Color32::from_rgb(82, 64, 33)
        }
    }
    /// Outline of checkboxes and rail of sliders: the border colour, moved
    /// towards the text until it stands out from every surface.
    pub fn control(&self) -> Color32 {
        (0..=20)
            .map(|i| self.border.lerp_to_gamma(self.text, i as f32 / 20.))
            .find(|c| {
                [self.background, self.panel, self.surface]
                    .iter()
                    .all(|fill| contrast(*c, *fill) >= 3.)
            })
            .unwrap_or(self.text)
    }
    /// Text over the selection colour.
    pub fn selected(&self) -> Color32 {
        if self.selection.intensity() < 0.5 {
            Color32::WHITE
        } else if self.text.intensity() < 0.4 {
            self.text
        } else {
            Color32::BLACK
        }
    }
    /// A faint layer that separates a region from its background.
    pub fn veil(&self, alpha: u8) -> Color32 {
        if self.light() {
            Color32::from_black_alpha(alpha)
        } else {
            Color32::from_white_alpha(alpha)
        }
    }
    /// Fixed hues were chosen for dark backgrounds. On a light one, keep the
    /// hue but make pale colours darker and more saturated.
    pub fn readable(&self, color: Color32) -> Color32 {
        if !self.light() || color.intensity() < 0.4 {
            return color;
        }
        let [r, g, b, _] = color.to_array();
        let gray = f32::from(r.min(g).min(b)) * 0.6;
        let [r, g, b] = [r, g, b].map(|v| ((f32::from(v) - gray) * 0.72).round() as u8);
        Color32::from_rgb(r, g, b)
    }
}
fn contrast(a: Color32, b: Color32) -> f32 {
    let [a, b] = [a, b].map(|c| {
        let c = Rgba::from(c);
        0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b()
    });
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
impl From<Swatches> for Colors {
    fn from(swatches: Swatches) -> Self {
        let [
            background,
            panel,
            surface,
            border,
            text,
            muted,
            accent,
            selection,
            warning,
            value,
            row,
            zero,
        ] = swatches.map(|[r, g, b]| Color32::from_rgb(r, g, b));
        Self {
            background,
            panel,
            surface,
            border,
            text,
            muted,
            accent,
            selection,
            warning,
            value,
            row,
            zero,
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
struct ThemeFile {
    palette: Swatches,
    corners: u8,
    compact: bool,
    sizes: [u8; 4],
}
impl Default for ThemeFile {
    fn default() -> Self {
        Self {
            palette: THEMES[0].1,
            corners: 4,
            compact: false,
            sizes: [14, 14, 15, 16],
        }
    }
}
const LIMITS: [(u8, u8); 4] = [(11, 19), (10, 22), (10, 28), (10, 28)];
impl ThemeFile {
    fn validate(&self) -> io::Result<()> {
        if self.corners > 12 {
            return Err(io::Error::other("Arrondi hors limites"));
        }
        for (size, (min, max)) in self.sizes.into_iter().zip(LIMITS) {
            if !(min..=max).contains(&size) {
                return Err(io::Error::other("Taille de police invalide"));
            }
        }
        Ok(())
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Settings {
    theme: ThemeFile,
    editor: crate::editing::Settings,
    fonts: [Option<PathBuf>; 4],
    zoom: u16,
    zoom_bar: bool,
    fullscreen: bool,
    decorations: bool,
    on_top: bool,
    antialias: bool,
    pixel_grid: bool,
    max_fps: u16,
    desktop_menu: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeFile::default(),
            editor: Default::default(),
            fonts: Default::default(),
            zoom: 100,
            zoom_bar: true,
            fullscreen: false,
            decorations: true,
            on_top: false,
            antialias: true,
            pixel_grid: true,
            max_fps: 0,
            desktop_menu: false,
        }
    }
}

#[derive(Clone, Copy)]
struct Metrics {
    colors: Colors,
    sizes: [f32; 4],
    spacing: [u8; 2],
    custom: [bool; 2],
    advance: [f32; 2],
    pub(super) corners: u8,
    pub(super) compact: bool,
}
impl Default for Metrics {
    fn default() -> Self {
        Self {
            colors: THEMES[0].1.into(),
            sizes: [14., 14., 15., 16.],
            spacing: crate::editing::Settings::default().spacing,
            custom: [false; 2],
            advance: [1.; 2],
            corners: 4,
            compact: false,
        }
    }
}
// The native UI renders on one thread. Workers handle only the document data.
thread_local! {static CURRENT:Cell<Metrics>=Cell::new(Metrics::default());}
pub(super) fn install_defaults() {
    CURRENT.set(Metrics::default());
}
pub(super) fn geometry() -> (u8, bool) {
    let m = CURRENT.get();
    (m.corners, m.compact)
}
/// Give a worker the theme of the window that started it.
#[derive(Clone, Copy)]
pub(crate) struct Look(Metrics);
impl Look {
    pub fn current() -> Self {
        Self(CURRENT.get())
    }
    pub fn install(self) {
        CURRENT.set(self.0);
    }
}
/// For colours defined outside the theme and drawn as text or thin lines.
pub fn readable(r: u8, g: u8, b: u8) -> Color32 {
    colors().readable(Color32::from_rgb(r, g, b))
}
pub fn colors() -> Colors {
    CURRENT.get().colors
}
pub fn ui_size() -> f32 {
    CURRENT.get().sizes[0]
}
pub fn value_size() -> f32 {
    CURRENT.get().sizes[1]
}
pub fn grid_spacing() -> f32 {
    f32::from(CURRENT.get().spacing[0])
}
pub fn text_spacing() -> f32 {
    f32::from(CURRENT.get().spacing[1])
}
pub fn grid_scale() -> f32 {
    CURRENT.get().sizes[2] / 15.
}
pub fn text_scale() -> f32 {
    CURRENT.get().sizes[3] / 16.
}
pub fn grid_width() -> f32 {
    grid_scale() * CURRENT.get().advance[0]
}
pub fn text_width() -> f32 {
    text_scale() * CURRENT.get().advance[1]
}
const NAMES: [&str; 4] = ["Interface", "Valeurs", "Grille", "Texte"];
fn family(zone: usize) -> FontFamily {
    static FAMILIES: std::sync::LazyLock<[FontFamily; 2]> = std::sync::LazyLock::new(|| {
        [
            FontFamily::Name(NAMES[2].into()),
            FontFamily::Name(NAMES[3].into()),
        ]
    });
    FAMILIES[zone - 2].clone()
}
fn font(zone: usize, size: f32) -> FontId {
    let family = if CURRENT.get().custom[zone - 2] {
        family(zone)
    } else {
        FontFamily::Monospace
    };
    FontId::new(size, family)
}
pub fn grid_font(base: f32) -> FontId {
    font(2, base * grid_scale())
}
pub fn text_font(base: f32) -> FontId {
    font(3, base * text_scale())
}

const SCALE_RAIL: f32 = 90.;
const MAX_FONT: u64 = 32 << 20;
fn read_font(path: &Path, mono: bool) -> io::Result<(FontData, f32)> {
    let mut bytes = Vec::new();
    if !path.is_file() {
        return Err(io::Error::other("Fichier de police requis"));
    }
    fs::File::open(path)?
        .take(MAX_FONT + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FONT {
        return Err(io::Error::other("Police de plus de 32 Mio"));
    }
    let face = ttf_parser::Face::parse(&bytes, 0)
        .map_err(|_| io::Error::other("Police TTF ou OTF illisible"))?;
    let advance = |c| {
        face.glyph_index(c)
            .and_then(|id| face.glyph_hor_advance(id))
    };
    let zero = advance('0')
        .filter(|&v| v > 0)
        .ok_or_else(|| io::Error::other("Aucun chiffre dans la police"))?;
    if mono && !(' '..='~').all(|c| advance(c) == Some(zero)) {
        return Err(io::Error::other(
            "Choisissez une police à chasse fixe avec les caractères ASCII",
        ));
    }
    let factor = zero as f32 / face.units_per_em() as f32 / 0.60;
    Ok((FontData::from_owned(bytes), factor.clamp(0.8, 2.0)))
}

impl Settings {
    pub(crate) fn zoom_factor(&self) -> f32 {
        f32::from(self.zoom.clamp(75, 200)) / 100.
    }
    pub(crate) fn validate(&self) -> io::Result<()> {
        self.prepare().map(|_| ())
    }
    fn prepare(&self) -> io::Result<(Metrics, FontDefinitions)> {
        self.theme.validate()?;
        self.editor.validate()?;
        if self.max_fps != 0 && !(30..=240).contains(&self.max_fps) {
            return Err(io::Error::other("Fréquence hors limites"));
        }
        if !(75..=200).contains(&self.zoom) {
            return Err(io::Error::other("Zoom hors limites"));
        }
        let mut metrics = Metrics {
            colors: self.theme.palette.into(),
            corners: self.theme.corners,
            compact: self.theme.compact,
            sizes: self.theme.sizes.map(f32::from),
            spacing: self.editor.spacing,
            ..Default::default()
        };
        let mut fonts = FontDefinitions::default();
        let mono = fonts.families[&FontFamily::Monospace].clone();
        for (i, path) in self.fonts.iter().enumerate() {
            let Some(path) = path else { continue };
            let (data, advance) = read_font(path, i != 0)
                .map_err(|e| io::Error::other(format!("{} — {e}", path.display())))?;
            let key = format!("local-{i}");
            fonts.font_data.insert(key.clone(), data.into());
            let family = match i {
                0 => FontFamily::Proportional,
                1 => FontFamily::Monospace,
                _ => {
                    metrics.custom[i - 2] = true;
                    metrics.advance[i - 2] = advance;
                    let family = family(i);
                    fonts.families.insert(family.clone(), mono.clone());
                    family
                }
            };
            fonts.families.get_mut(&family).unwrap().insert(0, key);
        }
        Ok((metrics, fonts))
    }
}
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub struct DocumentFont {
    pub path: Option<PathBuf>,
    pub grid: u8,
    pub text: u8,
}
impl Default for DocumentFont {
    fn default() -> Self {
        Self {
            path: None,
            grid: 15,
            text: 16,
        }
    }
}
impl DocumentFont {
    pub fn check(&self) -> io::Result<()> {
        if !(10..=28).contains(&self.grid) || !(10..=28).contains(&self.text) {
            return Err(io::Error::other("Taille de police hors limites"));
        }
        if let Some(path) = &self.path {
            read_font(path, true)?;
        }
        Ok(())
    }
}
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub struct DocumentLook {
    pub font: Option<DocumentFont>,
    pub palette: Option<Swatches>,
}
#[derive(Default)]
pub struct Appearance {
    last_frame: Option<Instant>,
    overlay: DocumentLook,
    profile_metrics: Option<Metrics>,
    current: Settings,
    metrics: Metrics,
    draft: Option<Settings>,
    page: usize,
    error: String,
    pending_zoom: Option<u16>,
}
impl Appearance {
    #[cfg(test)]
    pub(crate) fn set_editor(
        &mut self,
        ctx: &Context,
        editor: crate::editing::Settings,
    ) -> io::Result<()> {
        self.apply(
            ctx,
            Settings {
                editor,
                ..self.current.clone()
            },
            false,
        )
    }
    pub fn editor(&self) -> crate::editing::Settings {
        self.current.editor
    }
    #[cfg(target_os = "linux")]
    pub fn desktop_menu(&self) -> bool {
        self.current.desktop_menu
    }
    pub fn pace(&mut self, ctx: &Context) {
        let fps = self.current.max_fps;
        if ctx.current_pass_index() != 0 {
            return;
        }
        if fps == 0 {
            self.last_frame = None;
            return;
        }
        if let Some(last) = self.last_frame {
            let frame = Duration::from_secs_f64(1. / f64::from(fps));
            if let Some(remaining) = frame.checked_sub(last.elapsed()) {
                std::thread::sleep(remaining);
            }
        }
        self.last_frame = Some(Instant::now());
    }
    pub fn bind(&self) {
        CURRENT.set(self.profile_metrics.unwrap_or(self.metrics));
    }
    pub fn document(&mut self, ctx: &Context, look: &DocumentLook) -> io::Result<()> {
        if self.overlay == *look {
            return Ok(());
        }
        let mut next = self.current.clone();
        if let Some(f) = &look.font {
            next.theme.sizes[2] = f.grid;
            next.theme.sizes[3] = f.text;
            next.fonts[2] = f.path.clone();
            next.fonts[3] = f.path.clone();
        }
        let mut metrics = self.metrics;
        let old_font = self.overlay.font.as_ref().and_then(|f| f.path.as_ref());
        let next_font = look.font.as_ref().and_then(|f| f.path.as_ref());
        let mut error = None;
        if next.fonts != self.current.fonts
            || old_font.is_some()
            || self.overlay.font.is_some() && next_font.is_none()
        {
            match next.prepare() {
                Ok((m, fonts)) => {
                    metrics = m;
                    ctx.set_fonts(fonts);
                }
                Err(e) => {
                    if let Ok((_, fonts)) = self.current.prepare() {
                        ctx.set_fonts(fonts);
                    }
                    error = Some(e);
                }
            }
        } else if let Some(f) = &look.font {
            metrics.sizes[2] = f.grid.into();
            metrics.sizes[3] = f.text.into();
        }
        if let Some(colors) = look.palette {
            metrics.colors = colors.into();
        }
        self.overlay = look.clone();
        self.profile_metrics = Some(metrics);
        self.bind();
        super::style(ctx);
        ctx.request_repaint();
        if let Some(e) = error { Err(e) } else { Ok(()) }
    }
    pub fn load(&mut self, ctx: &Context) -> io::Result<()> {
        let mut settings: Settings = config::load(&config::path("appearance.json")?)?;
        let mut skipped = Vec::new();
        for (i, path) in settings.fonts.iter_mut().enumerate() {
            if path.as_ref().is_some_and(|p| read_font(p, i != 0).is_err()) {
                skipped.push(NAMES[i]);
                *path = None;
            }
        }
        self.apply(ctx, settings, false)?;
        if !skipped.is_empty() {
            return Err(io::Error::other(format!(
                "Police intégrée rétablie pour {}",
                skipped.join(", ")
            )));
        }
        Ok(())
    }
    fn apply(&mut self, ctx: &Context, settings: Settings, save: bool) -> io::Result<()> {
        let (metrics, fonts) = settings.prepare()?;
        if save {
            config::save(&config::path("appearance.json")?, &settings)?;
        }
        if settings.fonts != self.current.fonts || self.overlay.font.is_some() {
            ctx.set_fonts(fonts);
        }
        self.overlay = Default::default();
        self.profile_metrics = None;
        if settings.fullscreen != self.current.fullscreen {
            ctx.send_viewport_cmd(ViewportCommand::Fullscreen(settings.fullscreen));
        }
        if settings.decorations != self.current.decorations {
            ctx.send_viewport_cmd(ViewportCommand::Decorations(settings.decorations));
        }
        if settings.on_top != self.current.on_top {
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if settings.on_top {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            }));
        }
        ctx.tessellation_options_mut(|o| {
            o.feathering = settings.antialias;
            o.round_text_to_pixels = settings.pixel_grid;
            o.round_rects_to_pixels = settings.pixel_grid;
            o.round_line_segments_to_pixels = settings.pixel_grid;
        });
        self.current = settings;
        self.metrics = metrics;
        self.bind();
        super::style(ctx);
        ctx.set_zoom_factor(self.current.zoom_factor());
        ctx.request_repaint();
        Ok(())
    }
    /// Slider in the bottom right corner. The new scale is returned once the
    /// pointer is released: rescaling during a drag would move the handle away
    /// from the pointer.
    pub fn scale(&mut self, ui: &mut Ui) -> Option<u16> {
        let shown = (ui.ctx().zoom_factor() * 100.).round() as u16;
        let mut zoom = self.pending_zoom.unwrap_or(shown);
        ui.spacing_mut().slider_width = SCALE_RAIL;
        let response = ui
            .add(super::slider(
                Slider::new(&mut zoom, 75..=200)
                    .suffix(" %")
                    .clamping(SliderClamping::Edits)
                    .update_while_editing(false),
            ))
            .on_hover_text(crate::interface::tr("Échelle de l’interface"));
        if response.changed() {
            self.pending_zoom = Some(zoom);
        }
        if ui.input(|i| i.pointer.any_down()) {
            return None;
        }
        self.pending_zoom.take().filter(|z| *z != shown)
    }
    /// Width to reserve for the slider, or nothing when it is hidden.
    pub fn scale_width(&self) -> Option<f32> {
        self.current
            .zoom_bar
            .then(|| SCALE_RAIL + 24. + (super::ui_size() * 4.).max(40.))
    }
    pub fn set_zoom(&mut self, ctx: &Context, zoom: u16) -> io::Result<()> {
        let old = std::mem::replace(&mut self.current.zoom, zoom);
        if let Some(draft) = &mut self.draft
            && draft.zoom == old
        {
            draft.zoom = zoom;
        }
        ctx.set_zoom_factor(self.current.zoom_factor());
        config::save(&config::path("appearance.json")?, &self.current)
    }
    pub fn fullscreen(&mut self, ctx: &Context) -> io::Result<()> {
        self.current.fullscreen = !self.current.fullscreen;
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.current.fullscreen));
        config::save(&config::path("appearance.json")?, &self.current)
    }
    pub fn is_fullscreen(&self) -> bool {
        self.current.fullscreen
    }
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn edit(&mut self) {
        self.draft = Some(self.current.clone());
        self.error.clear();
    }
    pub fn discard(&mut self) {
        self.draft = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_slider_waits_for_release_and_leaves_other_scales_alone() {
        let ctx = Context::default();
        let mut look = Appearance::default();
        let mut frame = |events: Vec<Event>| {
            let mut chosen = None;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 100.))),
                events,
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                chosen = chosen.or(look.scale(ui));
            });
            output.textures_delta.clear();
            chosen
        };
        let button = |x, pressed| Event::PointerButton {
            pos: pos2(x, 12.),
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        assert_eq!(frame(vec![]), None);
        assert_eq!(frame(vec![Event::PointerMoved(pos2(30., 12.))]), None);
        assert_eq!(frame(vec![button(30., true)]), None);
        assert_eq!(frame(vec![Event::PointerMoved(pos2(300., 12.))]), None);
        assert_eq!(frame(vec![button(300., false)]), Some(200));
        // A scale set by the command line or egui itself is only displayed.
        ctx.set_zoom_factor(2.5);
        for _ in 0..3 {
            assert_eq!(frame(vec![]), None);
        }
    }
    #[test]
    fn every_theme_keeps_text_readable() {
        let light = THEMES.iter().filter(|t| Colors::from(t.1).light()).count();
        assert_eq!((light, THEMES.len() - light), (4, 7));
        for (name, palette) in THEMES {
            let c = Colors::from(palette);
            for (text, fill, min) in [
                (c.text, c.surface, 7.),
                (c.text, c.background, 7.),
                (c.selected(), c.selection, 7.),
                (c.muted, c.surface, 4.5),
                (c.accent, c.panel, 4.5),
                (c.accent, c.selection, 4.),
                (c.warning, c.background, 4.5),
                (c.warning, c.mark(), 4.),
                (c.value, c.background, 4.5),
                (c.zero, c.row, 3.),
                (c.control(), c.background, 3.),
                (c.control(), c.panel, 3.),
                (c.control(), c.surface, 3.),
                (c.accent, c.background, 4.5),
            ] {
                let ratio = contrast(text, fill);
                assert!(ratio >= min, "{name} · {text:?} / {fill:?} · {ratio}");
            }
            for [r, g, b] in [
                [189, 216, 139],
                [249, 202, 157],
                [255, 111, 118],
                [248, 191, 99],
            ] {
                let tint = c.readable(Color32::from_rgb(r, g, b));
                assert!(contrast(tint, c.panel) >= 4.5, "{name} · {tint:?}");
            }
        }
    }
    #[test]
    fn themes_round_trip_without_local_paths_or_window_state() {
        let mut settings = Settings::default();
        settings.theme.palette = THEMES[1].1;
        settings.theme.sizes = [12, 13, 22, 18];
        settings.fonts[2] = Some(PathBuf::from("chemin-local.ttf"));
        settings.fullscreen = true;
        let json = serde_json::to_string(&settings.theme).unwrap();
        assert!(!json.contains("chemin-local") && !json.contains("fullscreen"));
        let restored: ThemeFile = serde_json::from_str(&json).unwrap();
        assert!(restored == settings.theme);
        assert!(restored.validate().is_ok());
    }
    #[test]
    fn applying_a_theme_changes_metrics_and_rejects_bad_sizes_before_installation() {
        let ctx = Context::default();
        let mut a = Appearance::default();
        let mut settings = Settings::default();
        settings.theme.palette = THEMES[2].1;
        settings.theme.sizes = [13, 12, 25, 24];
        a.apply(&ctx, settings.clone(), false).unwrap();
        assert_eq!(grid_font(15.).size, 25.);
        assert_eq!(text_font(16.).size, 24.);
        assert_eq!(colors().accent, Color32::from_rgb(192, 161, 255));
        settings.theme.sizes[0] = 255;
        assert!(a.apply(&ctx, settings, false).is_err());
        assert_eq!(ui_size(), 13.);
        install_defaults();
    }
    #[test]
    fn old_themes_rendering_and_rate_limits_are_consistent() {
        let ctx = Context::default();
        let mut a = Appearance::default();
        let mut settings: Settings =
            serde_json::from_str(r#"{"theme":{"sizes":[12,12,16,16]}}"#).unwrap();
        assert!(settings.pixel_grid && settings.antialias);
        assert_eq!(settings.max_fps, 0);
        settings.theme.corners = 0;
        settings.theme.compact = true;
        settings.max_fps = 60;
        settings.pixel_grid = false;
        settings.antialias = false;
        a.apply(&ctx, settings.clone(), false).unwrap();
        assert_eq!(geometry(), (0, true));
        assert!(ctx.tessellation_options(|o| !o.round_text_to_pixels
            && !o.round_rects_to_pixels
            && !o.round_line_segments_to_pixels
            && !o.feathering));
        settings.max_fps = 1;
        assert!(settings.prepare().is_err());
        settings.max_fps = 240;
        settings.theme.corners = 13;
        assert!(settings.prepare().is_err());
        install_defaults();
    }
    #[test]
    fn invalid_font_is_rejected_before_it_reaches_the_renderer() {
        let tmp = tempfile::NamedTempFile::new().unwrap();
        fs::write(tmp.path(), b"invalid").unwrap();
        assert!(read_font(tmp.path(), true).is_err());
    }
}
