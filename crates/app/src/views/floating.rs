use super::*;
use crate::{Action, theme::colors};
use eframe::egui::*;

const SIZE: Vec2 = vec2(710., 455.);
const MIN: Vec2 = vec2(340., 180.);

impl Views {
    pub(super) fn native_group(&self, group: u64) -> bool {
        group > 1 && (self.settings.native || self.detached.contains_key(&group))
    }
    pub(super) fn dragging(&self, ui: &Ui) -> bool {
        self.drag
            .is_some_and(|(_, id)| id == ui.ctx().viewport_id())
    }
    fn return_group(&mut self, group: u64) {
        for v in &mut self.items {
            if v.group == group {
                v.group = 0;
            }
        }
        self.repair();
    }
    fn window_title(&self, tabs: &[Tab], group: u64, key: u64) -> String {
        self.items
            .iter()
            .find(|e| e.key == key)
            .and_then(|v| tabs.iter().find(|t| t.id == v.doc))
            .map_or_else(|| self.group_name(group), |t| self.title(t, Some(group)))
    }
}
impl App {
    pub(super) fn finish_drag(&mut self, ctx: &Context) {
        let Some((key, id)) = self.views.drag else {
            return;
        };
        if ctx.viewport_id() != id {
            return;
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        if ctx.input(|i| i.pointer.any_released()) {
            let (group, before) = self.views.target.take().unwrap_or_else(|| {
                if id == ViewportId::ROOT {
                    (self.views.allocate(), None)
                } else {
                    (0, None)
                }
            });
            self.views.move_to(key, group, before);
            self.views.activate(key, &mut self.tabs, &mut self.active);
            self.views.drag = None;
            self.views.focus = Some(group);
            ctx.request_repaint_of(ViewportId::ROOT);
        } else if !ctx.input(|i| i.pointer.any_down()) {
            self.views.drag = None;
        }
    }

    pub(super) fn floating_editors(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        let ctx = ui.ctx().clone();
        let enabled = ui.is_enabled();
        let desktop = !ctx.embed_viewports();
        let focus = self.views.focus.take();
        if desktop
            && (self.views.settings.native || !self.views.detached.is_empty())
            && focus.is_some_and(|g| !self.views.native_group(g))
            && !ctx.input(|i| i.focused)
        {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        }
        let floats: Vec<_> = self
            .views
            .selected
            .range(2..)
            .map(|(&g, &k)| (g, k))
            .collect();
        for (group, key) in floats {
            let mut open = true;
            let title = self.views.window_title(&self.tabs, group, key);
            let pos = *self
                .views
                .initial
                .entry(group)
                .or_insert_with(|| self.views.settings.position(&ctx, group, SIZE));
            if desktop && self.views.native_group(group) {
                let origin = ctx.input(|i| {
                    i.viewport()
                        .inner_rect
                        .map_or(Vec2::ZERO, |rect| rect.min.to_vec2())
                });
                let taskbar = self.views.settings.taskbar;
                let id = ViewportId::from_hash_of(("document-window", group, taskbar));
                let builder = ViewportBuilder::default()
                    .with_title(title)
                    .with_inner_size(SIZE)
                    .with_min_inner_size(MIN)
                    .with_position(pos + origin)
                    .with_taskbar(taskbar)
                    .with_window_type(if taskbar {
                        X11WindowType::Normal
                    } else {
                        X11WindowType::Utility
                    });
                let placement = self.views.detached.get(&group).copied();
                let builder = if let Some(p) = placement {
                    p.apply(builder)
                } else {
                    builder
                };
                ctx.show_viewport_immediate(id, builder, |child, _| {
                    let sub = child.ctx().clone();
                    if !enabled {
                        child.disable();
                    }
                    if sub.input(|i| i.viewport().close_requested()) {
                        open = false;
                        return;
                    }
                    if focus == Some(group) {
                        sub.send_viewport_cmd(ViewportCommand::Focus);
                    }
                    if enabled
                        && sub.input(|i| {
                            i.focused
                                && (!i.raw.dropped_files.is_empty()
                                    || i.events.iter().any(|e| {
                                        matches!(
                                            e,
                                            Event::Key { pressed: true, .. }
                                                | Event::Text(_)
                                                | Event::Ime(_)
                                                | Event::Paste(_)
                                                | Event::WindowFocused(true)
                                        )
                                    }))
                        })
                    {
                        self.views.activate(key, &mut self.tabs, &mut self.active);
                        self.input(&sub);
                        self.tabs[self.active].invalidate();
                        sub.request_repaint_of(ViewportId::ROOT);
                    }
                    CentralPanel::default()
                        .frame(Frame::new().fill(colors().background))
                        .show(child, |child| {
                            if placement.is_some()
                                && child
                                    .small_button(crate::interface::tr("Rattacher"))
                                    .clicked()
                            {
                                self.views.detached.remove(&group);
                                sub.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                                sub.request_repaint_of(ViewportId::ROOT);
                            }
                            self.pane(child, child.available_rect_before_wrap(), group, action);
                        });
                    self.finish_drag(&sub);
                    if let Some(a) = self.views.forwarded.take() {
                        *action = Some(a);
                    }
                    if let Some(a) = action
                        && !matches!(
                            a,
                            Action::View(Next | Previous | Choose(_) | Synchronize | Duplicate)
                                | Action::Undo
                                | Action::Redo
                                | Action::All
                                | Action::Copy
                                | Action::Cut
                                | Action::Paste
                                | Action::TextView
                                | Action::Save
                                | Action::Navigate(_)
                                | Action::LineCommand(_)
                                | Action::CodeTool(_)
                        )
                    {
                        sub.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
                    }
                });
            } else {
                let window = Window::new(title)
                    .id(Id::unique(("views", group)))
                    .open(&mut open)
                    .enabled(enabled)
                    .collapsible(false)
                    .min_size(MIN)
                    .default_pos(pos)
                    .default_size(SIZE);
                let (_, request) = crate::secondary::embedded(&ctx, window, |ui| {
                    self.pane(ui, ui.available_rect_before_wrap(), group, action);
                });
                if let Some(rect) = request {
                    self.views
                        .detached
                        .insert(group, crate::secondary::Placement::new(&ctx, rect));
                    self.views.focus = Some(group);
                }
            }
            if !open {
                self.views.return_group(group);
                self.reconcile_views();
                self.views.drag = None;
                ctx.request_repaint();
            }
        }
    }
}
