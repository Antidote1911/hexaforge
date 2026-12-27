use super::*;
use hexaforge_editor::text::Encoding;

/// A composition belongs to the exact view and insertion point that requested it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    viewport: ViewportId,
    view: u64,
    revision: u64,
    pos: u64,
    anchor: Option<u64>,
    insert: bool,
    encoding: Option<Encoding>,
}

impl Target {
    fn new(ctx: &Context, view: u64, tab: &Tab) -> Self {
        Self {
            viewport: ctx.viewport_id(),
            view,
            revision: tab.doc.revision(),
            pos: tab.cursor.pos,
            anchor: tab.cursor.anchor,
            insert: tab.cursor.insert,
            encoding: tab.text.visible.then_some(tab.text.encoding),
        }
    }
}

#[derive(Default)]
pub(crate) struct Composition {
    target: Option<Target>,
    preedit: String,
}

impl Composition {
    pub fn clear(&mut self, ctx: &Context) {
        if self.target.is_some_and(|t| t.viewport == ctx.viewport_id()) {
            if !self.preedit.is_empty() {
                ctx.memory_mut(|m| m.interrupt_ime());
            }
            *self = Self::default();
        }
    }

    pub fn composing(&self, ctx: &Context) -> bool {
        !self.preedit.is_empty() && self.target.is_some_and(|t| t.viewport == ctx.viewport_id())
    }

    pub fn event(
        &mut self,
        ctx: &Context,
        view: Option<u64>,
        tab: &Tab,
        event: ImeEvent,
    ) -> Option<String> {
        if self.target != Some(Target::new(ctx, view?, tab)) || !Self::editable(tab) {
            self.clear(ctx);
            return None;
        }
        match event {
            ImeEvent::Preedit { text, .. } => self.preedit = text,
            ImeEvent::Commit(text) => {
                self.preedit.clear();
                return (!text.is_empty()).then_some(text);
            }
            _ => self.preedit.clear(),
        }
        None
    }

    fn editable(tab: &Tab) -> bool {
        (tab.text.visible || tab.cursor.ascii)
            && tab.save.is_none()
            && tab.doc.capabilities().editable()
    }

    pub fn show(&mut self, ui: &Ui, settings: Settings, key: u64, tab: &Tab, surface: &Surface) {
        let ctx = ui.ctx();
        let Some(cell) = surface.primary.filter(|_| {
            cfg!(target_os = "linux")
                && settings.ime
                && surface.focused
                && !ctx.egui_wants_keyboard_input()
                && Self::editable(tab)
        }) else {
            self.clear(ctx);
            return;
        };
        let target = Target::new(ctx, key, tab);
        let interrupt = self.target != Some(target) && !self.preedit.is_empty();
        if interrupt {
            self.preedit.clear();
        }
        self.target = Some(target);
        let rect = ui.clip_rect();
        let to_global = ctx
            .layer_transform_to_global(ui.layer_id())
            .unwrap_or_default();
        let cursor = Rect::from_min_size(cell.min, vec2(1., cell.height()));
        ctx.output_mut(|out| {
            out.ime = Some(output::IMEOutput {
                purpose: IMEPurpose::Normal,
                rect: to_global * rect,
                cursor_rect: to_global * cursor,
                should_interrupt_composition: interrupt,
            })
        });
        if !self.preedit.is_empty() {
            let p = ui.painter();
            let text = self.preedit.chars().take(128).collect();
            let galley = p.layout_no_wrap(text, text_font(16.), colors().text);
            let area = Rect::from_min_size(cell.min, galley.size() + vec2(8., 4.));
            let area = area.translate(vec2(
                (rect.right() - area.right())
                    .min(0.)
                    .max(rect.left() - area.left()),
                0.,
            ));
            p.rect_filled(area, 2., colors().panel);
            p.hline(area.x_range(), area.bottom() - 1., (2., colors().accent));
            p.galley(area.min + vec2(4., 2.), galley, colors().text);
        }
    }
}
