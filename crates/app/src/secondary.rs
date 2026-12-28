//! A tool or dialog has one owner and one body, regardless of which desktop
//! window displays it. Only the initial rectangle crosses between coordinate systems.
use crate::interface::tr;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    position: Option<Pos2>,
    size: Vec2,
}

impl Placement {
    pub(crate) fn new(ctx: &Context, rect: Rect) -> Self {
        let size = rect.size().max(vec2(300., 112.));
        let position = ctx.input(|i| i.viewport().inner_rect.map(|r| r.min + rect.min.to_vec2()));
        Self { size, position }
    }

    pub(crate) fn apply(self, builder: ViewportBuilder) -> ViewportBuilder {
        let mut builder = builder.with_inner_size(self.size);
        if let Some(position) = self.position {
            builder = builder.with_position(position);
        }
        builder
    }
}

fn hold_id() -> Id {
    Id::unique("secondary-hold")
}

/// The guided tour draws new windows in the editor, where it can point at them.
pub(crate) fn hold(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(hold_id(), on));
}

pub(crate) fn held(ctx: &Context) -> bool {
    ctx.viewport_id() == ViewportId::ROOT && ctx.data(|d| d.get_temp(hold_id())).unwrap_or(false)
}

/// Leave room for the explanation. A separate identity preserves the usual place.
fn beside_tour<'a>(ctx: &Context, id: Id, window: Window<'a>) -> Window<'a> {
    let screen = ctx.content_rect();
    let window = window
        .id(id.with("tour"))
        .default_pos(screen.min + vec2(14., 96.))
        .constrain_to(screen.shrink(4.));
    let room = screen.width() - 470.;
    if room >= 480. {
        window.max_width(room)
    } else {
        window
    }
}

fn show_to_tour(ctx: &Context, rect: Rect) {
    crate::learning::mark(ctx, crate::learning::Spot::Window, rect);
}

/// Where a window opens on the desktop. None if the platform has no other windows.
pub(crate) fn initial_tool(ctx: &Context, size: Vec2) -> Option<Placement> {
    (!ctx.embed_viewports() && !held(ctx)).then(|| {
        Placement::new(
            ctx,
            Rect::from_center_size(ctx.content_rect().center(), size),
        )
    })
}

/// Every window belongs to the desktop. A new one is only drawn in the editor
/// to measure it, or when the platform cannot open other windows.
#[derive(Clone, Copy, Default)]
enum Surface {
    #[default]
    New,
    Desktop(Placement),
}

fn remember(ctx: &Context, key: Id, surface: Surface) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|data| data.insert_temp(key, (surface, frame)));
}

fn surface(ctx: &Context, key: Id) -> Surface {
    let frame = ctx.cumulative_frame_nr();
    if ctx.embed_viewports() {
        return Surface::New;
    }
    ctx.data(|d| {
        d.get_temp::<(Surface, u64)>(key)
            .filter(|(_, last)| frame.saturating_sub(*last) <= 1)
            .map_or(Surface::New, |(surface, _)| surface)
    })
}

fn current(ctx: &Context, key: Id) -> Surface {
    let state = surface(ctx, key);
    remember(ctx, key, state);
    state
}

fn detach(ctx: &Context, key: Id, rect: Rect) {
    remember(ctx, key, Surface::Desktop(Placement::new(ctx, rect)));
    ctx.request_repaint();
}

pub(crate) fn is_detached(ctx: &Context, id: Id) -> bool {
    matches!(surface(ctx, id.with("secondary")), Surface::Desktop(_))
}

pub(crate) fn set_detached(ctx: &Context, id: Id, rect: Option<Rect>) {
    let key = id.with("secondary");
    if let Some(rect) = rect {
        detach(ctx, key, rect);
    } else {
        remember(ctx, key, Surface::New);
        ctx.request_repaint();
    }
}

fn measured(ctx: &Context, key: Id, rect: Rect, layer: LayerId) {
    // A dialog can request keyboard focus during the sizing pass. egui
    // tracks focus per viewport, so move that request along with the body.
    if let Some(focus) = ctx.memory(|m| m.focused())
        && ctx
            .read_response(focus)
            .is_some_and(|r| r.layer_id == layer)
    {
        ctx.memory_mut(|m| m.surrender_focus(focus));
        ctx.data_mut(|d| d.insert_temp(key.with("initial-focus"), focus));
    }
    // Let each tool's existing layout choose its natural opening size. The
    // sizing pass is discarded before painting the independent viewport.
    // The compositor adds its title bar outside the requested client area.
    // Size only the initial window. Later resizes belong to the desktop.
    let mut placement = Placement::new(ctx, rect);
    // The margins of a desktop window are wider than those of a dialog. Without
    // this room, content that fits exactly would open with scroll bars.
    placement.size += Vec2::splat(8.);
    if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
        let available = (screen - vec2(24., 84.)).max(vec2(300., 112.));
        placement.size = placement.size.min(available);
    }
    remember(ctx, key, Surface::Desktop(placement));
    ctx.request_repaint();
    ctx.request_discard("Measure a secondary window before opening it on the desktop");
}

pub(crate) struct DialogResponse<R> {
    pub inner: R,
    close: bool,
}
impl<R> DialogResponse<R> {
    pub fn should_close(&self) -> bool {
        self.close
    }
}

