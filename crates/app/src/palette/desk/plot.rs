use super::*;
pub(super) const EXAMPLE: &str = "sin(3*x) * exp(-abs(x)/4)";
const STEPS: usize = 768;

#[derive(Clone, Copy, PartialEq, Debug)]
struct Axis {
    center: f64,
    span: f64,
}
impl Axis {
    fn at(self, fraction: f64) -> f64 {
        self.center + (fraction - 0.5) * self.span
    }
    fn fraction(self, v: f64) -> f64 {
        (v - self.center) / self.span + 0.5
    }
    fn zoom(&mut self, where_: f64, factor: f64) {
        let anchor = self.at(where_);
        self.span = (self.span * factor).clamp(1e-8, 1e14);
        self.center = anchor - (where_ - 0.5) * self.span;
    }
    fn ticks(self, n: f64) -> impl Iterator<Item = f64> {
        let step = self.span / n;
        let base = 10f64.powf(step.log10().floor());
        let nice = [1., 2., 5., 10.]
            .into_iter()
            .map(|m| m * base)
            .find(|v| *v >= step)
            .unwrap_or(10. * base);
        let first = (self.at(0.) / nice).ceil();
        (0..20)
            .map(move |i| (first + i as f64) * nice)
            .take_while(move |v| *v <= self.at(1.))
    }
}
const DEFAULT_X: Axis = Axis {
    center: 0.,
    span: 20.,
};
const DEFAULT_Y: Axis = Axis {
    center: 0.,
    span: 2.5,
};
type Cache = (String, Variables, Option<Number>, Axis);

pub(super) struct Plot {
    x: Axis,
    y: Axis,
    cache: Option<Cache>,
    points: Vec<Option<f64>>,
    auto_y: bool,
    held: Option<f64>,
}
impl Default for Plot {
    fn default() -> Self {
        Self {
            x: DEFAULT_X,
            y: DEFAULT_Y,
            cache: None,
            points: vec![],
            auto_y: true,
            held: None,
        }
    }
}
fn fit(ys: &[Option<f64>]) -> Option<Axis> {
    let mut v = ys.iter().flatten().copied().collect::<Vec<_>>();
    if v.is_empty() {
        return None;
    }
    v.sort_unstable_by(f64::total_cmp);
    let trim = v.len() / 100;
    let (a, b) = (v[trim], v[v.len() - 1 - trim]);
    let center = a * 0.5 + b * 0.5;
    let span = if a == b {
        center.abs().max(1.) * 2.
    } else {
        (b - a) * 1.25
    };
    Some(Axis {
        center,
        span: span.clamp(1e-8, 1e14),
    })
}

fn segment([a, m, b]: [Option<f64>; 3], y: Axis) -> bool {
    let [Some(a), Some(m), Some(b)] = [a, m, b] else {
        return false;
    };
    if (a - b).abs() > y.span * 2. && (m - a).signum() != (b - m).signum() {
        return false;
    }
    (m - 0.5 * (a + b)).abs() <= y.span * 0.025
}

