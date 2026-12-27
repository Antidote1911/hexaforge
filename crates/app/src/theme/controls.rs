//! Checkboxes and sliders drawn apart from buttons, whose fill is too close to
//! the panel to outline a small control.
use super::colors;
use eframe::egui::{
    theme::{DefaultStyle, StyleProvider},
    widget_style::{CheckboxStyle, StyleArgs, WidgetState},
    *,
};

struct Controls;

impl StyleProvider<CheckboxStyle> for Controls {
    fn style(&mut self, args: &StyleArgs<'_>) -> CheckboxStyle {
        let c = colors();
        let mut style: CheckboxStyle = DefaultStyle.style(args);
        let edge = match args.state {
            WidgetState::Hovered | WidgetState::Active => c.accent,
            _ => c.control(),
        };
        style.checkbox_frame.fill = c.background;
        style.checkbox_frame.stroke = Stroke::new(1., edge);
        style.check_stroke = Stroke::new(2., c.accent);
        style
    }
}

pub(super) fn install(ctx: &Context) {
    ctx.replace_widget_theme::<CheckboxStyle>(Controls);
}

/// A thin rail with a slim handle in the accent colour.
pub fn slider(slider: Slider<'_>) -> impl Widget + '_ {
    move |ui: &mut Ui| {
        // egui gives the rail and the handle the same fill, so the rail is
        // drawn here, under the handle.
        let rail = ui.painter().add(Shape::Noop);
        let width = ui.spacing().slider_width;
        let previous = ui.style().clone();
        let style = ui.style_mut();
        style.spacing.slider_rail_height = 0.;
        style.visuals.handle_shape = style::HandleShape::Rect { aspect_ratio: 0.3 };
        let widgets = &mut style.visuals.widgets;
        for w in [
            &mut widgets.inactive,
            &mut widgets.hovered,
            &mut widgets.active,
        ] {
            w.bg_fill = colors().accent;
            // Only the handle uses this width. The number keeps its colour.
            w.fg_stroke.width = 0.;
        }
        let response = ui.add(slider);
        ui.set_style(previous);
        let rect = Rect::from_center_size(
            pos2(response.rect.left() + width / 2., response.rect.center().y),
            vec2(width, 4.),
        );
        ui.painter()
            .set(rail, Shape::rect_filled(rect, 2., colors().control()));
        response
    }
}
