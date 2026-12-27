//! A tool or dialog has one owner and one body, regardless of which desktop
//! window displays it. Only the initial rectangle crosses between coordinate systems.
use crate::interface::tr;
use eframe::egui::*;

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    position: Option<Pos2>,
    size: Vec2,
}

fn detach_button(ui: &mut Ui) -> bool {
    if ui.ctx().embed_viewports() {
        return false;
    }
    ui.small_button(tr("Détacher"))
        .on_hover_text(tr("Déplacer dans une fenêtre système indépendante"))
        .clicked()
}

impl Placement {
    pub(crate) fn new(ctx: &Context, rect: Rect) -> Self {
        let size = rect.size().max(vec2(300., 148.));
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

#[derive(Clone, Copy, Default)]
struct Defaults {
    tools: bool,
    dialogs: bool,
}

pub(crate) fn configure(ctx: &Context, tools: bool, dialogs: bool) {
    ctx.data_mut(|d| {
        d.insert_temp(
            Id::unique("secondary-defaults"),
            Defaults { tools, dialogs },
        )
    });
}

fn defaults(ctx: &Context) -> Defaults {
    if ctx.embed_viewports() {
        return Defaults::default();
    }
    ctx.data(|d| {
        d.get_temp(Id::unique("secondary-defaults"))
            .unwrap_or_default()
    })
}

pub(crate) fn initial_tool(ctx: &Context, size: Vec2) -> Option<Placement> {
    defaults(ctx).tools.then(|| {
        Placement::new(
            ctx,
            Rect::from_center_size(ctx.content_rect().center(), size),
        )
    })
}

// Keep a manual reattachment until this instance closes. The next opening
// uses the user's current preference, including after a tab or layout change.
#[derive(Clone, Copy, Default)]
enum Surface {
    #[default]
    New,
    Embedded,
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
        remember(ctx, key, Surface::Embedded);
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
    if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
        let available = (screen - vec2(24., 84.)).max(vec2(300., 148.));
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
                .with_min_inner_size([270., 130.]),
        );
        let mut attach = false;
        if modal {
            // Keep the original modal layer. Clicking behind a detached dialog
            // should never discard the draft or confirm a pending operation.
            Modal::new(id.with("parent")).show(ctx, |ui| {
                ui.heading(tr(title));
                ui.horizontal(|ui| {
                    if ui.button(tr("Afficher la fenêtre")).clicked() {
                        ctx.send_viewport_cmd_to(viewport, ViewportCommand::Focus);
                    }
                    attach = ui.button(tr("Rattacher")).clicked();
                });
            });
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
                attach |= ui.small_button(tr("Rattacher")).clicked();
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
        if attach || close {
            remember(ctx, id, Surface::Embedded);
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        DialogResponse { inner, close }
    }
}

// A title bar drag can leave the viewport even though egui constrains the
// embedded rectangle. Only a press in the frontmost title bar starts a drag.
fn title_drop(ctx: &Context, response: &Response, body_top: f32) -> Option<Rect> {
    let rect = response.rect;
    let key = response.id.with("title-grab");
    let (pressed, released, pos) = ctx.input(|i| {
        let p = &i.pointer;
        (p.primary_pressed(), p.primary_released(), p.interact_pos())
    });
    if pressed {
        ctx.data_mut(|d| d.remove::<Vec2>(key));
        if let Some(pos) = pos
            && pos.y > rect.top() + 4.
            && pos.y < body_top
            && pos.x > rect.left() + 32.
            && pos.x < rect.right() - 32.
            && ctx.layer_id_at(pos) == Some(response.layer_id)
        {
            ctx.data_mut(|d| d.insert_temp(key, pos - rect.min));
        }
    }
    if released {
        let offset = ctx.data_mut(|d| d.remove_temp::<Vec2>(key))?;
        let pos = pos?;
        if !ctx.content_rect().contains(pos) {
            return Some(Rect::from_min_size(pos - offset, rect.size()));
        }
    }
    None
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
    let surface = current(ctx, key);
    if let Surface::Desktop(state) = surface {
        if state
            .show(ctx, key, title, enabled, false, body)
            .should_close()
        {
            *open = false;
        }
        return None;
    }
    let window = configure(Window::new(title).id(id).open(open).enabled(enabled));
    let (rect, request) = embedded(ctx, window, |ui| {
        ui.scope_builder(UiBuilder::new().scope_id(key.with("body")), body);
    });
    if let Some(drop) = request {
        detach(ctx, key, drop);
    } else if let Some(rect) = rect
        && *open
        && matches!(surface, Surface::New)
        && defaults(ctx).tools
    {
        measured(ctx, key, rect, LayerId::new(Order::Middle, id));
        return None;
    } else {
        remember(ctx, key, Surface::Embedded);
    }
    rect
}

/// Editor groups, visualization and variables manage their own native views.
/// Share the button and title-bar handling with the other tools.
pub(crate) fn embedded(
    ctx: &Context,
    window: Window<'_>,
    body: impl FnOnce(&mut Ui),
) -> (Option<Rect>, Option<Rect>) {
    let mut clicked = false;
    let mut body_top = None;
    let Some(response) = window.show(ctx, |ui| {
        if ui.is_enabled() && !ctx.embed_viewports() {
            body_top = Some(ui.min_rect().top());
        }
        clicked = detach_button(ui);
        body(ui);
    }) else {
        return (None, None);
    };
    let rect = response.response.rect;
    let request = if clicked {
        Some(rect)
    } else {
        body_top.and_then(|top| title_drop(ctx, &response.response, top))
    };
    if request.is_some() {
        ctx.request_repaint();
    }
    (response.inner.map(|_| rect), request)
}

pub(crate) fn modal<R>(
    ctx: &Context,
    id: Id,
    title: &str,
    mut body: impl FnMut(&mut Ui) -> R,
) -> DialogResponse<R> {
    let key = id.with(("secondary", title));
    let surface = current(ctx, key);
    if let Surface::Desktop(state) = surface {
        return state.show(ctx, key, title, true, true, body);
    }
    let mut clicked = false;
    let response = Modal::new(id).show(ctx, |ui| {
        clicked = detach_button(ui);
        ui.scope_builder(UiBuilder::new().scope_id(key.with("body")), &mut body)
            .inner
    });
    let close = response.should_close();
    if clicked && !close {
        detach(ctx, key, response.response.rect);
    } else if !close && matches!(surface, Surface::New) && defaults(ctx).dialogs {
        measured(ctx, key, response.response.rect, response.response.layer_id);
    } else {
        remember(ctx, key, Surface::Embedded);
    }
    DialogResponse {
        inner: response.inner,
        close,
    }
}

#[cfg(test)]
mod tests;
