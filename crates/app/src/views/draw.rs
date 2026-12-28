use super::*;
use crate::interface::say;
use crate::interface::tr;
use crate::{Action, icons::Icon, shortcuts::Keys, theme::*, toolbar};
use eframe::egui::*;

impl Views {
    fn actions(&self, ui: &mut Ui, keys: &Keys, result: &mut Option<Action>) {
        for (_, title, _, a) in toolbar::commands() {
            let Action::View(cmd) = a else {
                continue;
            };
            let enabled = match cmd {
                Synchronize => self.selected.len() > 1,
                Merge => self.selected.len() > 1 || !self.selected.contains_key(&0),
                Previous | Next | Move => self.items.len() > 1,
                _ => true,
            };
            let b = Button::new((Icon::Command(a).atom(), tr(title)))
                .shortcut_text(keys.label(a))
                .selected(cmd == Synchronize && self.synced);
            if ui.add_enabled(enabled, b).clicked() {
                *result = Some(a);
                ui.close();
            }
        }
    }
    pub fn menu(
        &self,
        ui: &mut Ui,
        tabs: &[Tab],
        index: usize,
        keys: &Keys,
        result: &mut Option<Action>,
    ) {
        self.actions(ui, keys, result);
        ui.separator();
        let current = self.owner(tabs[index].id).map(|e| e.key);
        ScrollArea::vertical().max_height(280.).show(ui, |ui| {
            for &group in self.selected.keys() {
                ui.label(small(self.group_name(group)));
                for v in self.items.iter().filter(|v| v.group == group) {
                    if let Some(t) = tabs.iter().find(|t| t.id == v.doc) {
                        let name = self.tab_name(t, v, false);
                        let mut row = ui.selectable_label(Some(v.key) == current, name);
                        if let Some(path) = t.source_path() {
                            row = row.on_hover_text(path.display().to_string());
                        }
                        if row.clicked() {
                            *result = Some(Action::View(Choose(v.key)));
                            ui.close();
                        }
                    }
                }
            }
        });
    }
    fn tab_name(&self, t: &Tab, item: &Item, short: bool) -> String {
        let mut name = t.title();
        if short && name.chars().count() > 32 {
            name = format!("{}…", name.chars().take(31).collect::<String>());
        }
        if self.has_multiple(item.doc) {
            let n = self
                .items
                .iter()
                .filter(|v| v.doc == item.doc && v.key <= item.key)
                .count();
            name = format!("{name}  ·  {n}");
        }
        if t.doc.dirty() {
            name.insert_str(0, "*  ");
        }
        name
    }
    pub(super) fn group_name(&self, group: u64) -> String {
        match group {
            0 => tr("Principal").into(),
            1 => {
                if self.horizontal {
                    tr("Bas").into()
                } else {
                    tr("Droite").into()
                }
            }
            _ => say!("Flottant {}" => "Floating {}", group - 1),
        }
    }
    fn frame_start(&mut self) {
        self.target = None;
    }
}
impl App {
    pub fn main_tabs(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        self.views.frame_start();
        if self.views.selected.contains_key(&1) || !self.views.tabs_visible(0) {
            return;
        }
        Panel::top("tabs")
            .frame(Frame::new().fill(colors().background))
            .show(ui, |ui| self.group_bar(ui, 0, action));
    }
    fn group_bar(&mut self, ui: &mut Ui, group: u64, action: &mut Option<Action>) {
        let keys = &self.keys;
        let active_id = self.tabs[self.active].id;
        let views = &mut self.views;
        let current = views.owner(active_id).map(|v| v.key);
        let mut choose = None;
        let mut dest = None;
        let mut drag = None;
        let bar=ScrollArea::horizontal().id_salt(("tabs",group)).auto_shrink([false,true]).show(ui,|ui|{
            ui.horizontal(|ui|{
                ui.spacing_mut().item_spacing.x=3.;
                for item in views.items.iter().filter(|v|v.group==group){
                    let Some(t)=self.tabs.iter().find(|t|t.id==item.doc)else{continue;};
                    let key=item.key;
                    let active=Some(key)==current;
                    let visible=views.selected.get(&group)==Some(&key);
                    let name = views.tab_name(t, item, true);
                    let response=ui.push_id(key,|ui|{
                        Frame::new().fill(if visible{colors().surface}else{colors().panel}).inner_margin(Margin::symmetric(8,4)).show(ui,|ui|{
                            let title=ui.add(Button::new(RichText::new(name).color(if visible{colors().text}else{colors().muted})).frame(false).sense(Sense::click_and_drag()));
                            if title.clicked(){choose=Some(key);}
                            if title.drag_started(){drag=Some(key);}
                            let close=title.middle_clicked();
                            title.context_menu(|ui|{
                                let mut selected=None;
                                self.toolbar.menu_at(toolbar::Place::Tabs,ui,keys,t,&mut selected);
                                ui.separator();
                                ui.menu_button(tr("Vues et groupes"),|ui|views.actions(ui,keys,&mut selected));
                                if t.doc.dirty()&&t.source_path().is_some(){ui.label(small(tr("L’application externe lit la version sur disque.")));}
                                if let Some(a)=selected{choose=Some(key);*action=Some(a);}
                            });
                            if let Some(path)=t.source_path(){title.on_hover_text(path.display().to_string());}
                            ui.add_space(9.);
                            if ui.add(Button::new("×").frame(false)).on_hover_text(tr("Fermer la vue")).clicked()||close{
                                choose=Some(key);*action=Some(Action::Close);
                            }
                        }).response
                    }).inner;
                    let r=response.rect;
                    if visible{
                        ui.painter().hline(r.x_range(),r.top()+1.,(2.,if active{colors().accent}else{colors().muted}));
                    }
                    if views.dragging(ui) && ui.rect_contains_pointer(r){
                        dest=Some(key);
                        ui.painter().vline(r.left(),r.y_range(),(2.,colors().accent));
                    }
                }
                if Icon::Command(Action::New).button(ui,"",&keys.hint(Action::New),16.,true,false).clicked(){
                    views.new_group=Some(group);*action=Some(Action::New);
                }
                if let Some(key)=views.selected.get(&group)
                    && let Some(view)=views.items.iter().find(|item|item.key==*key)
                    && let Some(tab)=self.tabs.iter().find(|t|t.id==view.doc) {
                    self.models.file_menu(ui, tab, &self.tabs, &self.files, &self.library);
                }
            });
        });
        crate::learning::mark_also(ui.ctx(), crate::learning::Spot::Tabs, bar.inner_rect);
        if let Some(key) = drag {
            views.drag = Some((key, ui.ctx().viewport_id()));
        }
        if views.dragging(ui) && ui.rect_contains_pointer(bar.inner_rect) {
            views.target = Some((group, dest));
            ui.painter().hline(
                bar.inner_rect.x_range(),
                bar.inner_rect.bottom() - 1.,
                (2., colors().accent),
            );
        }
        if let Some(key) = choose {
            views.activate(key, &mut self.tabs, &mut self.active);
            ui.ctx().request_repaint();
        }
    }
    fn group_editor(&mut self, ui: &mut Ui, group: u64, action: &mut Option<Action>) {
        let Some(key) = self.views.selected.get(&group).copied() else {
            ui.centered_and_justified(|ui| {
                if ui.button(tr("Réunir les groupes")).clicked() {
                    *action = Some(Action::View(Merge));
                }
            });
            return;
        };
        let Some(item) = self.views.items.iter_mut().find(|v| v.key == key) else {
            return;
        };
        let Some(index) = self.tabs.iter().position(|t| t.id == item.doc) else {
            return;
        };
        let active = index == self.active && item.parked.is_none();
        let t = &mut self.tabs[index];
        let bounds = ui.available_rect_before_wrap();
        let mut focus = ui.rect_contains_pointer(bounds) && ui.input(|i| i.pointer.any_pressed());
        if let Some(parked) = &mut item.parked {
            parked.exchange(t);
        }
        item.check(t);
        let received = item.pending_top.take();
        if let Some(at) = received {
            t.scroll_view(at);
        }
        let mut layout = if index == self.active {
            self.layout
        } else {
            t.profile.layout.unwrap_or(self.views.base_layout)
        };
        layout.scrolling.middle &= !self.clipboard.middle_paste();
        let settings = self.appearance.editor();
        let mut editor_surface =
            crate::editing::Surface::new(ui, settings, &mut item.blink, t, active, layout.cursor);
        ui.push_id(("document-view", key), |ui| {
            let result = if t.text.visible {
                t.show_text(
                    ui,
                    &mut editor_surface,
                    &self.keys,
                    layout.scrolling,
                    &self.models,
                    action,
                )
            } else {
                crate::grid::show(ui, t, &layout, &mut self.prompt, &mut editor_surface)
            };
            if let Err(e) = result {
                self.message = e.to_string();
            }
            if !t.text.visible
                && t.doc.is_empty()
                && t.cursor.high.is_none()
                && t.cursor.digits.is_empty()
                && bounds.height() > 215.
            {
                let panel =
                    Rect::from_center_size(bounds.center(), vec2(bounds.width().min(350.), 120.));
                ui.scope_builder(UiBuilder::new().max_rect(panel), |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(tr("Document vide"))
                                .size(20.)
                                .color(colors().text),
                        );
                        ui.add_space(6.);
                        ui.label(
                            RichText::new(tr("Saisissez des octets ou déposez un fichier ici."))
                                .color(colors().muted),
                        );
                        ui.add_space(13.);
                        if ui
                            .add(
                                Button::new(tr("Ouvrir un fichier…"))
                                    .fill(colors().selection)
                                    .min_size(vec2(150., 32.)),
                            )
                            .clicked()
                        {
                            *action = Some(Action::Open);
                        }
                        ui.add_space(5.);
                        ui.label(small(self.keys.label(Action::Open)));
                    });
                });
            }
        });
        if active {
            self.composition.show(ui, settings, key, t, &editor_surface);
        }
        if let Some(step) = editor_surface.hex_step {
            if index == self.active {
                self.layout.hex_step = step;
            } else if let Some(layout) = &mut t.profile.layout {
                layout.hex_step = step;
            }
        }
        if let Some(response) = editor_surface.response {
            use crate::learning::{Show, Spot, mark, requested};
            // The tour shows this menu next to the selection, without a click.
            let shown = active && requested(ui.ctx()) == Some(Show::Context);
            let menu = if shown {
                Popup::menu(&response)
                    .id(Id::unique("tour-context-menu"))
                    .at_position(response.rect.left_top() + vec2(130., 70.))
                    .open(true)
            } else {
                Popup::context_menu(&response)
            };
            let menu = menu.show(|ui| {
                let mut selected = None;
                self.toolbar
                    .menu_at(toolbar::Place::Editor, ui, &self.keys, t, &mut selected);
                if selected.is_some() {
                    focus = true;
                    *action = selected;
                }
            });
            if shown && let Some(menu) = menu {
                mark(ui.ctx(), Spot::Window, menu.response.rect);
            }
        }
        let mut update = None;
        if self.views.synced {
            let top = t.view_top();
            let wheel =
                ui.rect_contains_pointer(bounds) && ui.input(|i| i.smooth_scroll_delta.y != 0.);
            if received.is_none() && item.last_top != Some(top) && (active || focus || wheel) {
                update = Some(top);
            }
            item.last_top = Some(top);
        }
        if let Some(parked) = &mut item.parked {
            parked.exchange(t);
        }
        if let Some(top) = update {
            self.views.broadcast(key, top);
            ui.ctx().request_repaint();
        }
        if focus && !active {
            self.views.activate(key, &mut self.tabs, &mut self.active);
            ui.ctx().request_repaint();
        }
        if self.views.dragging(ui) && ui.rect_contains_pointer(bounds) {
            self.views.target = Some((group, None));
            ui.painter().rect_stroke(
                bounds.shrink(2.),
                4.,
                (2., colors().accent),
                StrokeKind::Inside,
            );
        }
    }
    pub(super) fn pane(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        group: u64,
        action: &mut Option<Action>,
    ) {
        ui.scope_builder(
            UiBuilder::new()
                .id_salt(("pane", group))
                .max_rect(rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(rect));
                ui.set_min_size(rect.size());
                if self.views.tabs_visible(group) {
                    self.group_bar(ui, group, action);
                }
                self.group_editor(ui, group, action);
            },
        );
    }
    fn tiled(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        if !self.views.selected.contains_key(&1) {
            self.group_editor(ui, 0, action);
            return;
        }
        let rect = ui.available_rect_before_wrap();
        let horizontal = self.views.horizontal;
        let (origin, size, min) = if horizontal {
            (rect.top(), rect.height(), 112.)
        } else {
            (rect.left(), rect.width(), 210.)
        };
        let limit = (min / size.max(1.)).min(0.45);
        let mid = origin + self.views.split.clamp(limit, 1. - limit) * size;
        let mut a = rect;
        let mut b = rect;
        let mut line = rect;
        if horizontal {
            a.max.y = mid - 3.;
            b.min.y = mid + 3.;
            line.min.y = a.max.y;
            line.max.y = b.min.y;
        } else {
            a.max.x = mid - 3.;
            b.min.x = mid + 3.;
            line.min.x = a.max.x;
            line.max.x = b.min.x;
        }
        let splitter = ui
            .interact(
                line,
                ui.scope_id().with("view-resize"),
                Sense::click_and_drag(),
            )
            .on_hover_cursor(if horizontal {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::ResizeHorizontal
            });
        if splitter.double_clicked() {
            self.views.split = 0.5;
        } else if splitter.dragged()
            && let Some(p) = splitter.interact_pointer_pos()
        {
            self.views.split = (((if horizontal { p.y } else { p.x }) - origin) / size.max(1.))
                .clamp(limit, 1. - limit);
        }
        ui.painter().rect_filled(
            line,
            0.,
            if splitter.hovered() || splitter.dragged() {
                colors().accent
            } else {
                colors().border
            },
        );
        self.pane(ui, a, 0, action);
        self.pane(ui, b, 1, action);
    }
    pub fn editors(&mut self, ui: &mut Ui, action: &mut Option<Action>) {
        CentralPanel::default()
            .frame(Frame::new().fill(colors().background))
            .show(ui, |ui| self.tiled(ui, action));
        self.floating_editors(ui, action);
        self.finish_drag(ui.ctx());
    }
}