fn label(v: f64) -> String {
    if v != 0. && !(1e-4..1e5).contains(&v.abs()) {
        return format!("{v:.2e}");
    }
    format!("{v:.6}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

impl Plot {
    fn refresh(
        &mut self,
        formula: &Formula,
        text: &str,
        variables: Variables,
        ans: Option<Number>,
    ) {
        if self
            .cache
            .as_ref()
            .is_some_and(|(s, v, a, x)| s == text && *v == variables && *a == ans && *x == self.x)
        {
            return;
        }
        self.cache = Some((text.into(), variables, ans, self.x));
        self.points = (0..=2 * STEPS)
            .map(|i| {
                let x = self.x.at(i as f64 / (2 * STEPS) as f64);
                formula
                    .sample(x)
                    .ok()
                    .map(Number::real)
                    .filter(|v| v.abs() <= 1e14)
            })
            .collect();
        if self.auto_y {
            self.y = fit(&self.points).unwrap_or(DEFAULT_Y);
        }
    }
    pub(super) fn ui(
        &mut self,
        ui: &mut Ui,
        formula: &Formula,
        x: &mut f64,
        text: &str,
        variables: Variables,
        ans: Option<Number>,
    ) {
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Recentrer")).clicked() {
                *self = Self::default();
            }
            if ui.checkbox(&mut self.auto_y, tr("Ajuster Y")).changed() {
                self.cache = None;
            }
            ui.label(small(tr(
                "Molette pour zoomer · Glisser pour déplacer · Cliquer pour fixer x",
            )));
        });
        let (full, resp) = ui.allocate_exact_size(
            vec2(
                ui.available_width(),
                (ui.available_height() - 44.).clamp(225., 540.),
            ),
            Sense::click_and_drag(),
        );
        let rect = Rect::from_min_max(full.min + vec2(75., 12.), full.max - vec2(30., 28.));
        let p = ui.painter_at(full);
        let c = colors();
        p.rect_filled(full, 6., c.background);
        let cursor = resp.hover_pos().filter(|v| rect.contains(*v));
        let fx = |v: Pos2| f64::from((v.x - rect.left()) / rect.width());
        let fy = |v: Pos2| f64::from((rect.bottom() - v.y) / rect.height());
        if let Some(pos) = cursor {
            let scroll = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            if scroll != 0. {
                let factor = (-f64::from(scroll) * 0.007).exp().clamp(0.2, 5.);
                self.x.zoom(fx(pos), factor);
                if !self.auto_y {
                    self.y.zoom(fy(pos), factor);
                }
            }
            if resp.clicked() {
                let at = self.x.at(fx(pos));
                self.held = if self
                    .held
                    .is_some_and(|h| (at - h).abs() < self.x.span * 0.01)
                {
                    None
                } else {
                    Some(at)
                };
            }
        }
        if resp.dragged() {
            let delta = resp.drag_delta();
            self.x.center -= f64::from(delta.x / rect.width()) * self.x.span;
            if !self.auto_y {
                self.y.center += f64::from(delta.y / rect.height()) * self.y.span;
            }
        }
        self.refresh(formula, text, variables, ans);
        let sx = |n: f64| rect.left() + rect.width() * self.x.fraction(n).clamp(-2., 3.) as f32;
        let sy = |n: f64| rect.bottom() - rect.height() * self.y.fraction(n).clamp(-2., 3.) as f32;
        let stroke = |v: f64| Stroke::new(1., if v == 0. { c.muted } else { c.border });
        let font = FontId::monospace(11.);
        for v in self.x.ticks(8.) {
            p.vline(sx(v), rect.y_range(), stroke(v));
            p.text(
                pos2(sx(v), rect.bottom() + 5.),
                Align2::CENTER_TOP,
                label(v),
                font.clone(),
                c.muted,
            );
        }
        for v in self.y.ticks(6.) {
            p.hline(rect.x_range(), sy(v), stroke(v));
            p.text(
                pos2(rect.left() - 6., sy(v)),
                Align2::RIGHT_CENTER,
                label(v),
                font.clone(),
                c.muted,
            );
        }
        let chart = ui.painter_at(rect);
        let mut path = vec![];
        let flush = |path: &mut Vec<Pos2>| {
            if path.len() > 1 {
                chart.add(Shape::line(std::mem::take(path), Stroke::new(2., c.value)));
            } else {
                path.clear();
            }
        };
        for i in 0..STEPS {
            let [a, m, b] = [
                self.points[2 * i],
                self.points[2 * i + 1],
                self.points[2 * i + 2],
            ];
            if !segment([a, m, b], self.y) {
                flush(&mut path);
                continue;
            }
            if path.is_empty() {
                path.push(pos2(sx(self.x.at(i as f64 / STEPS as f64)), sy(a.unwrap())));
            }
            path.push(pos2(
                sx(self.x.at((i + 1) as f64 / STEPS as f64)),
                sy(b.unwrap()),
            ));
        }
        flush(&mut path);
        if self.points.iter().all(Option::is_none) {
            p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                tr("Aucune valeur traçable sur cet intervalle."),
                FontId::proportional(15.),
                c.warning,
            );
        }
        *x = self
            .held
            .or_else(|| cursor.map(|v| self.x.at(fx(v))))
            .unwrap_or(self.x.center);
        let value = formula.sample(*x).map(Number::real);
        if (0.0..=1.0).contains(&self.x.fraction(*x)) {
            chart.vline(sx(*x), rect.y_range(), Stroke::new(1., c.accent));
            if let Ok(v) = value
                && (0.0..=1.0).contains(&self.y.fraction(v))
            {
                let pos = pos2(sx(*x), sy(v));
                chart.circle_filled(pos, 5., c.background);
                chart.circle_stroke(pos, 4., Stroke::new(2., c.accent));
            }
        }
        ui.horizontal(|ui| {
            let info = format!(
                "x = {}    f(x) = {}",
                label(*x),
                value
                    .map(label)
                    .unwrap_or_else(|_| tr("indéfini").to_owned())
            );
            if ui
                .button(mono(&info, c.accent))
                .on_hover_text(tr("Copier"))
                .clicked()
            {
                ui.ctx().copy_text(info);
            }
            if self.held.is_some() && ui.button(tr("Libérer x")).clicked() {
                self.held = None;
            }
            ui.label(small(format!(
                "[{} … {}]",
                label(self.x.at(0.)),
                label(self.x.at(1.))
            )));
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_anchor_is_conserved_and_poles_are_not_connected() {
        let mut axis = DEFAULT_X;
        let anchor = axis.at(0.37);
        axis.zoom(0.37, 0.65);
        assert!((axis.at(0.37) - anchor).abs() < 1e-12);
        assert!(!segment([Some(-5.), None, Some(5.)], DEFAULT_Y));
        assert!(!segment([Some(-1000.), Some(4000.), Some(800.)], DEFAULT_Y));
        assert!(segment([Some(-1.), Some(0.), Some(1.)], DEFAULT_Y));
    }
    #[test]
    fn graph_cache_tracks_formula_x_domain_and_document_values() {
        let mut p = Plot::default();
        for selection in [1, 3] {
            let vars = Variables {
                selection,
                ..Default::default()
            };
            let text = "selection / x";
            let f = Formula::compile(text, vars, None, false).unwrap();
            p.refresh(&f, text, vars, None);
            assert_eq!(p.points[STEPS], None);
            assert_eq!(p.points[2 * STEPS], Some(selection as f64 / 10.));
            assert!(p.y.span < 100.);
        }
        assert!(fit(&[None, None]).is_none());
    }
}