impl Placement {
    fn show<R>(
        self,
        ctx: &Context,
        id: Id,
        title: &str,
        enabled: bool,
        modal: bool,
        mut body: impl FnMut(&mut Ui) -> R,
    ) -> DialogResponse<R> {
        let viewport = ViewportId::from_hash_of(("secondary", id));
        let parent = ctx.viewport_id();
        let builder = self.apply(
            ViewportBuilder::default()
                .with_title(format!("{} — HexaForge", tr(title)))
                .with_app_id("HexaForge")
                .with_decorations(true)
                .with_min_inner_size([270., 100.]),
        );
        if modal {
            // Keep the original modal layer. Clicking behind a detached dialog
            // should never discard the draft or confirm a pending operation.
            // The editor is only dimmed: the question itself appears once.
            let behind = Modal::new(id.with("parent"))
                .frame(Frame::NONE)
                .show(ctx, |_| {});
            if behind.backdrop_response.clicked() {
                ctx.send_viewport_cmd_to(viewport, ViewportCommand::Focus);
            }
        }
        let mut close = false;
        let inner = ctx.show_viewport_immediate(viewport, builder, |root, _| {
            let child = root.ctx().clone();
            if !enabled {
                root.disable();
            }
            let initial_focus = child.data_mut(|d| {
                let key = id.with("initial-focus");
                let focus = d.get_temp::<Id>(key);
                d.remove::<Id>(key);
                focus
            });
            if let Some(focus) = initial_focus {
                child.memory_mut(|m| m.request_focus(focus));
            }
            let popup = Popup::is_any_open(&child);
            let result = CentralPanel::default().show(root, |ui| {
                ScrollArea::both()
                    .auto_shrink(false)
                    .show(ui, |ui| {
                        let result = ui.scope_builder(
                            UiBuilder::new().scope_id(id.with("body")).closable(),
                            &mut body,
                        );
                        close |= result.response.should_close();
                        result.inner
                    })
                    .inner
            });
            close |= child.input(|i| i.viewport().close_requested())
                || result.response.should_close()
                || (modal
                    && !popup
                    && child.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)));
            if child.input(|i| !i.events.is_empty()) {
                child.request_repaint_of(parent);
            }
            result.inner
        });
        if close {
            remember(ctx, id, Surface::New);
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        DialogResponse { inner, close }
    }
}

/// Return the embedded geometry only. Desktop coordinates must never overwrite
/// the layout saved for a floating workspace panel.
pub(crate) fn tool(
    ctx: &Context,
    id: Id,
    title: &str,
    open: &mut bool,
    enabled: bool,
    configure: impl FnOnce(Window<'_>) -> Window<'_>,
    body: impl FnMut(&mut Ui),
) -> Option<Rect> {
    if !*open {
        return None;
    }
    let key = id.with("secondary");
    if let Surface::Desktop(state) = current(ctx, key) {
        if state
            .show(ctx, key, title, enabled, false, body)
            .should_close()
        {
            *open = false;
        }
        return None;
    }
    let held = held(ctx);
    let mut window = configure(Window::new(tr(title)).id(id).open(open).enabled(enabled));
    if held {
        window = beside_tour(ctx, id, window);
    }
    let response = window.show(ctx, |ui| {
        ui.scope_builder(UiBuilder::new().scope_id(key.with("body")), body);
    })?;
    response.inner?;
    let rect = response.response.rect;
    if held {
        show_to_tour(ctx, rect);
        return None;
    }
    if *open && !ctx.embed_viewports() {
        measured(ctx, key, rect, LayerId::new(Order::Middle, id));
        return None;
    }
    Some(rect)
}

pub(crate) fn modal<R>(
    ctx: &Context,
    id: Id,
    title: &str,
    mut body: impl FnMut(&mut Ui) -> R,
) -> DialogResponse<R> {
    let key = id.with(("secondary", title));
    if let Surface::Desktop(state) = current(ctx, key) {
        return state.show(ctx, key, title, true, true, body);
    }
    if held(ctx) {
        let window = beside_tour(
            ctx,
            id,
            Window::new(tr(title)).collapsible(false).auto_sized(),
        );
        if let Some(shown) = window.show(ctx, |ui| {
            ui.scope_builder(
                UiBuilder::new().scope_id(key.with("body")).closable(),
                &mut body,
            )
        }) && let Some(result) = shown.inner
        {
            show_to_tour(ctx, shown.response.rect);
            return DialogResponse {
                close: result.response.should_close(),
                inner: result.inner,
            };
        }
    }
    // egui measures a new area in 400 points, which cuts long dialogs short.
    let area = Modal::default_area(id).default_height(ctx.content_rect().height());
    let response = Modal::new(id).area(area).show(ctx, |ui| {
        ui.scope_builder(UiBuilder::new().scope_id(key.with("body")), &mut body)
            .inner
    });
    let close = response.should_close();
    if !close && !ctx.embed_viewports() {
        measured(ctx, key, response.response.rect, response.response.layer_id);
    }
    DialogResponse {
        inner: response.inner,
        close,
    }
}

#[cfg(test)]
mod tests;
