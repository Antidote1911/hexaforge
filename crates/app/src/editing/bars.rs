use super::*;

#[derive(Default)]
pub(crate) struct BarTimer {
    since: Option<f64>,
    hidden: bool,
}

impl BarTimer {
    pub fn hidden(&self) -> bool {
        self.hidden
    }

    pub fn visible(&mut self, settings: Settings, opened: bool, reset: bool) -> bool {
        if !opened || reset || !settings.auto_hide {
            *self = Self::default();
        }
        opened && !self.hidden
    }

    pub fn update(&mut self, bar: &Response, settings: Settings, busy: bool) -> bool {
        let ctx = &bar.ctx;
        if !settings.auto_hide
            || busy
            || !bar.enabled()
            || bar.contains_pointer()
            || ctx.egui_wants_keyboard_input()
            || Popup::is_any_open(ctx)
            || !ctx.input(|i| i.focused)
        {
            self.since = None;
            return false;
        }
        let now = ctx.time();
        let remaining = f64::from(settings.delay) - (now - *self.since.get_or_insert(now));
        if remaining > 0. {
            ctx.request_repaint_after(Duration::from_secs_f64(remaining));
        } else {
            self.hidden = true;
            ctx.request_repaint();
        }
        self.hidden
    }
}

impl Settings {
    pub fn bar(self, name: &'static str) -> Panel {
        let panel = if self.bottom {
            Panel::bottom(name)
        } else {
            Panel::top(name)
        };
        panel.frame(strip(colors().panel))
    }
}
