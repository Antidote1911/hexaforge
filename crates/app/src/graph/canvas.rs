use super::*;
use eframe::egui::Key as Keyboard;

const WIDTH: f32 = 184.;
const TITLE: f32 = 30.;
const ROW: f32 = 25.;

pub(super) fn color(ty: Type) -> Color32 {
    match ty {
        Type::Buffer => colors().value,
        Type::Integer => crate::theme::readable(248, 191, 99),
        Type::Decimal => crate::theme::readable(185, 151, 255),
    }
}

fn bounds(n: &Node) -> Rect {
    let spec = n.spec();
    let rows = spec.inputs.len().max(spec.outputs.len());
    let height = if n.kind == Kind::Note {
        119.
    } else {
        TITLE + rows as f32 * ROW + 31. + if n.kind.visual() { 155. } else { 0. }
    };
    Rect::from_min_size(n.at.into(), vec2(WIDTH, height))
}

fn socket(n: &Node, pin: Pin) -> Pos2 {
    let x = n.at[0] + if pin.output { WIDTH } else { 0. };
    pos2(x, n.at[1] + TITLE + (pin.port as f32 + 0.5) * ROW)
}

fn curve(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let offset = vec2(((b.x - a.x).abs() * 0.43).max(38.), 0.);
    (0..=28)
        .map(|i| {
            let t = i as f32 / 28.;
            let u = 1. - t;
            (a.to_vec2() * (u * u * u)
                + (a.to_vec2() + offset) * (3. * u * u * t)
                + (b.to_vec2() - offset) * (3. * u * t * t)
                + b.to_vec2() * (t * t * t))
                .to_pos2()
        })
        .collect()
}

fn distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let edge = b - a;
    let t = ((p - a).dot(edge) / edge.length_sq().max(0.0001)).clamp(0., 1.);
    p.distance(a + edge * t)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Port(Pin),
    Item(Item),
    Empty,
}

impl Sheet {
    fn ends(&self, w: Wire) -> (Pos2, Pos2) {
        (
            socket(&self.nodes[&w.from.key], w.from),
            socket(&self.nodes[&w.to.key], w.to),
        )
    }

    fn path_points(&self, wire: Wire) -> Vec<Pos2> {
        let (a, b) = self.ends(wire);
        if a.x <= b.x {
            return curve(a, b);
        }
        let from = bounds(&self.nodes[&wire.from.key]);
        let to = bounds(&self.nodes[&wire.to.key]);
        let y = if from.top() > to.bottom() + 20. {
            (from.top() + to.bottom()) / 2.
        } else if to.top() > from.bottom() + 20. {
            (to.top() + from.bottom()) / 2.
        } else {
            to.bottom().max(from.bottom()) + 18.
        };
        let bends = [
            a,
            pos2(a.x + 20., a.y),
            pos2(a.x + 20., y),
            pos2(b.x - 20., y),
            pos2(b.x - 20., b.y),
            b,
        ];
        let mut path = vec![a];
        for corner in bends.windows(3) {
            let v = corner[1];
            let u = v + (corner[0] - v).normalized() * 8.;
            let w = v + (corner[2] - v).normalized() * 8.;
            for step in 0..=6 {
                let t = step as f32 / 6.;
                path.push(u.lerp(v, t).lerp(v.lerp(w, t), t));
            }
        }
        path.push(b);
        path
    }

    fn hit(&self, p: Pos2, zoom: f32) -> Hit {
        for (&key, n) in self.nodes.iter().rev() {
            if !bounds(n).expand(11. / zoom).contains(p) {
                continue;
            }
            let spec = n.spec();
            for (output, ports) in [(false, &spec.inputs), (true, &spec.outputs)] {
                for port in 0..ports.len() {
                    let pin = Pin { key, port, output };
                    if p.distance(socket(n, pin)) < (10. / zoom).min(ROW * 0.48) {
                        return Hit::Port(pin);
                    }
                }
            }
            if bounds(n).contains(p) {
                return Hit::Item(Item::Node(key));
            }
        }
        let mut nearest = None;
        let mut best = 6. / zoom;
        for &wire in &self.wires {
            let (a, b) = self.ends(wire);
            if a.x <= b.x && (p.y < a.y.min(b.y) - best || p.y > a.y.max(b.y) + best) {
                continue;
            }
            for pair in self.path_points(wire).windows(2) {
                let d = distance(p, pair[0], pair[1]);
                if d < best {
                    best = d;
                    nearest = Some(Item::Wire(wire));
                }
            }
        }
        nearest.map_or(Hit::Empty, Hit::Item)
    }
}

