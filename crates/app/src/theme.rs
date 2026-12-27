use eframe::egui::*;

mod appearance;
mod controls;
pub use appearance::{
    Appearance, colors, grid_font, grid_scale, grid_spacing, grid_width, readable, text_font,
    text_scale, text_spacing, text_width, ui_size, value_size,
};
pub(crate) use appearance::{
    DocumentFont, DocumentLook, Look, Settings as Preferences, THEMES, swatches,
};
pub use controls::slider;

pub fn setup(ctx: &Context) {
    appearance::install_defaults();
    controls::install(ctx);
    style(ctx);
}
fn style(ctx: &Context) {
    let light = colors().light();
    ctx.set_theme(if light { Theme::Light } else { Theme::Dark });
    ctx.global_style_mut(|s| {
        s.visuals = if light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        s.visuals.panel_fill = colors().panel;
        s.visuals.window_fill = colors().panel;
        s.visuals.window_stroke = Stroke::new(1., colors().border);
        s.visuals.faint_bg_color = colors().surface;
        s.visuals.widgets.active.weak_bg_fill = colors().selection;
        s.visuals.widgets.active.bg_fill = colors().selection;
        s.visuals.widgets.hovered.fg_stroke = Stroke::new(1., colors().text);
        let (radius, compact) = appearance::geometry();
        s.visuals.window_corner_radius = CornerRadius::same(radius.saturating_mul(2));
        let widgets = &mut s.visuals.widgets;
        for w in [
            &mut widgets.noninteractive,
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
            &mut widgets.open,
        ] {
            w.corner_radius = CornerRadius::same(radius);
        }
        s.spacing.interact_size.y = if compact {
            (ui_size() + 7.).max(20.)
        } else {
            (ui_size() + 11.).max(23.)
        };
        s.spacing.item_spacing = if compact { vec2(5., 2.) } else { vec2(8., 3.) };
        s.visuals.extreme_bg_color = colors().background;
        s.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1., colors().border);
        s.visuals.widgets.noninteractive.fg_stroke = Stroke::new(1., colors().text);
        s.visuals.widgets.inactive.fg_stroke = Stroke::new(1., colors().text);
        s.visuals.widgets.inactive.weak_bg_fill = colors().surface;
        s.visuals.widgets.inactive.bg_fill = colors().control();
        s.visuals.widgets.hovered.bg_fill = colors().control();
        s.visuals.widgets.hovered.weak_bg_fill = colors().border;
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1., colors().muted);
        s.visuals.selection.bg_fill = colors().selection;
        s.visuals.selection.stroke = Stroke::new(1., colors().accent);
        s.visuals.hyperlink_color = colors().accent;
        s.spacing.button_padding = if compact { vec2(6., 2.) } else { vec2(8., 4.) };

        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(ui_size()));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(ui_size()));
        s.text_styles
            .insert(TextStyle::Monospace, FontId::monospace(value_size()));
    });
}
pub fn strip(color: Color32) -> Frame {
    Frame::new()
        .fill(color)
        .inner_margin(Margin::symmetric(10, 4))
}
pub fn small(text: impl Into<String>) -> RichText {
    RichText::new(text)
        .size((ui_size() - 2.).max(10.))
        .color(colors().muted)
}
pub fn mono(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).monospace().color(color)
}
pub fn logo(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
    let p = ui.painter();
    let c = r.center();
    let points = (0..6)
        .map(|i| c + Vec2::angled((i as f32 - 1.5) * std::f32::consts::TAU / 6.) * 11.)
        .collect();
    p.add(Shape::convex_polygon(points, colors().accent, Stroke::NONE));
    for x in [-3., 3.] {
        p.line_segment(
            [c + vec2(x, -4.5), c + vec2(x, 4.5)],
            (2., colors().background),
        );
    }
    p.line_segment(
        [c + vec2(-3., 0.), c + vec2(3., 0.)],
        (2., colors().background),
    );
}