pub(super) struct Camera {
    pub zoom: f32,
    pan: Vec2,
    size: Vec2,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            zoom: 1.,
            pan: Vec2::ZERO,
            size: vec2(910., 420.),
        }
    }
}

impl Camera {
    fn local(&self, p: Pos2) -> Pos2 {
        ((p.to_vec2() - self.pan) / self.zoom).to_pos2()
    }
    fn screen(&self, p: Pos2, area: Rect) -> Pos2 {
        area.min + self.pan + p.to_vec2() * self.zoom
    }
    pub fn zoom_at(&mut self, ratio: f32, at: Option<Pos2>) {
        let at = at.unwrap_or_else(|| (self.size / 2.).to_pos2());
        let anchor = self.local(at);
        self.zoom = (self.zoom * ratio).clamp(0.25, 2.);
        self.pan = at.to_vec2() - anchor.to_vec2() * self.zoom;
    }
    pub fn fit(&mut self, sheet: &Sheet) {
        let all = sheet
            .nodes
            .values()
            .map(bounds)
            .fold(Rect::NOTHING, Rect::union);
        if all.is_positive() {
            self.zoom = ((self.size - vec2(44., 44.)) / all.size())
                .min_elem()
                .clamp(0.25, 1.25);
            self.pan = self.size * 0.5 - all.center().to_vec2() * self.zoom;
        } else {
            self.zoom = 1.;
            self.pan = Vec2::ZERO;
        }
    }
    pub fn reveal(&mut self, node: &Node) {
        let view = Rect::from_min_size(Pos2::ZERO, self.size);
        let b = bounds(node);
        let rect = Rect::from_min_size(self.screen(b.min, view), b.size() * self.zoom);
        if !view.contains_rect(rect) {
            self.pan += view.center() - rect.center();
        }
    }
    pub fn place(&self, sheet: &Sheet, kind: Kind) -> [f32; 2] {
        let start = self.local(pos2(24., 24.));
        let cols = ((self.size.x - 30.) / self.zoom / (WIDTH + 32.))
            .floor()
            .max(1.) as usize;
        let h = bounds(&Node {
            kind,
            group: None,
            at: [0., 0.],
            text: String::new(),
        })
        .height()
        .max(140.);
        for i in 0..=MAX_NODES {
            let p = start
                + vec2(
                    (i % cols) as f32 * (WIDTH + 32.),
                    (i / cols) as f32 * (h + 24.),
                );
            let rect = Rect::from_min_size(p, vec2(WIDTH, h)).expand(6.);
            if sheet.nodes.values().all(|n| !bounds(n).intersects(rect)) {
                return p.into();
            }
        }
        start.into()
    }
}

pub(super) enum Drag {
    Node {
        key: NodeId,
        pointer: Pos2,
        original: [f32; 2],
    },
    Pan {
        pointer: Pos2,
        original: Vec2,
    },
    Wire(Pin),
}

impl Editor {
    fn click(&mut self, hit: Hit) {
        match hit {
            Hit::Port(p) => {
                if let Some(first) = self.pending.take() {
                    self.connect(first, p);
                } else {
                    self.select(None);
                    self.pending = Some(p);
                }
            }
            Hit::Item(item) => self.select(Some(item)),
            Hit::Empty => self.select(None),
        }
    }

    fn start_drag(&mut self, hit: Hit, at: Pos2) {
        self.pending = None;
        self.drag = Some(match hit {
            Hit::Item(Item::Node(key)) => {
                self.select(Some(Item::Node(key)));
                Drag::Node {
                    key,
                    pointer: at,
                    original: self.sheet.nodes[&key].at,
                }
            }
            Hit::Port(pin) => Drag::Wire(pin),
            _ => Drag::Pan {
                pointer: at,
                original: self.camera.pan,
            },
        });
    }

    fn drag_to(&mut self, p: Pos2) {
        match self.drag {
            Some(Drag::Pan { pointer, original }) => self.camera.pan = original + (p - pointer),
            Some(Drag::Node {
                key,
                pointer,
                original,
            }) => {
                let delta = (p - pointer) / self.camera.zoom;
                if let Some(n) = self.sheet.nodes.get_mut(&key) {
                    n.at = (Pos2::from(original) + delta).into();
                }
            }
            _ => (),
        }
    }

    fn finish_drag(&mut self, hit: Hit) {
        match self.drag.take() {
            Some(Drag::Wire(a)) => {
                if let Hit::Port(b) = hit {
                    self.connect(a, b);
                }
            }
            Some(Drag::Node { key, original, .. }) => {
                let mut old = self.sheet.clone();
                if let Some(n) = old.nodes.get_mut(&key) {
                    n.at = original;
                }
                self.commit(old);
            }
            _ => (),
        }
    }

    pub(super) fn cancel_drag(&mut self) {
        match self.drag.take() {
            Some(Drag::Node { key, original, .. }) => {
                if let Some(n) = self.sheet.nodes.get_mut(&key) {
                    n.at = original;
                }
            }
            Some(Drag::Pan { original, .. }) => self.camera.pan = original,
            _ => (),
        }
        self.pending = None;
    }

    pub(super) fn canvas(&mut self, ui: &mut Ui) {
        let size = vec2(
            ui.available_width().max(275.),
            (ui.available_height() - 84.).max(230.),
        );
        let (area, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        self.camera.size = size;
        let pointer = ui.input(|i| i.pointer.interact_pos());
        if let Some(p) = response.hover_pos()
            && self.drag.is_none()
        {
            let scroll = ui.input_mut(|i| {
                let dy = i.smooth_scroll_delta.y;
                i.smooth_scroll_delta.y = 0.;
                dy
            });
            if scroll != 0. {
                self.camera
                    .zoom_at((scroll * 0.003).exp(), Some((p - area.min).to_pos2()));
            }
        }
        if response.drag_started_by(PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            let hit = self.sheet.hit(
                self.camera.local((origin - area.min).to_pos2()),
                self.camera.zoom,
            );
            self.start_drag(hit, origin);
        }
        if self.drag.is_some()
            && let Some(p) = pointer
        {
            self.drag_to(p);
        }
        let hit = pointer
            .filter(|&p| area.contains(p) && (response.contains_pointer() || self.drag.is_some()))
            .map_or(Hit::Empty, |p| {
                self.sheet.hit(
                    self.camera.local((p - area.min).to_pos2()),
                    self.camera.zoom,
                )
            });
        if response.drag_stopped() {
            self.finish_drag(hit);
        } else if response.clicked() {
            if let Hit::Item(Item::Node(k)) = hit
                && ui.input(|i| i.modifiers.command)
            {
                self.mark(k)
            } else {
                self.click(hit);
            }

            if response.double_clicked()
                && let Hit::Item(Item::Node(k)) = hit
                && self.figure(k).is_some()
            {
                self.enlarged = Some(k);
            }
        }
        if ui.is_enabled() && !ui.ctx().egui_wants_keyboard_input() {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Keyboard::Escape)) {
                self.cancel_drag();
            }
            if response.hovered()
                && self.drag.is_none()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Keyboard::Delete))
            {
                self.delete();
            }
        }
        if response.hovered() {
            ui.ctx().set_cursor_icon(match hit {
                Hit::Port(_) | Hit::Item(Item::Wire(_)) => CursorIcon::PointingHand,
                Hit::Item(Item::Node(_)) => CursorIcon::Grab,
                Hit::Empty => CursorIcon::Default,
            });
        }
        if let Hit::Port(pin) = hit
            && let Some((name, ty)) = self.sheet.pin(pin)
        {
            response.on_hover_text(format!("{} · {}", tr(name), ty.name()));
        }
        let p = ui.painter_at(area);
        self.paint(&p, area, hit, pointer);
    }

    fn paint(&self, p: &Painter, r: Rect, hover: Hit, pointer: Option<Pos2>) {
        p.rect_filled(r, 5., colors().background);
        let step = 24. * self.camera.zoom.max(0.7);
        let mut x = r.left() + self.camera.pan.x.rem_euclid(step);
        while x < r.right() {
            let mut y = r.top() + self.camera.pan.y.rem_euclid(step);
            while y < r.bottom() {
                p.circle_filled(pos2(x, y), 1., colors().border);
                y += step;
            }
            x += step;
        }
        if self.sheet.nodes.is_empty() {
            p.text(
                r.center() - vec2(0., 16.),
                Align2::CENTER_CENTER,
                tr("Graphe vide"),
                FontId::proportional(21.),
                colors().text,
            );
            p.text(
                r.center() + vec2(0., 14.),
                Align2::CENTER_CENTER,
                tr("Ajoutez un nœud ou ouvrez l’exemple."),
                FontId::proportional(14.),
                colors().muted,
            );
        }
        let screen = |v| self.camera.screen(v, r);
        for &w in &self.sheet.wires {
            let line = self
                .sheet
                .path_points(w)
                .into_iter()
                .map(screen)
                .collect::<Vec<_>>();
            let selected = self.selection == Some(Item::Wire(w));
            let ty = self.sheet.pin(w.from).unwrap().1;
            let stroke = if selected {
                (4., colors().text)
            } else if hover == Hit::Item(Item::Wire(w)) {
                (3.5, color(ty))
            } else {
                (2., color(ty).gamma_multiply(0.85))
            };
            p.add(Shape::line(line, stroke));
        }
        let connecting = match self.drag {
            Some(Drag::Wire(pin)) => Some(pin),
            _ => self.pending,
        };
        if let (Some(pin), Some(c)) = (connecting, pointer)
            && let Some((_, ty)) = self.sheet.pin(pin)
        {
            let a = screen(socket(&self.sheet.nodes[&pin.key], pin));
            let path = if pin.output { curve(a, c) } else { curve(c, a) };
            p.add(Shape::line(path, (2., color(ty))));
        }
        for (&key, n) in &self.sheet.nodes {
            let z = self.camera.zoom;
            let node = Rect::from_min_size(screen(n.at.into()), bounds(n).size() * z);
            if !r.intersects(node.expand(12.)) {
                continue;
            }
            let spec = n.spec();
            let active = self.marked.contains(&key);
            let result = self.run.report.as_ref().and_then(|r| r.entries.get(&key));
            let border = if active {
                colors().accent
            } else if result.is_some_and(Result::is_err) {
                colors().warning
            } else if hover == Hit::Item(Item::Node(key)) {
                colors().muted
            } else {
                colors().border
            };
            let caption = Rect::from_min_size(node.min, vec2(node.width(), TITLE * z));
            let stripe = if n.kind == Kind::Note {
                colors().warning
            } else {
                color(
                    spec.outputs
                        .first()
                        .or_else(|| spec.inputs.first())
                        .unwrap()
                        .1,
                )
            };
            p.rect_filled(node, 5., colors().surface);
            p.rect_filled(caption, 4., stripe.gamma_multiply(0.16));
            p.rect_stroke(
                node,
                5.,
                (if active { 2. } else { 1. }, border),
                StrokeKind::Inside,
            );
            let body = p.with_clip_rect(node.intersect(r));
            body.text(
                caption.left_center() + vec2(9. * z, 0.),
                Align2::LEFT_CENTER,
                spec.title.chars().take(23).collect::<String>(),
                FontId::proportional(13. * z),
                colors().text,
            );
            body.text(
                caption.right_center() - vec2(8. * z, 0.),
                Align2::RIGHT_CENTER,
                format!("#{key}"),
                FontId::monospace(10. * z),
                stripe,
            );
            for (output, ports) in [(false, &spec.inputs), (true, &spec.outputs)] {
                for (port, &(name, ty)) in ports.iter().enumerate() {
                    let pin = Pin { key, port, output };
                    let center = screen(socket(n, pin));
                    let highlight = Some(pin) == connecting || hover == Hit::Port(pin);
                    let radius = if highlight { 7. } else { 5. };
                    p.circle_filled(center, radius * z, color(ty));
                    p.circle_stroke(
                        center,
                        radius * z,
                        (
                            1.4,
                            if highlight {
                                colors().text
                            } else {
                                colors().background
                            },
                        ),
                    );
                    let (dx, align) = if output {
                        (-12., Align2::RIGHT_CENTER)
                    } else {
                        (12., Align2::LEFT_CENTER)
                    };
                    body.text(
                        center + vec2(dx * z, 0.),
                        align,
                        tr(name).chars().take(11).collect::<String>(),
                        FontId::proportional(12. * z),
                        colors().text,
                    );
                }
            }
            if let Some(figure) = self.figure(key) {
                let bounds = Rect::from_min_max(
                    pos2(node.left() + 10. * z, node.bottom() - 181. * z),
                    node.right_bottom() - vec2(10., 28.) * z,
                );
                figure.paint(&body, bounds);
            }
            if n.kind != Kind::Note
                && let Some(info) = result
            {
                let (msg, color) = match info {
                    Err(e) => (e, colors().warning),
                    Ok(value) => (value, colors().value),
                };
                let mut preview: String = msg.chars().take(23).collect();
                if preview.len() < msg.len() {
                    preview.pop();
                }
                let suffix = if preview.len() < msg.len() { "…" } else { "" };
                body.text(
                    node.left_bottom() + vec2(9. * z, -14. * z),
                    Align2::LEFT_CENTER,
                    format!("{preview}{suffix}"),
                    FontId::monospace(11.5 * z),
                    color,
                );
            }
            if spec.initial.is_some() && (n.kind == Kind::Note || result.is_none()) {
                let note = n.kind == Kind::Note;
                let top = if note {
                    caption.bottom() + 7. * z
                } else {
                    node.bottom() - 22. * z
                };
                let font = if note {
                    FontId::proportional(13. * z)
                } else {
                    FontId::monospace(12. * z)
                };
                let text = if n.text.is_empty() && note {
                    tr("Saisissez une note…")
                } else {
                    &n.text
                };
                let galley = body.layout(
                    if note {
                        text.into()
                    } else {
                        text.chars().take(21).collect()
                    },
                    font,
                    if note { colors().text } else { stripe },
                    node.width() - 18. * z,
                );
                body.galley(pos2(node.left() + 9. * z, top), galley, colors().text);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_keeps_the_example_visible_and_zoom_preserves_the_anchor() {
        let sheet = Sheet::example();
        let mut camera = Camera::default();
        camera.fit(&sheet);
        let area = Rect::from_min_size(pos2(72., 44.), camera.size);
        for n in sheet.nodes.values() {
            let b = bounds(n);
            assert!(area.contains(camera.screen(b.min, area)));
            assert!(area.contains(camera.screen(b.max, area)));
        }
        let anchor = pos2(314., 150.);
        let before = camera.local(anchor);
        for ratio in [1.5, 0.01, 100.] {
            camera.zoom_at(ratio, Some(anchor));
            assert!(camera.local(anchor).distance(before) < 0.001);
        }
    }

    #[test]
    fn both_drag_and_successive_clicks_link_pins_and_wires_are_selectable() {
        let mut ed = Editor {
            sheet: Sheet::example(),
            ..Default::default()
        };
        let wire = ed.sheet.wires[2];
        let (a, b) = ed.sheet.ends(wire);
        assert_eq!(ed.sheet.hit(a, 1.), Hit::Port(wire.from));
        let p = curve(a, b)[14];
        assert_eq!(ed.sheet.hit(p, 1.), Hit::Item(Item::Wire(wire)));
        ed.click(ed.sheet.hit(p, 1.));
        ed.delete();
        assert_eq!(ed.sheet.wires.len(), 4);
        ed.click(ed.sheet.hit(b, 1.));
        ed.click(ed.sheet.hit(a, 1.));
        assert_eq!(ed.sheet.wires.last(), Some(&wire));
        ed.delete();
        ed.start_drag(ed.sheet.hit(a, 1.), a);
        ed.finish_drag(ed.sheet.hit(b, 1.));
        assert_eq!(ed.sheet.wires.last(), Some(&wire));
    }

    #[test]
    fn dragging_commits_only_once_and_closing_cancels_an_unfinished_gesture() {
        let mut ed = Editor {
            open: true,
            sheet: Sheet::example(),
            ..Default::default()
        };
        let p = pos2(100., 128.);
        ed.camera.zoom = 2.;
        for _ in 0..2 {
            ed.start_drag(ed.sheet.hit(p, 1.), p);
            ed.drag_to(p + vec2(20., 32.));
            ed.drag_to(p + vec2(64., 80.));
            assert_eq!(ed.sheet.nodes[&1].at, [60., 156.]);
            if ed.open {
                ed.toggle();
                assert_eq!(ed.sheet, Sheet::example());
            } else {
                ed.finish_drag(Hit::Empty);
            }
        }
        assert_eq!(ed.undo.len(), 1);
        ed.history(false);
        assert_eq!(ed.sheet, Sheet::example());
    }
}
